// Copyright (C) 2026 Joseph William Kania
// SPDX-License-Identifier: GPL-3.0-or-later
//! Lossless packing of radio telescopes' search-mode data: SIGPROC filterbanks and PSRFITS.
//!
//! Such data are mostly independent noise whose level and scatter differ from channel to channel but hardly in time. What
//! can be saved is therefore in the values' unequal probabilities, a channel at a time: every byte column of the samples (a
//! channel, for 8-bit data) of every block gets its own table, and is coded with it to within a fraction of a percent of
//! its entropy (rans.rs). The rest of the file (headers, scales, weights) is deflated. The file comes back byte for byte.
//!
//! The packed file (little-endian):
//!   "PSRPACK2" ("PSRPACK1": version 0.2's, the same but for the codes rans.rs may use); u64: the original's size, where its samples begin, samples a chunk, bytes from chunk to chunk, chunks; u32:
//!   bytes a sample, samples a block, channels, polarisations, bits, kind (0 SIGPROC, 1 PSRFITS); u64 packed bytes and u32
//!   CRC-32 of everything that is not samples; those, deflated: what precedes the first chunk, the gaps between the chunks
//!   (byte 0 of every gap, byte 1, ...), what follows the last
//!   for each block: u32 CRC-32 of its samples, u32 packed length of each column, the columns
//!   u64 offset of each block; u32 CRC-32 of all before the blocks and of the offsets; "PSRPACKE"
//! A chunk is a run of samples: a filterbank has one, a PSRFITS file one a subintegration (a row of SUBINT's DATA column).
pub mod order;
pub mod rans;

use rans::Simd;
use order::{gather, scatter, Out};
use rayon::prelude::*;
use std::fs::{File, OpenOptions};
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::unix::fs::FileExt;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

const BLOCK: usize = 1 << 17; // samples a block, at most
const BLOCK_BYTES: usize = 1 << 29; // and bytes
const GROUP: usize = 64; // columns a task, at most: a cache line of each sample

/// Columns a task, of NC: fewer where there are few, so that every thread has some.
fn group(nc: usize) -> usize { nc.div_ceil(2 * rayon::current_num_threads()).clamp(1, GROUP) }
const FIXED: usize = 8 + 5 * 8 + 6 * 4 + 12;

fn bad(m: impl Into<String>) -> Error { Error::new(ErrorKind::InvalidData, m.into()) }
fn u32_at(b: &[u8], p: usize) -> u32 { u32::from_le_bytes(b[p..p + 4].try_into().unwrap()) }
fn u64_at(b: &[u8], p: usize) -> u64 { u64::from_le_bytes(b[p..p + 8].try_into().unwrap()) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Sigproc = 0, Psrfits = 1 }

/// Where the samples are in the original.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub size: u64,
    /// The first chunk's place, samples a chunk, bytes from one chunk to the next, chunks.
    pub off: u64, pub per: u64, pub stride: u64, pub chunks: u64,
    /// Bytes a sample.
    pub width: usize,
    pub nchan: usize, pub npol: usize, pub nbits: usize, pub kind: Kind,
}

impl Layout {
    pub fn nsamp(&self) -> u64 { self.per * self.chunks }
    fn chunk(&self) -> u64 { self.per * self.width as u64 }
    fn gap(&self) -> u64 { if self.chunks > 1 { self.stride - self.chunk() } else { 0 } }
    fn end(&self) -> u64 { if self.chunks == 0 { self.off } else { self.off + (self.chunks - 1) * self.stride + self.chunk() } }
    fn other(&self) -> u64 { self.size - self.nsamp() * self.width as u64 }

    /// Whether the numbers fit together (they may come from a damaged file).
    fn sound(self) -> Result<Layout> {
        let ok = || -> Option<bool> {
            let chunk = self.per.checked_mul(self.width as u64)?;
            let last = self.chunks.saturating_sub(1).checked_mul(self.stride)?.checked_add(chunk)?.checked_add(self.off)?;
            Some(self.width > 0 && self.width < 1 << 26 && self.off <= self.size && (self.chunks == 0 || last <= self.size) && (self.chunks < 2 || self.stride >= chunk))
        };
        if ok() == Some(true) { Ok(self) } else { Err(bad("the header and the file's size do not fit together")) }
    }

