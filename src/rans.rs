// Copyright (C) 2026 Joseph William Kania
// SPDX-License-Identifier: GPL-3.0-or-later
//! One channel's samples coded with their own table: 16 interleaved rANS streams of 31-bit states and 16-bit words.
//!
//! A coded channel: mode byte, then
//!   0 CONST  the value
//!   1 RANS   (read, no longer written) as 3, with each share in 1 byte below 128, else 2
//!   2 RAW    the samples
//!   3 RANS   lowest value, number of values - 1, each value's share of 4096 but the last's (Shares), the 16 final states
//!            (u32), the words (u16), all little-endian
//!   4 DIFF   the first sample; then, coded as one of the above, each sample less the one before, plus 128 (the first: 128)
//!
//! Most channels are noise, whose differences are noisier than itself. Some are not (interference, a wandering level): those
//! are coded as differences where that is smaller.
pub const LANES: usize = 16;
const BITS: u32 = 12;
const M: u32 = 1 << BITS;
const LOW: u32 = 1 << 15; // states stay in [LOW, 2^31)
pub const PAD: usize = 32; // bytes readable after a coded channel (the vector decoder reads ahead)

/// The vector instructions to use. Every kind gives the same bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Simd { None, Avx2, Avx512 }

impl Simd {
    /// The best this processor has.
    pub fn best() -> Simd {
        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("popcnt") {
            let wide = is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("avx512bw") && is_x86_feature_detected!("avx512vl");
            return if wide { Simd::Avx512 } else { Simd::Avx2 };
        }
        Simd::None
    }
}

#[derive(Clone, Copy, Default)]
struct Enc { max: u32, rcp: u32, shift: u32, bias: u32, cmpl: u32 }

fn enc_symbol(start: u32, freq: u32) -> Enc {
    let max = freq << (31 - BITS);
    let cmpl = M - freq;
    if freq < 2 {
        return Enc { max, rcp: !0, shift: 0, bias: start + M - 1, cmpl };
    }
    let mut s = 0;
    while freq > (1 << s) { s += 1; }
    Enc { max, rcp: (((1u64 << (s + 31)) + freq as u64 - 1) / freq as u64) as u32, shift: s - 1, bias: start, cmpl }
}

/// Shares of M in proportion to the counts, at least 1 for every value that occurs.
fn shares(count: &[u32], n: u64) -> Vec<u32> {
    let mut f: Vec<u32> = count.iter()
        .map(|&c| if c == 0 { 0 } else { ((c as u64 * M as u64 + n / 2) / n).max(1) as u32 }).collect();
    let mut sum: i64 = f.iter().map(|&x| x as i64).sum();
    while sum != M as i64 {
        // take from, or give to, the value for which it changes the length least
        let up = sum < M as i64;
        let mut best = (f64::INFINITY, 0);
        for i in 0..f.len() {
            if count[i] == 0 || (!up && f[i] < 2) { continue; }
            let (a, b) = (f[i] as f64, if up { f[i] as f64 + 1.0 } else { f[i] as f64 - 1.0 });
            let cost = count[i] as f64 * (a / b).ln();
            if cost < best.0 { best = (cost, i); }
        }
        if up { f[best.1] += 1; sum += 1 } else { f[best.1] -= 1; sum -= 1 }
    }
    f
}

/// The shares of 4096 as bits, first bit highest: each is coded by its difference z from the one before (0, -1, 1, -2, ... as
/// 0, 1, 2, 3, ...), as z >> k ones, a zero and the k low bits of z; from ESCAPE ones on, ESCAPE ones and z in 13 bits. k follows
/// the mean of the last few z. The first is coded from 0.
struct Shares { last: u32, mean4: u32, bits: u64, n: u32 }

const ESCAPE: u32 = 12;

impl Shares {
    fn new() -> Shares { Shares { last: 0, mean4: 8, bits: 0, n: 0 } }

    fn k(&self) -> u32 { (0..11).find(|&k| 4 << k >= self.mean4).unwrap_or(11) }

    fn learn(&mut self, z: u32) { self.mean4 = self.mean4 - self.mean4 / 4 + z; }

