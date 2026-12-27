// Copyright (C) 2026 Joseph William Kania
// SPDX-License-Identifier: GPL-3.0-or-later
//! Samples to channel order and back: a matrix of bytes turned over, in tiles of 64 rows, which are in the cache while their
//! columns are written; and those in squares of 16, turned over in registers.

/// The samples being written, by tasks that each have columns of their own.
pub struct Out(pub *mut u8);
// SAFETY: see scatter
unsafe impl Sync for Out {}

const TILE: usize = 64;

/// Turns over N rows of K bytes: byte (i, j), at FROM + i * STEP + j, goes to TO + j * SKIP + i.
/// # Safety
/// Both can be read, or written, there.
unsafe fn turn(from: *const u8, step: usize, to: *mut u8, skip: usize, n: usize, k: usize) {
    let (mut i, q) = (0, if cfg!(target_arch = "x86_64") { 16 } else { usize::MAX });
    while i < n {
        let h = if n - i >= q { q } else { (n - i).min(TILE) };
        let mut j = 0;
        while j < k {
            #[cfg(target_arch = "x86_64")]
            if h == 16 && k - j >= 16 { square(from.add(i * step + j), step, to.add(j * skip + i), skip); j += 16; continue; }
            for r in i..i + h { *to.add(j * skip + r) = *from.add(r * step + j); }
            j += 1;
        }
        i += h;
    }
}

/// `turn` for 16 by 16 bytes. SSE2, which every x86-64 has.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn square(from: *const u8, step: usize, to: *mut u8, skip: usize) {
    use std::arch::x86_64::*;
    let mut a = [_mm_setzero_si128(); 16];
    for (i, r) in a.iter_mut().enumerate() { *r = _mm_loadu_si128(from.add(i * step) as *const __m128i); }
    for _ in 0..4 { // each round interleaves the first half with the second: after four, rows are columns
        let b = a;
        for i in 0..8 { a[2 * i] = _mm_unpacklo_epi8(b[i], b[i + 8]); a[2 * i + 1] = _mm_unpackhi_epi8(b[i], b[i + 8]); }
    }
    for (j, r) in a.iter().enumerate() { _mm_storeu_si128(to.add(j * skip) as *mut __m128i, *r); }
}

/// Columns A .. B of the samples RAW (WIDTH bytes each), one after the other, into COLS.
pub fn gather(raw: &[u8], width: usize, a: usize, b: usize, cols: &mut Vec<u8>) {
    assert!(a <= b && b <= width);
    let n = raw.len() / width;
    cols.resize(n * (b - a), 0);
    for t in (0..n).step_by(TILE) {
        // SAFETY: rows below N of RAW, columns A .. B; COLS has N bytes for each
        unsafe { turn(raw.as_ptr().add(t * width + a), width, cols.as_mut_ptr().add(t), n, TILE.min(n - t), b - a) }
    }
}

/// The inverse: rows FROM .. FROM + N of COLS (ROWS long each) to columns A .. of the samples at OUT.
/// # Safety
/// OUT has N samples of WIDTH bytes, and nobody else has these columns of them.
pub unsafe fn scatter(cols: &[u8], rows: usize, from: usize, n: usize, out: &Out, width: usize, a: usize) {
    let k = cols.len() / rows;
    assert!(a + k <= width && from + n <= rows);
    for t in (0..n).step_by(TILE) {
        let (m, mut c) = (TILE.min(n - t), 0);
        while c < k { // a column is a row here: 16 at a time keep their pages at hand
            let q = 16.min(k - c);
            turn(cols.as_ptr().add(c * rows + from + t), rows, out.0.add(t * width + a + c), width, q, m);
            c += q;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        for (n, width) in [(1usize, 1usize), (15, 40), (16, 16), (17, 33), (64, 64), (100, 7), (300, 129)] {
            let raw: Vec<u8> = (0..n * width).map(|i| (i * 7919 >> 3) as u8).collect();
            for (a, b) in [(0, width), (width / 3, width), (0, width.div_ceil(2))] {
                let mut cols = Vec::new();
                gather(&raw, width, a, b, &mut cols);
                for i in 0..n { for c in a..b { assert_eq!(cols[(c - a) * n + i], raw[i * width + c]); } }
                for (from, m) in [(0, n), (n / 3, n - n / 3), (n / 2, 1)] {
                    let mut back = vec![0xeeu8; m * width];
                    unsafe { scatter(&cols, n, from, m, &Out(back.as_mut_ptr()), width, a) }
                    for i in 0..m { for c in 0..width { assert_eq!(back[i * width + c], if (a..b).contains(&c) { raw[(from + i) * width + c] } else { 0xee }); } }
                }
            }
        }
    }
}