    /// (place in the original, place in a buffer of samples R .. R + N, bytes) of each run of them.
    fn spans(&self, r: u64, n: usize) -> Vec<(u64, usize, usize)> {
        let (mut v, mut at, w) = (Vec::new(), r, self.width as u64);
        while at < r + n as u64 {
            let (c, i) = (at / self.per, at % self.per);
            let k = (self.per - i).min(r + n as u64 - at);
            v.push((self.off + c * self.stride + i * w, ((at - r) * w) as usize, (k * w) as usize));
            at += k;
        }
        v
    }

    fn read_samples(&self, f: &File, r: u64, buf: &mut [u8]) -> Result<()> {
        for (p, b, n) in self.spans(r, buf.len() / self.width) { f.read_exact_at(&mut buf[b..b + n], p)?; }
        Ok(())
    }

    /// Everything that is not samples: before the first chunk, the gaps, after the last.
    fn read_other(&self, f: &File) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
        let (mut a, mut g, mut z) = (vec![0; self.off as usize], vec![0; (self.gap() * self.chunks.saturating_sub(1)) as usize], vec![0; (self.size - self.end()) as usize]);
        f.read_exact_at(&mut a, 0)?;
        if self.gap() > 0 { for (i, b) in g.chunks_mut(self.gap() as usize).enumerate() { f.read_exact_at(b, self.off + i as u64 * self.stride + self.chunk())?; } }
        f.read_exact_at(&mut z, self.end())?;
        Ok((a, g, z))
    }
}

/// The layout of a SIGPROC filterbank that begins with H.
fn sigproc(h: &[u8], size: u64) -> Result<Layout> {
    fn word<'a>(h: &'a [u8], p: &mut usize) -> Result<&'a [u8]> {
        let n = h.get(*p..*p + 4).map(|b| u32_at(b, 0)).filter(|n| (1..=1024).contains(n)).ok_or_else(|| bad("the SIGPROC header is damaged"))?;
        *p += 4 + n as usize;
        h.get(*p - n as usize..*p).ok_or_else(|| bad("the SIGPROC header is cut short"))
    }
    let mut p = 0;
    word(h, &mut p)?;
    let (mut nchan, mut nbits, mut npol) = (0, 0, 1);
    loop {
        let k = word(h, &mut p)?;
        match k {
            b"HEADER_END" => break,
            b"source_name" | b"rawdatafile" => { word(h, &mut p)?; }
            b"nchans" | b"nbits" | b"nifs" | b"telescope_id" | b"machine_id" | b"data_type" | b"barycentric" | b"pulsarcentric"
            | b"nbeams" | b"ibeam" | b"nsamples" | b"nbins" => {
                let v = u32_at(h.get(p..p + 4).ok_or_else(|| bad("the SIGPROC header is cut short"))?, 0) as usize;
                match k { b"nchans" => nchan = v, b"nbits" => nbits = v, b"nifs" => npol = v.max(1), _ => () }
                p += 4;
            }
            b"signed" => p += 1, // one byte
            _ => p += 8,
        }
    }
    let bits = nchan.checked_mul(npol).and_then(|x| x.checked_mul(nbits)).filter(|&b| b > 0 && b % 8 == 0).ok_or_else(|| bad(format!("{} channels of {} bits are not whole bytes", nchan, nbits)))?;
    let per = (size - p as u64) / (bits / 8) as u64;
    Layout { size, off: p as u64, per, stride: per * (bits / 8) as u64, chunks: (per > 0) as u64, width: bits / 8, nchan, npol, nbits, kind: Kind::Sigproc }.sound()
}