    fn put(&mut self, q: u32, out: &mut Vec<u8>) {
        let r = q as i32 - self.last as i32;
        let (z, k) = (((r << 1) ^ (r >> 31)) as u32, self.k());
        let (v, n) = if z >> k < ESCAPE { ((((1u64 << (z >> k)) - 1) << 1) << k | (z & ((1 << k) - 1)) as u64, (z >> k) + 1 + k) }
            else { (((1u64 << ESCAPE) - 1) << 13 | z as u64, ESCAPE + 13) };
        self.bits = self.bits << n | v;
        self.n += n;
        while self.n >= 8 { self.n -= 8; out.push((self.bits >> self.n) as u8); }
        self.learn(z);
        self.last = q;
    }

    /// Fills the last byte.
    fn end(&self, out: &mut Vec<u8>) { if self.n > 0 { out.push((self.bits << (8 - self.n)) as u8); } }

    /// The next N bits of C, from byte P on.
    fn take(&mut self, n: u32, c: &[u8], p: &mut usize) -> Option<u32> {
        while self.n < n { self.bits = self.bits << 8 | *c.get(*p)? as u64; *p += 1; self.n += 8; }
        self.n -= n;
        Some((self.bits >> self.n) as u32 & ((1 << n) - 1))
    }

    fn get(&mut self, c: &[u8], p: &mut usize) -> Option<u32> {
        let (k, mut ones) = (self.k(), 0);
        while ones < ESCAPE && self.take(1, c, p)? == 1 { ones += 1; }
        let z = if ones < ESCAPE { ones << k | self.take(k, c, p)? } else { self.take(13, c, p)? };
        let q = self.last as i32 + ((z >> 1) as i32 ^ -((z & 1) as i32));
        if !(0..M as i32).contains(&q) { return None; }
        self.learn(z);
        self.last = q as u32;
        Some(self.last)
    }
}

/// Space to work in.
#[derive(Default)]
pub struct Work { words: Vec<u16>, diff: Vec<u8>, other: Vec<u8> }

/// Whether X's differences look easier to code than X, from a few stretches of it.
fn smooth(x: &[u8]) -> bool {
    const RUN: usize = 512;
    let runs = 16.min(x.len() / RUN);
    if runs == 0 { return false; }
    let (mut h, mut d) = ([0u32; 256], [0u32; 256]);
    for i in 0..runs {
        let s = &x[i * (x.len() / runs)..][..RUN];
        for &v in s { h[v as usize] += 1; }
        for w in s.windows(2) { d[w[1].wrapping_sub(w[0]) as usize] += 1; }
    }
    let bits = |h: &[u32; 256]| { let n: u32 = h.iter().sum(); h.iter().filter(|&&c| c > 0).map(|&c| c as f64 / n as f64 * (n as f64 / c as f64).log2()).sum::<f64>() };
    bits(&d) < bits(&h)
}

/// Codes X, a sample a lane in turn, last to first: words go to WORDS below AT. Returns where the last one is.
fn put(table: &[Enc; 256], st: &mut [u32; LANES], x: &[u8], words: &mut [u16], mut at: usize) -> usize {
    for g in x.chunks(LANES).rev() {
        for (s, &v) in st.iter_mut().zip(g).rev() {
            let e = table[v as usize];
            if *s >= e.max { at -= 1; words[at] = *s as u16; *s >>= 16; }
            let q = ((*s as u64 * e.rcp as u64) >> 32) as u32 >> e.shift;
            *s = s.wrapping_add(e.bias).wrapping_add(q.wrapping_mul(e.cmpl));
        }
    }
    at
}

/// Appends X, coded, to OUT. SIMD: at most what the processor has.
pub fn encode(x: &[u8], out: &mut Vec<u8>, work: &mut Work, simd: Simd) {
    let begin = out.len();
    code(x, out, &mut work.words, simd);
    if !smooth(x) { return; }
    work.diff.clear();
    work.diff.push(128);
    work.diff.extend(x.windows(2).map(|w| w[1].wrapping_sub(w[0]).wrapping_add(128)));
    work.other.clear();
    work.other.extend_from_slice(&[4, x[0]]);
    code(&work.diff, &mut work.other, &mut work.words, simd);
    if work.other.len() < out.len() - begin {
        out.truncate(begin);
        out.extend_from_slice(&work.other);
    }
}

fn code(x: &[u8], out: &mut Vec<u8>, words: &mut Vec<u16>, simd: Simd) {
    let mut h = [[0u32; 256]; 4];
    let mut it = x.chunks_exact(4);
    for q in &mut it { h[0][q[0] as usize] += 1; h[1][q[1] as usize] += 1; h[2][q[2] as usize] += 1; h[3][q[3] as usize] += 1; }
    for &v in it.remainder() { h[0][v as usize] += 1; }
    let count: Vec<u32> = (0..256).map(|i| h[0][i] + h[1][i] + h[2][i] + h[3][i]).collect();
    let lo = match count.iter().position(|&c| c > 0) { Some(v) => v, None => { out.push(2); return; } };
    let hi = count.iter().rposition(|&c| c > 0).unwrap();
    if lo == hi { out.extend_from_slice(&[0, lo as u8]); return; }
    let f = shares(&count[lo..=hi], x.len() as u64);
    let begin = out.len();
    out.extend_from_slice(&[3, lo as u8, (hi - lo) as u8]);
    let mut s = Shares::new();
    let mut table = [Enc::default(); 256];
    let mut start = 0;
    for (i, &q) in f.iter().enumerate() {
        if i + 1 < f.len() { s.put(q, out); }
        if q > 0 { table[lo + i] = enc_symbol(start, q); }
        start += q;
    }
    s.end(out);
    // backwards, so that the decoder runs forwards; one word a sample at most
    if words.len() < x.len() + LANES { words.resize(x.len() + LANES, 0); }
    let mut st = [LOW; LANES];
    let (head, tail) = x.split_at(x.len() / LANES * LANES);
    let top = words.len();
    let mut at = put(&table, &mut st, tail, words, top);
    assert!(simd <= Simd::best());
    // SAFETY: the processor has these; AT has LANES words more below it than HEAD has samples; HEAD's values are LO .. HI
    at = match simd {
        #[cfg(target_arch = "x86_64")]
        Simd::Avx512 if hi - lo < NEAR => unsafe { put_avx512(&table, lo, &mut st, head, words, at) },
        #[cfg(target_arch = "x86_64")]
        Simd::Avx512 | Simd::Avx2 => unsafe { put_avx2(&table, &mut st, head, words, at) },
        _ => put(&table, &mut st, head, words, at),
    };
    let n = words.len() - at;
    if out.len() - begin + 4 * LANES + 2 * n >= x.len() + 1 {
        out.truncate(begin);
        out.push(2);
        out.extend_from_slice(x);
        return;
    }
    for s in st { out.extend_from_slice(&s.to_le_bytes()); }
    let was = out.len();
    out.resize(was + 2 * n, 0);
    for (o, w) in out[was..].chunks_exact_mut(2).zip(&words[at..]) { o.copy_from_slice(&w.to_le_bytes()); }
}