/// The layout of a search-mode PSRFITS file: SUBINT's DATA column.
fn psrfits(f: &File, size: u64) -> Result<Layout> {
    let mut at = 0u64;
    while at + 2880 <= size {
        let mut cards: Vec<(String, String)> = Vec::new();
        let mut b = [0u8; 2880];
        'header: loop {
            if at + 2880 > size { return Err(bad("the FITS header is cut short")); }
            f.read_exact_at(&mut b, at)?;
            at += 2880;
            for c in b.chunks(80) {
                let c = String::from_utf8_lossy(c).into_owned();
                let k: String = c.chars().take(8).collect::<String>().trim_end().into();
                if k == "END" { break 'header; }
                let v: String = c.chars().skip(8).collect();
                if let Some(v) = v.strip_prefix("= ") {
                    let v = v.trim_start();
                    cards.push((k, if let Some(q) = v.strip_prefix('\'') { q.split('\'').next().unwrap_or("").trim_end().into() } else { v.split('/').next().unwrap_or("").trim().into() }));
                }
            }
            if cards.len() > 100_000 { return Err(bad("the FITS header has no END")); }
        }
        let get = |k: &str| cards.iter().find(|c| c.0 == k).map(|c| c.1.as_str());
        let int = |k: &str| get(k).and_then(|v| v.parse::<i64>().ok());
        let axes: Vec<u64> = (1..=int("NAXIS").unwrap_or(0)).map(|i| int(&format!("NAXIS{}", i)).unwrap_or(0).max(0) as u64).collect();
        let cells = if axes.is_empty() { Some(0) } else { axes.iter().try_fold(1u64, |a, &b| a.checked_mul(b)) };
        let bytes = cells.and_then(|c| c.checked_add(int("PCOUNT").unwrap_or(0).max(0) as u64)).and_then(|c| c.checked_mul(int("GCOUNT").unwrap_or(1).max(1) as u64))
            .and_then(|c| c.checked_mul(int("BITPIX").unwrap_or(8).unsigned_abs() / 8)).ok_or_else(|| bad("the FITS header is damaged"))?;
        if get("EXTNAME") == Some("SUBINT") && axes.len() == 2 {
            let mut p = 0u64;
            for i in 1..=int("TFIELDS").unwrap_or(0) {
                let form = get(&format!("TFORM{}", i)).unwrap_or("");
                let digits = form.chars().take_while(|c| c.is_ascii_digit()).count();
                let n: u64 = if digits == 0 { 1 } else { form[..digits].parse().map_err(|_| bad("a damaged TFORM"))? };
                let w = match form[digits..].chars().next() {
                    Some('X') => n.div_ceil(8), Some('L' | 'B' | 'A') => n, Some('I') => 2 * n, Some('J' | 'E') => 4 * n,
                    Some('K' | 'D' | 'C' | 'P') => 8 * n, Some('M' | 'Q') => 16 * n, _ => return Err(bad(format!("TFORM{} is {:?}", i, form))),
                };
                if get(&format!("TTYPE{}", i)) == Some("DATA") {
                    let v = |k: &str| int(k).filter(|&v| v > 0).ok_or_else(|| bad(format!("SUBINT has no {}: not search-mode data", k)));
                    let (nchan, npol, nbits, nsblk) = (v("NCHAN")? as u64, v("NPOL")? as u64, v("NBITS")? as u64, v("NSBLK")? as u64);
                    let bits = nchan.checked_mul(npol).and_then(|x| x.checked_mul(nbits)).ok_or_else(|| bad("the FITS header is damaged"))?;
                    if bits % 8 != 0 || nsblk.checked_mul(bits / 8) != Some(w) { return Err(bad(format!("DATA has {} bytes a row, not {} samples of {} x {} channels of {} bits: not search-mode data", w, nsblk, npol, nchan, nbits))); }
                    return Layout { size, off: at + p, per: nsblk, stride: axes[0], chunks: axes[1], width: (bits / 8) as usize, nchan: nchan as usize, npol: npol as usize, nbits: nbits as usize, kind: Kind::Psrfits }.sound();
                }
                p += w;
            }
            return Err(bad("SUBINT has no DATA column"));
        }
        at = bytes.checked_next_multiple_of(2880).and_then(|b| at.checked_add(b)).ok_or_else(|| bad("the FITS header is damaged"))?;
    }
    Err(bad("no SUBINT table: not a PSRFITS file"))
}

/// The layout of the file F: SIGPROC or PSRFITS.
pub fn layout(f: &File) -> Result<Layout> {
    let size = f.metadata()?.len();
    let mut h = vec![0u8; size.min(1 << 16) as usize];
    f.read_exact_at(&mut h, 0)?;
    if h.starts_with(b"\x0c\0\0\0HEADER_START") { sigproc(&h, size) } else if h.starts_with(b"SIMPLE  =") { psrfits(f, size) } else { Err(bad("neither a SIGPROC filterbank nor a FITS file")) }
}

/// The groups of columns, (first, end), that tasks take.
fn groups(nc: usize) -> impl IndexedParallelIterator<Item = (usize, usize)> { let g = group(nc); (0..nc.div_ceil(g)).into_par_iter().map(move |i| (i * g, ((i + 1) * g).min(nc))) }

/// The block's columns, coded: (lengths, one buffer a group).
fn code(raw: &[u8], width: usize) -> (Vec<u32>, Vec<Vec<u8>>) {
    let n = raw.len() / width;
    let r: Vec<(Vec<u32>, Vec<u8>)> = groups(width).map_init(|| (Vec::new(), rans::Work::default()), |(cols, work), (a, b)| {
        gather(raw, width, a, b, cols);
        let (mut len, mut out) = (Vec::with_capacity(b - a), Vec::with_capacity(cols.len() / 2));
        for c in cols.chunks(n) {
            let was = out.len();
            rans::encode(c, &mut out, work, Simd::best());
            len.push((out.len() - was) as u32);
        }
        (len, out)
    }).collect();
    (r.iter().flat_map(|x| x.0.iter().copied()).collect(), r.into_iter().map(|x| x.1).collect())
}