/// Decodes C (a coded channel; at least PAD bytes readable after it in BUF) into X. None if it is damaged.
pub fn decode(buf: &[u8], from: usize, to: usize, x: &mut [u8], simd: Simd) -> Option<()> {
    let c = buf.get(from..to)?;
    match *c.first()? {
        0 => { x.fill(*c.get(1)?); (c.len() == 2).then_some(()) }
        2 => { if c.len() != x.len() + 1 { return None; } x.copy_from_slice(&c[1..]); Some(()) }
        4 => {
            if *c.get(2)? == 4 { return None; }
            let mut last = *c.get(1)?;
            decode(buf, from + 2, to, x, simd)?;
            if x.first().is_some_and(|&d| d != 128) { return None; }
            for v in x.iter_mut() { last = last.wrapping_add(*v).wrapping_sub(128); *v = last; }
            Some(())
        }
        mode @ (1 | 3) => {
            let lo = *c.get(1)? as u32;
            let n = *c.get(2)? as usize + 1;
            if lo as usize + n > 256 { return None; }
            let mut p = 3;
            let mut table = [0u32; M as usize]; // value << 24 | share << 12 | slot - start
            let (mut start, mut s) = (0u32, Shares::new());
            for i in 0..n as u32 {
                let q = if mode == 3 {
                    if i + 1 < n as u32 { s.get(c, &mut p)? } else { M.checked_sub(start)? }
                } else {
                    let q = *c.get(p)? as u32;
                    p += 1;
                    if q < 128 { q } else { p += 1; (q & 127) << 8 | *c.get(p - 1)? as u32 }
                };
                if start + q > M || q >= M { return None; }
                for k in 0..q { table[(start + k) as usize] = (lo + i) << 24 | q << 12 | k; }
                start += q;
            }
            if start != M { return None; }
            let mut st = [0u32; LANES];
            for s in &mut st { *s = u32::from_le_bytes(c.get(p..p + 4)?.try_into().ok()?); p += 4; }
            if (c.len() - p) % 2 != 0 { return None; }
            let whole = x.len() / LANES * LANES;
            let (head, tail) = x.split_at_mut(whole);
            assert!(simd <= Simd::best());
            // SAFETY: the processor has these; PAD bytes can be read after TO
            let used = match if buf.len() >= to + PAD { simd } else { Simd::None } {
                #[cfg(target_arch = "x86_64")]
                Simd::Avx512 => unsafe { get_avx512(&table, &mut st, &buf[from + p..], to - from - p, head)? },
                #[cfg(target_arch = "x86_64")]
                Simd::Avx2 => unsafe { get_avx2(&table, &mut st, &buf[from + p..], to - from - p, head)? },
                _ => get(&table, &mut st, &c[p..], head)?,
            };
            p += used;
            p += get(&table, &mut st, &c[p..], tail)?;
            (p == c.len() && st.iter().all(|&s| s == LOW)).then_some(())
        }
        _ => None,
    }
}

/// Decodes X, a sample a lane in turn, with the words W. Returns the bytes used.
fn get(table: &[u32; M as usize], st: &mut [u32; LANES], w: &[u8], x: &mut [u8]) -> Option<usize> {
    let mut p = 0;
    for g in x.chunks_mut(LANES) {
        for (l, v) in g.iter_mut().enumerate() {
            let e = table[(st[l] & (M - 1)) as usize];
            *v = (e >> 24) as u8;
            let mut s = ((e >> 12) & 0xfff) * (st[l] >> BITS) + (e & 0xfff);
            if s < LOW { s = s << 16 | u16::from_le_bytes(w.get(p..p + 2)?.try_into().ok()?) as u32; p += 2; }
            st[l] = s;
        }
    }
    Some(p)
}

/// The table as (rcp, shift | cmpl | bias in 4, 13 and 13 bits).
#[cfg(target_arch = "x86_64")]
fn columns(table: &[Enc]) -> ([u32; 256], [u32; 256]) {
    let (mut rcp, mut rest) = ([0; 256], [0; 256]);
    for (i, e) in table.iter().enumerate() { rcp[i] = e.rcp; rest[i] = e.shift | e.cmpl << 4 | e.bias << 17; }
    (rcp, rest)
}

/// Tables of up to this many values stay in registers: looking them up in memory takes most of `put_avx2`'s time.
#[cfg(target_arch = "x86_64")]
const NEAR: usize = 64;

/// `put` for whole groups of values LO .. LO + NEAR.
/// # Safety
/// AVX-512 F, BW and VL; WORDS has at least LANES + X's length below AT.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx512f,avx512bw,avx512vl,popcnt")]
unsafe fn put_avx512(table: &[Enc; 256], lo: usize, st: &mut [u32; LANES], x: &[u8], words: &mut [u16], mut at: usize) -> usize {
    use std::arch::x86_64::*;
    assert!(at >= x.len() + LANES && at <= words.len());
    let (rcp, rest) = columns(&table[lo..(lo + NEAR).min(256)]);
    let four = |t: &[u32; 256]| [0, 16, 32, 48].map(|i| _mm512_loadu_si512(t.as_ptr().add(i) as *const __m512i));
    let (rcp, rest) = (four(&rcp), four(&rest));
    let mut s = _mm512_loadu_si512(st.as_ptr() as *const __m512i);
    let (first, bit5) = (_mm512_set1_epi32(lo as i32), _mm512_set1_epi32(32));
    let (low4, low13, m) = (_mm512_set1_epi32(15), _mm512_set1_epi32(0x1fff), _mm512_set1_epi32(M as i32));
    for g in x.chunks_exact(LANES).rev() {
        let v = _mm512_sub_epi32(_mm512_cvtepu8_epi32(_mm_loadu_si128(g.as_ptr() as *const __m128i)), first);
        let far = _mm512_test_epi32_mask(v, bit5);
        let r = _mm512_mask_blend_epi32(far, _mm512_permutex2var_epi32(rcp[0], v, rcp[1]), _mm512_permutex2var_epi32(rcp[2], v, rcp[3]));
        let e = _mm512_mask_blend_epi32(far, _mm512_permutex2var_epi32(rest[0], v, rest[1]), _mm512_permutex2var_epi32(rest[2], v, rest[3]));
        let (shift, cmpl, bias) = (_mm512_and_si512(e, low4), _mm512_and_si512(_mm512_srli_epi32::<4>(e), low13), _mm512_srli_epi32::<17>(e));
        let max = _mm512_slli_epi32::<{ 31 - BITS }>(_mm512_sub_epi32(m, cmpl));
        let full = _mm512_cmpge_epu32_mask(s, max);
        // the full lanes' low halves, in order, end at AT
        let n = full.count_ones();
        at -= n as usize;
        let w = _mm512_cvtepi32_epi16(_mm512_maskz_compress_epi32(full, s));
        _mm256_mask_storeu_epi16(words.as_mut_ptr().add(at) as *mut i16, ((1u32 << n) - 1) as u16, w);
        let t = _mm512_mask_srli_epi32::<16>(s, full, s);
        let even = _mm512_srli_epi64::<32>(_mm512_mul_epu32(t, r));
        let odd = _mm512_mul_epu32(_mm512_srli_epi64::<32>(t), _mm512_srli_epi64::<32>(r));
        let q = _mm512_srlv_epi32(_mm512_mask_blend_epi32(0b1010101010101010, even, odd), shift);
        s = _mm512_add_epi32(_mm512_add_epi32(t, bias), _mm512_mullo_epi32(q, cmpl));
    }
    _mm512_storeu_si512(st.as_mut_ptr() as *mut __m512i, s);
    at
}

/// `get` for whole groups. LEN: W's bytes, of which PAD more can be read.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx512f,avx512bw,avx512vl,popcnt")]
unsafe fn get_avx512(table: &[u32; M as usize], st: &mut [u32; LANES], w: &[u8], len: usize, x: &mut [u8]) -> Option<usize> {
    use std::arch::x86_64::*;
    let mut s = _mm512_loadu_si512(st.as_ptr() as *const __m512i);
    let (low12, limit) = (_mm512_set1_epi32(0xfff), _mm512_set1_epi32(LOW as i32));
    let mut p = 0usize;
    for g in x.chunks_exact_mut(LANES) {
        if p > len { return None; } // damaged: the read below stays within the PAD bytes after LEN
        let e = _mm512_i32gather_epi32::<4>(_mm512_and_si512(s, low12), table.as_ptr() as *const i32);
        _mm_storeu_si128(g.as_mut_ptr() as *mut __m128i, _mm512_cvtepi32_epi8(_mm512_srli_epi32::<24>(e)));
        let share = _mm512_and_si512(_mm512_srli_epi32::<12>(e), low12);
        let n = _mm512_add_epi32(_mm512_mullo_epi32(share, _mm512_srli_epi32::<12>(s)), _mm512_and_si512(e, low12));
        let need = _mm512_cmplt_epu32_mask(n, limit);
        let next = _mm512_maskz_expand_epi32(need, _mm512_cvtepu16_epi32(_mm256_loadu_si256(w.as_ptr().add(p) as *const __m256i)));
        s = _mm512_or_si512(_mm512_mask_slli_epi32::<16>(n, need, n), next);
        p += 2 * need.count_ones() as usize;
    }
    _mm512_storeu_si512(st.as_mut_ptr() as *mut __m512i, s);
    (p <= len).then_some(p)
}