/// Decodes the columns whose lengths are LEN from BUF (PAD bytes longer than they are) and puts rows FROM .. of them, ROWS in
/// all, into OUT ([sample][column]).
fn uncode(len: &[u32], buf: &[u8], rows: usize, from: usize, out: &mut [u8]) -> Result<()> {
    let nc = len.len();
    let mut at = vec![0usize];
    for &l in len { at.push(at.last().unwrap() + l as usize) }
    if at[nc] + rans::PAD > buf.len() { return Err(bad("cut short")); }
    let (n, o) = (out.len() / nc, Out(out.as_mut_ptr()));
    groups(nc).map_init(Vec::new, |cols: &mut Vec<u8>, (a, b)| {
        cols.resize(rows * (b - a), 0);
        for (c, y) in (a..b).zip(cols.chunks_mut(rows)) { rans::decode(buf, at[c], at[c + 1], y, Simd::best()).ok_or_else(|| bad(format!("column {} of those read", c)))?; }
        // SAFETY: the groups' columns do not overlap; OUT has N samples of NC
        unsafe { scatter(cols, rows, from, n, &o, nc, a) }
        Ok(())
    }).collect()
}

fn crc(b: &[u8]) -> u32 {
    b.par_chunks(1 << 24).map(|c| { let mut h = crc32fast::Hasher::new(); h.update(c); h })
        .reduce(crc32fast::Hasher::new, |mut a, b| { a.combine(&b); a }).finalize()
}

fn put_u32(v: &[u32], o: &mut Vec<u8>) { for x in v { o.extend_from_slice(&x.to_le_bytes()) } }
fn put_u64(v: &[u64], o: &mut Vec<u8>) { for x in v { o.extend_from_slice(&x.to_le_bytes()) } }

/// Reads ahead in a thread of its own: GET(i, a buffer to use again) for i in 0 .. N, in order. Stops after an error, or when
/// nobody listens any more.
fn ahead<'s>(s: &'s std::thread::Scope<'s, '_>, n: u64, get: impl Fn(u64, Vec<u8>) -> Result<Vec<u8>> + Send + 's) -> (Receiver<Result<Vec<u8>>>, SyncSender<Vec<u8>>) {
    let ((tx, rx), (back, spare)) = (sync_channel(1), sync_channel(4));
    s.spawn(move || for i in 0..n {
        let r = get(i, spare.try_recv().unwrap_or_default());
        let stop = r.is_err();
        if tx.send(r).is_err() || stop { return; }
    });
    (rx, back)
}

/// The gaps, GAP bytes each, regrouped: byte 0 of every gap, byte 1 of every gap, ... (scales and weights change little from
/// one to the next, so equal bytes come together). BACK: the inverse.
fn regroup(g: &[u8], gap: usize, back: bool) -> Vec<u8> {
    let rows = if gap == 0 { return Vec::new() } else { g.len() / gap };
    let mut o = vec![0; g.len()];
    for i in 0..rows { for j in 0..gap { if back { o[i * gap + j] = g[j * rows + i] } else { o[j * rows + i] = g[i * gap + j] } } }
    o
}

/// Makes the file NAME: WRITE writes it under a temporary name; once that is on the disk it gets its own. On an error nothing
/// is left. NAME must not exist.
fn make<T>(name: &str, write: impl FnOnce(&File) -> Result<T>) -> Result<T> {
    let exists = || Error::new(ErrorKind::AlreadyExists, format!("{} exists", name));
    if std::path::Path::new(name).exists() { return Err(exists()); }
    let tmp = format!("{}.part{}", name, std::process::id());
    let f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let r = write(&f).and_then(|x| { f.sync_all()?; Ok(x) }).and_then(|x| match std::fs::hard_link(&tmp, name) {
        Ok(()) => Ok(x), // unlike a rename, this fails if NAME has appeared meanwhile
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(exists()),
        Err(_) if !std::path::Path::new(name).exists() => std::fs::rename(&tmp, name).map(|_| x), // no hard links on this filesystem
        Err(_) => Err(exists()),
    });
    let _ = std::fs::remove_file(&tmp);
    r
}

pub fn pack(inp: &str, out: &str) -> Result<(u64, u64)> {
    let f = File::open(inp)?;
    let l = layout(&f)?;
    let block = (BLOCK_BYTES / l.width / 64 * 64).clamp(4096, BLOCK);
    let (a, g, z) = l.read_other(&f)?;
    let other = [&a[..], &regroup(&g, l.gap() as usize, false), &z].concat();
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    e.write_all(&other)?;
    let small = e.finish()?;
    let mut head = b"PSRPACK2".to_vec();
    put_u64(&[l.size, l.off, l.per, l.stride, l.chunks], &mut head);
    put_u32(&[l.width as u32, block as u32, l.nchan as u32, l.npol as u32, l.nbits as u32, l.kind as u32], &mut head);
    put_u64(&[small.len() as u64], &mut head);
    put_u32(&[crc(&other)], &mut head);
    head.extend(small);
    let packed = make(out, |of| -> Result<u64> {
        let mut w = of;
        w.write_all(&head)?;
        let mut at = head.len() as u64;
        let mut index = Vec::new();
        let (f, l) = (&f, &l);
        std::thread::scope(|s| -> Result<()> {
            let (rx, back) = ahead(s, l.nsamp().div_ceil(block as u64), move |i, mut b| {
                let row = i * block as u64;
                b.resize((l.nsamp() - row).min(block as u64) as usize * l.width, 0);
                l.read_samples(f, row, &mut b)?;
                Ok(b)
            });
            let (wtx, wrx) = sync_channel::<Vec<Vec<u8>>>(1);
            let writer = s.spawn(move || -> Result<()> { for parts in wrx { for p in parts { w.write_all(&p)? } } Ok(()) });
            let mut again = Vec::new();
            let work = || -> Result<()> {
                for b in rx {
                    let b = b?;
                    let (len, mut parts) = code(&b, l.width);
                    // unpacked again before it counts
                    let mut all = parts.concat();
                    let total = all.len();
                    all.resize(total + rans::PAD, 0);
                    again.resize(b.len(), 0);
                    uncode(&len, &all, b.len() / l.width, 0, &mut again)?;
                    if again != b { return Err(bad("a block did not come back the same: nothing was packed (a bug)")); }
                    let mut top = Vec::new();
                    put_u32(&[crc(&b)], &mut top);
                    put_u32(&len, &mut top);
                    index.push(at);
                    at += (top.len() + total) as u64;
                    parts.insert(0, top);
                    let _ = back.try_send(b);
                    if wtx.send(parts).is_err() { break; } // the writer has failed: its error is returned below
                }
                Ok(())
            };
            let r = work();
            drop(wtx);
            writer.join().unwrap().and(r)
        })?;
        let mut end = Vec::new();
        put_u64(&index, &mut end);
        let sum = crc(&[&head[..], &end].concat());
        put_u32(&[sum], &mut end);
        end.extend(b"PSRPACKE");
        w = of;
        w.write_all(&end)?;
        Ok(at + end.len() as u64)
    })?;
    Ok((l.size, packed))
}

/// An opened packed file.
pub struct Packed { f: File, pub layout: Layout, pub packed: u64, pub width: usize, pub block: usize, head: Vec<u8>, gaps: Vec<u8>, tail: Vec<u8>, pub index: Vec<u64>, end: u64 }