/// `put` for whole groups, eight lanes at once.
/// # Safety
/// AVX2; WORDS has at least LANES + X's length below AT.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,popcnt")]
unsafe fn put_avx2(table: &[Enc; 256], st: &mut [u32; LANES], x: &[u8], words: &mut [u16], mut at: usize) -> usize {
    use std::arch::x86_64::*;
    assert!(at >= x.len() + LANES && at <= words.len());
    let (rcp, rest) = columns(table);
    let load = |p: *const u32| _mm256_loadu_si256(p as *const __m256i);
    let mut s = [load(st.as_ptr()), load(st.as_ptr().add(8))];
    let (low4, low13, low16, m) = (_mm256_set1_epi32(15), _mm256_set1_epi32(0x1fff), _mm256_set1_epi32(0xffff), _mm256_set1_epi32(M as i32));
    for g in x.chunks_exact(LANES).rev() {
        for k in [1, 0] {
            let v = _mm256_cvtepu8_epi32(_mm_loadl_epi64(g.as_ptr().add(8 * k) as *const __m128i));
            let r = _mm256_i32gather_epi32::<4>(rcp.as_ptr() as *const i32, v);
            let e = _mm256_i32gather_epi32::<4>(rest.as_ptr() as *const i32, v);
            let (shift, cmpl, bias) = (_mm256_and_si256(e, low4), _mm256_and_si256(_mm256_srli_epi32::<4>(e), low13), _mm256_srli_epi32::<17>(e));
            let max = _mm256_slli_epi32::<{ 31 - BITS as i32 }>(_mm256_sub_epi32(m, cmpl)); // below 2^31, as the states are
            let small = _mm256_cmpgt_epi32(max, s[k]);
            let full = !_mm256_movemask_ps(_mm256_castsi256_ps(small)) as usize & 255;
            // the full lanes' low halves, in order, end at AT; what is written below them is overwritten later
            let w = _mm256_permutevar8x32_epi32(_mm256_and_si256(s[k], low16), load(GIVE[full].as_ptr()));
            let w = _mm256_permute4x64_epi64::<0b1000>(_mm256_packus_epi32(w, w));
            _mm_storeu_si128(words.as_mut_ptr().add(at - 8) as *mut __m128i, _mm256_castsi256_si128(w));
            at -= full.count_ones() as usize;
            let t = _mm256_blendv_epi8(_mm256_srli_epi32::<16>(s[k]), s[k], small);
            let even = _mm256_srli_epi64::<32>(_mm256_mul_epu32(t, r));
            let odd = _mm256_mul_epu32(_mm256_srli_epi64::<32>(t), _mm256_srli_epi64::<32>(r));
            let q = _mm256_srlv_epi32(_mm256_blend_epi32::<0b10101010>(even, odd), shift);
            s[k] = _mm256_add_epi32(_mm256_add_epi32(t, bias), _mm256_mullo_epi32(q, cmpl));
        }
    }
    for k in 0..2 { _mm256_storeu_si256(st.as_mut_ptr().add(8 * k) as *mut __m256i, s[k]); }
    at
}

/// For each 8-bit mask of lanes that give a word: the lane for each of eight places, so that those that give come last, in order.
#[cfg(target_arch = "x86_64")]
static GIVE: [[u32; 8]; 256] = {
    let mut t = [[0u32; 8]; 256];
    let mut m = 0usize;
    while m < 256 {
        let (mut p, mut l) = (8 - m.count_ones() as usize, 0);
        while l < 8 { if m >> l & 1 == 1 { t[m][p] = l as u32; p += 1; } l += 1; }
        m += 1;
    }
    t
};

/// For each 8-bit mask of lanes that take a word: which of the next eight words each lane takes.
#[cfg(target_arch = "x86_64")]
static TAKE: [[u32; 8]; 256] = {
    let mut t = [[0u32; 8]; 256];
    let mut m = 0;
    while m < 256 {
        let (mut k, mut l) = (0, 0);
        while l < 8 { if m >> l & 1 == 1 { t[m][l] = k; k += 1; } l += 1; }
        m += 1;
    }
    t
};