pub fn open(p: &str) -> Result<Packed> {
    let mut f = File::open(p)?;
    let packed = f.metadata()?.len();
    let mut m = [0u8; 8];
    f.read_exact(&mut m).map_err(|_| bad("not a psrpack file"))?;
    if !m.starts_with(b"PSRPACK") || !m[7].is_ascii_digit() { return Err(bad("not a psrpack file")); }
    if m[7] > b'2' { return Err(bad("made by a newer psrpack")); }
    let mut a = [0; FIXED - 8];
    f.read_exact(&mut a)?;
    let q = |i: usize| u64_at(&a, 8 * i);
    let u = |i: usize| u32_at(&a, 40 + 4 * i) as usize;
    let kind = match u(5) { 0 => Kind::Sigproc, 1 => Kind::Psrfits, _ => return Err(bad("made by a newer psrpack")) };
    let l = Layout { size: q(0), off: q(1), per: q(2), stride: q(3), chunks: q(4), width: u(0), nchan: u(2), npol: u(3), nbits: u(4), kind };
    let (block, small, sum) = (u(1), q(8), u32_at(&a, 72));
    let l = l.sound().map_err(|_| bad("damaged header"))?;
    if block == 0 || block > 1 << 24 || block * l.width > 1 << 32 || small > packed || l.other() > 1 << 36 { return Err(bad("damaged header")); }
    let mut o = vec![0; small as usize];
    f.read_exact(&mut o)?;
    let nb = l.nsamp().div_ceil(block as u64);
    let end = nb.checked_mul(8).and_then(|x| packed.checked_sub(x + 12)).ok_or_else(|| bad("cut short"))?;
    let mut e = vec![0; nb as usize * 8 + 12];
    f.read_exact_at(&mut e, end)?;
    let n = nb as usize * 8;
    if &e[n + 4..] != b"PSRPACKE" { return Err(bad("cut short or damaged at its end")); }
    if crc(&[&m[..], &a, &o, &e[..n]].concat()) != u32_at(&e, n) { return Err(bad("damaged header or index")); }
    let mut other = Vec::new();
    flate2::read::ZlibDecoder::new(&o[..]).take(l.other() + 1).read_to_end(&mut other)?;
    if other.len() as u64 != l.other() || crc(&other) != sum { return Err(bad("damaged header")); }
    let tail = other.split_off((l.other() - (l.size - l.end())) as usize);
    let gaps = regroup(&other.split_off(l.off as usize), l.gap() as usize, true);
    let index = e[..n].chunks(8).map(|c| u64_at(c, 0)).collect();
    Ok(Packed { f, packed, width: l.width, layout: l, block, head: other, gaps, tail, index, end })
}

/// Hands every block's samples, in order, to TAKE: (the first one's number, the bytes).
fn each(z: &Packed, mut take: impl FnMut(u64, &mut Vec<u8>) -> Result<()>) -> Result<()> {
    let top = 4 + 4 * z.width;
    std::thread::scope(|s| {
        let (rx, back) = ahead(s, z.index.len() as u64, move |i, mut v| {
            let (a, b) = z.place(i as usize)?;
            let n = (b - a) as usize;
            v.resize(n + rans::PAD, 0);
            z.f.read_exact_at(&mut v[..n], a)?;
            Ok(v)
        });
        let mut raw = Vec::new();
        for (i, v) in rx.into_iter().enumerate() {
            let v = v?;
            let at = i as u64 * z.block as u64;
            let rows = (z.nsamp() - at).min(z.block as u64) as usize;
            raw.resize(rows * z.width, 0);
            let len: Vec<u32> = v[4..top].chunks(4).map(|c| u32_at(c, 0)).collect();
            uncode(&len, &v[top..], rows, 0, &mut raw).map_err(|e| bad(format!("damaged: block {}: {}", i, e)))?;
            if crc(&raw) != u32_at(&v, 0) { return Err(bad(format!("damaged: block {}: its checksum does not match", i))); }
            let _ = back.try_send(v);
            take(at, &mut raw)?;
        }
        Ok(())
    })
}

pub fn unpack(inp: &str, out: &str) -> Result<(u64, u64)> {
    let z = open(inp)?;
    make(out, |f| std::thread::scope(|s| {
        let (tx, rx) = sync_channel::<(u64, Vec<u8>)>(1);
        let (back, spare) = sync_channel::<Vec<u8>>(3);
        let (z, l) = (&z, &z.layout);
        let writer = s.spawn(move || -> Result<()> {
            f.set_len(l.size)?;
            f.write_all_at(&z.head, 0)?;
            for (row, b) in rx {
                for (p, i, n) in l.spans(row, b.len() / l.width) { f.write_all_at(&b[i..i + n], p)?; }
                let _ = back.try_send(b);
            }
            if l.gap() > 0 { for (i, g) in z.gaps.chunks(l.gap() as usize).enumerate() { f.write_all_at(g, l.off + i as u64 * l.stride + l.chunk())?; } }
            f.write_all_at(&z.tail, l.end())
        });
        let r = each(z, |at, b| tx.send((at, std::mem::replace(b, spare.try_recv().unwrap_or_default()))).map_err(|_| bad("not written")));
        drop(tx);
        writer.join().unwrap().and(r) // the writer's own error, if it has one, says more
    }))?;
    Ok((z.layout.size, z.packed))
}