/// `get` for whole groups. LEN: W's bytes, of which PAD more can be read.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,popcnt")]
unsafe fn get_avx2(table: &[u32; M as usize], st: &mut [u32; LANES], w: &[u8], len: usize, x: &mut [u8]) -> Option<usize> {
    use std::arch::x86_64::*;
    let mut s = [_mm256_loadu_si256(st.as_ptr() as *const __m256i), _mm256_loadu_si256(st.as_ptr().add(8) as *const __m256i)];
    let (low12, limit) = (_mm256_set1_epi32(0xfff), _mm256_set1_epi32(LOW as i32));
    let pick = _mm256_setr_epi8(3, 7, 11, 15, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 3, 7, 11, 15, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1);
    let mut p = 0usize;
    for g in x.chunks_exact_mut(LANES) {
        if p > len { return None; } // damaged: the reads below stay within the PAD bytes of LEN
        for k in 0..2 {
            let e = _mm256_i32gather_epi32::<4>(table.as_ptr() as *const i32, _mm256_and_si256(s[k], low12));
            let v = _mm256_shuffle_epi8(e, pick);
            let (a, b) = (_mm256_extract_epi32::<0>(v) as u32, _mm256_extract_epi32::<4>(v) as u32);
            (g.as_mut_ptr().add(8 * k) as *mut u64).write_unaligned(a as u64 | (b as u64) << 32);
            let share = _mm256_and_si256(_mm256_srli_epi32::<12>(e), low12);
            let n = _mm256_add_epi32(_mm256_mullo_epi32(share, _mm256_srli_epi32::<12>(s[k])), _mm256_and_si256(e, low12));
            let need = _mm256_cmpgt_epi32(limit, n); // states are below 2^31: a signed comparison will do
            let m = _mm256_movemask_ps(_mm256_castsi256_ps(need)) as usize;
            let next = _mm256_cvtepu16_epi32(_mm_loadu_si128(w.as_ptr().add(p) as *const __m128i));
            let next = _mm256_permutevar8x32_epi32(next, _mm256_loadu_si256(TAKE[m].as_ptr() as *const __m256i));
            s[k] = _mm256_blendv_epi8(n, _mm256_or_si256(_mm256_slli_epi32::<16>(n), next), need);
            p += 2 * m.count_ones() as usize;
        }
    }
    _mm256_storeu_si256(st.as_mut_ptr() as *mut __m256i, s[0]);
    _mm256_storeu_si256(st.as_mut_ptr().add(8) as *mut __m256i, s[1]);
    (p <= len).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kinds this processor has.
    fn all() -> impl Iterator<Item = Simd> { [Simd::None, Simd::Avx2, Simd::Avx512].into_iter().filter(|&s| s <= Simd::best()) }

    fn rng(seed: u64) -> impl FnMut() -> u32 {
        let mut s = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s >> 32) as u32 }
    }

    fn there_and_back(x: &[u8]) -> usize {
        let (mut out, mut work) = (vec![7u8; 5], Work::default());
        encode(x, &mut out, &mut work, Simd::None);
        for simd in all() {
            let mut same = vec![7u8; 5];
            encode(x, &mut same, &mut work, simd);
            assert!(out == same, "{:?} codes differently, len {}", simd, x.len());
        }
        let end = out.len();
        out.resize(end + PAD, 0xaa);
        for simd in all() {
            let mut y = vec![0u8; x.len()];
            assert!(decode(&out, 5, end, &mut y, simd).is_some(), "len {} simd {:?}", x.len(), simd);
            assert!(x == &y[..], "len {} simd {:?}", x.len(), simd);
        }
        end - 5
    }

    #[test]
    fn skewed_tables() {
        for rare in [1u32, 7, 100, 3000] {
            let mut r = rng(rare as u64);
            let x: Vec<u8> = (0..70000).map(|_| if r() % 100_000 < rare { r() as u8 } else { 9 + (r() % 50 == 0) as u8 }).collect();
            there_and_back(&x);
        }
    }

    #[test]
    fn all_lengths_and_spreads() {
        for n in (0..70).chain([1000, 4095, 4096, 65537]) {
            for spread in [1u32, 2, 3, 9, 40, 256] {
                let mut r = rng(n as u64 * 1000 + spread as u64);
                let x: Vec<u8> = (0..n).map(|_| ((r() % spread + r() % spread) / 2) as u8).collect();
                there_and_back(&x);
            }
        }
    }

    #[test]
    fn a_wandering_level_is_coded_as_differences() {
        let mut r = rng(6);
        let mut level = 100i32;
        let x: Vec<u8> = (0..65536).map(|_| { level = (level + r() as i32 % 3).clamp(3, 250); level as u8 }).collect();
        let size = there_and_back(&x);
        assert!(size < 18_800, "{}", size);                        // steps of -2 .. 2: 2.25 bits, 18432 bytes
        let mut out = vec![];
        encode(&x, &mut out, &mut Work::default(), Simd::best());
        assert_eq!(out[0], 4);
        let ramp: Vec<u8> = (0..9000).map(|i| i as u8).collect();   // wraps; its differences are constant but for the first
        assert!(there_and_back(&ramp) < 100);
        let step: Vec<u8> = (0..9000).map(|i| (i / 4500) as u8 * 200).collect();
        assert!(there_and_back(&step) < 1300);
    }

    #[test]
    fn shares_come_back() {
        let mut r = rng(8);
        for spread in [1u32, 5, 60, 4095] {
            let f: Vec<u32> = (0..256).map(|_| r() % (spread + 1)).chain([4095, 0, 4095, 1, 0]).collect();
            let (mut s, mut out) = (Shares::new(), vec![]);
            for &q in &f { s.put(q, &mut out); }
            s.end(&mut out);
            let (mut s, mut p) = (Shares::new(), 0);
            for &q in &f { assert_eq!(s.get(&out, &mut p), Some(q)); }
            assert_eq!(p, out.len());
        }
    }

    #[test]
    fn close_to_the_entropy() {
        let mut r = rng(4);
        let x: Vec<u8> = (0..131072).map(|_| { let s: u32 = (0..12).map(|_| r() % 1000).sum(); (17.0 + (s as f64 - 5994.0) / 1000.0 * 2.1).round() as u8 }).collect();
        let mut c = [0f64; 256];
        for &v in &x { c[v as usize] += 1.0; }
        let n = x.len() as f64;
        let bytes = c.iter().filter(|&&k| k > 0.0).map(|k| -k * (k / n).log2()).sum::<f64>() / 8.0;
        let got = there_and_back(&x) as f64;
        assert!(got < bytes * 1.006, "{} bytes for an entropy of {}", got, bytes);
    }

    #[test]
    fn one_rare_value_and_incompressible_data() {
        let mut x = vec![3u8; 100_000];
        assert_eq!(there_and_back(&x), 2);
        x[77_777] = 255;
        assert!(there_and_back(&x) < 400);
        let mut r = rng(9);
        let y: Vec<u8> = (0..5000).map(|_| r() as u8).collect();
        assert_eq!(there_and_back(&y), 5001);
    }

    #[test]
    fn damage_never_reads_outside() {
        let mut r = rng(11);
        let noise: Vec<u8> = (0..4096).map(|_| (r() % 9 + r() % 9) as u8).collect();
        let walk: Vec<u8> = noise.iter().scan(0u8, |s, &v| { *s = s.wrapping_add(v); Some(*s) }).collect();
        for x in [noise, walk] {
        let mut out = vec![];
        encode(&x, &mut out, &mut Work::default(), Simd::best());
        let end = out.len();
        out.resize(end + PAD, 0);
        for k in 0..3000 {
            let mut bad = out.clone();
            bad[r() as usize % end] ^= 1 << (k % 8);
            let to = if k % 3 == 0 { r() as usize % end + 1 } else { end };
            bad.truncate(to + PAD);
            let mut y = vec![0u8; x.len()];
            for simd in all() { let _ = decode(&bad, 0, to, &mut y, simd); }
        }
        }
    }
}