pub fn check(inp: &str, orig: Option<&String>) -> Result<(u64, u64)> {
    let z = open(inp)?;
    let f = orig.map(File::open).transpose()?;
    if let Some(f) = &f {
        if f.metadata()?.len() != z.layout.size { return Err(bad("the original has another size")); }
        let (a, g, t) = z.layout.read_other(f)?;
        if a != z.head || g != z.gaps || t != z.tail { return Err(bad("differs from the original outside its samples")); }
    }
    let mut b = Vec::new();
    each(&z, |at, raw| {
        if let Some(f) = &f {
            b.resize(raw.len(), 0);
            z.layout.read_samples(f, at, &mut b)?;
            if &b != raw { return Err(bad(format!("differs from the original after sample {}", at))); }
        }
        Ok(())
    })?;
    Ok((z.layout.size, z.packed))
}

impl Packed {
    pub fn nsamp(&self) -> u64 { self.layout.nsamp() }
    /// Where block I is in the packed file: (start, end).
    fn place(&self, i: usize) -> Result<(u64, u64)> {
        let (a, b) = (*self.index.get(i).ok_or_else(|| bad("damaged index"))?, *self.index.get(i + 1).unwrap_or(&self.end));
        if b > self.end || a.checked_add(4 + 4 * self.width as u64).is_none_or(|x| x > b) { return Err(bad("damaged index")); }
        Ok((a, b))
    }

    /// The original before its first sample: the SIGPROC header; for PSRFITS, all headers up to SUBINT's and its first row's
    /// other columns.
    pub fn header(&self) -> &[u8] { &self.head }

    /// Samples S0 .. S0 + N of columns C0 .. C0 + NC into OUT ([sample][column]). Only those columns are read from the
    /// disk, in each block the samples touch (a column's block is decoded whole). Each column's end is checked: damage in
    /// what is read is an error.
    pub fn read(&self, s0: u64, n: usize, c0: usize, nc: usize, out: &mut [u8]) -> Result<()> {
        if out.len() != n * nc { return Err(bad("the buffer has another size")); }
        if n == 0 || nc == 0 { return Ok(()); }
        if s0.checked_add(n as u64).is_none_or(|e| e > self.nsamp()) || c0.checked_add(nc).is_none_or(|e| e > self.width) {
            return Err(Error::new(ErrorKind::InvalidInput, format!("outside the file: {} samples of {} columns", self.nsamp(), self.width)));
        }
        let bl = self.block as u64;
        for b in s0 / bl..=(s0 + n as u64 - 1) / bl {
            let (at, end) = self.place(b as usize)?;
            let mut l = vec![0; 4 * (c0 + nc)];
            self.f.read_exact_at(&mut l, at + 4)?;
            let len: Vec<u32> = l.chunks(4).map(|c| u32_at(c, 0)).collect();
            let bytes = |x: &[u32]| x.iter().map(|&x| x as u64).sum::<u64>();
            let (skip, size) = (at + 4 + 4 * self.width as u64 + bytes(&len[..c0]), bytes(&len[c0..]));
            if skip + size > end { return Err(bad(format!("damaged: block {}: its lengths", b))); }
            let mut buf = vec![0; size as usize + rans::PAD];
            self.f.read_exact_at(&mut buf[..size as usize], skip)?;
            let first = b * bl;
            let rows = (self.nsamp() - first).min(bl) as usize;
            let (a, z) = (s0.max(first), (s0 + n as u64).min(first + rows as u64)); // the samples wanted of this block
            let part = &mut out[(a - s0) as usize * nc..(z - s0) as usize * nc];
            uncode(&len[c0..], &buf, rows, (a - first) as usize, part).map_err(|e| bad(format!("damaged: block {}: {}", b, e)))?;
        }
        Ok(())
    }
}

/// The header with the first sample S0 later and channels C0 .. C0 + NC only (fch1, nchans, tstart, and nsamples if given).
fn part_header(h: &[u8], s0: u64, n: u64, c0: usize, nc: usize) -> Result<Vec<u8>> {
    let mut out = h.to_vec();
    let find = |k: &str| -> Option<usize> {
        let key = [&(k.len() as i32).to_le_bytes()[..], k.as_bytes()].concat();
        h.windows(key.len()).position(|w| w == key).map(|p| p + key.len())
    };
    let double = |p: usize| f64::from_le_bytes(h[p..p + 8].try_into().unwrap());
    let need = |k: &str| find(k).ok_or_else(|| bad(format!("the header has no {}", k)));
    let p = need("nchans")?;
    out[p..p + 4].copy_from_slice(&(nc as i32).to_le_bytes());
    if c0 > 0 { let (p, q) = (need("fch1")?, need("foff")?); out[p..p + 8].copy_from_slice(&(double(p) + c0 as f64 * double(q)).to_le_bytes()); }
    if s0 > 0 { let (p, q) = (need("tstart")?, need("tsamp")?); out[p..p + 8].copy_from_slice(&(double(p) + s0 as f64 * double(q) / 86400.0).to_le_bytes()); }
    if let Some(p) = find("nsamples") { out[p..p + 4].copy_from_slice(&(n as i32).to_le_bytes()); }
    Ok(out)
}

/// A filterbank of a part of INP, with its header put right.
pub fn get(inp: &str, out: &str, s: (u64, Option<u64>), c: (usize, Option<usize>)) -> Result<(u64, u64)> {
    let z = open(inp)?;
    if z.layout.kind != Kind::Sigproc || z.layout.nbits != 8 || z.layout.npol != 1 { return Err(Error::new(ErrorKind::Unsupported, "get makes parts of 8-bit SIGPROC filterbanks only")); }
    let (s1, c1) = (s.1.unwrap_or(z.nsamp()), c.1.unwrap_or(z.width));
    if s.0 >= s1 || s1 > z.nsamp() || c.0 >= c1 || c1 > z.width { return Err(Error::new(ErrorKind::InvalidInput, format!("nothing there: the file has {} samples of {} channels", z.nsamp(), z.width))); }
    let nc = c1 - c.0;
    let head = part_header(&z.head, s.0, s1 - s.0, c.0, nc)?;
    let n = make(out, |f| -> Result<u64> {
        let mut w = f;
        w.write_all(&head)?;
        let (mut at, mut b) = (s.0, Vec::new());
        while at < s1 {
            let n = (s1 - at).min(z.block as u64 - at % z.block as u64) as usize;
            b.resize(n * nc, 0);
            z.read(at, n, c.0, nc, &mut b)?;
            w.write_all(&b)?;
            at += n as u64;
        }
        Ok(head.len() as u64 + (s1 - s.0) * nc as u64)
    })?;
    Ok((n, z.packed))
}

// ---------------------------------------------------------------- for other languages (psrpack.py)

use std::ffi::{c_char, c_int, CStr};

fn say(e: &Error, err: *mut c_char, n: usize) {
    if err.is_null() || n == 0 { return; }
    let m = e.to_string();
    let k = m.len().min(n - 1);
    // SAFETY: the caller gives N writable bytes at ERR
    unsafe { std::ptr::copy_nonoverlapping(m.as_ptr() as *const c_char, err, k); *err.add(k) = 0; }
}

/// Opens PATH; INFO gets samples, bytes a sample, samples a block, header bytes, channels, polarisations, bits, kind. Null and a message in ERR when it can't.
/// # Safety
/// PATH ends in 0, INFO has 8 places, ERR has N bytes.
#[no_mangle]
pub unsafe extern "C" fn psrpack_open(path: *const c_char, info: *mut u64, err: *mut c_char, n: usize) -> *mut Packed {
    let r = CStr::from_ptr(path).to_str().map_err(|_| bad("the name is not UTF-8")).and_then(open);
    match r {
        Ok(z) => {
            for (i, v) in [z.nsamp(), z.width as u64, z.block as u64, z.head.len() as u64, z.layout.nchan as u64, z.layout.npol as u64, z.layout.nbits as u64, z.layout.kind as u64].into_iter().enumerate() { *info.add(i) = v; }
            Box::into_raw(Box::new(z))
        }
        Err(e) => { say(&e, err, n); std::ptr::null_mut() }
    }
}

/// # Safety
/// Z is psrpack_open's; OUT has the header's bytes.
#[no_mangle]
pub unsafe extern "C" fn psrpack_header(z: *const Packed, out: *mut u8) { std::ptr::copy_nonoverlapping((*z).head.as_ptr(), out, (*z).head.len()) }

/// `Packed::read`; 0, or 1 and a message in ERR.
/// # Safety
/// Z is psrpack_open's; OUT has N * NC bytes; ERR has NE.
#[no_mangle]
pub unsafe extern "C" fn psrpack_read(z: *const Packed, s0: u64, n: u64, c0: u64, nc: u64, out: *mut u8, err: *mut c_char, ne: usize) -> c_int {
    match (*z).read(s0, n as usize, c0 as usize, nc as usize, std::slice::from_raw_parts_mut(out, (n * nc) as usize)) {
        Ok(()) => 0,
        Err(e) => { say(&e, err, ne); 1 }
    }
}

/// # Safety
/// Z is psrpack_open's, and not used again.
#[no_mangle]
pub unsafe extern "C" fn psrpack_close(z: *mut Packed) { if !z.is_null() { drop(Box::from_raw(z)) } }
