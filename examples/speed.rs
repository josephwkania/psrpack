// Copyright (C) 2026 Joseph William Kania
// SPDX-License-Identifier: GPL-3.0-or-later
//! The coder alone, on one thread, in memory: a block of a file's samples put in channel order, coded, decoded.
//!   cargo run --release --example speed FILE...
use psrpack::{layout, order::gather, rans, rans::Simd};
use std::{fs::File, os::unix::fs::FileExt, time::Instant};

fn main() {
    for name in std::env::args().skip(1) {
        let f = File::open(&name).unwrap();
        let l = layout(&f).unwrap();
        let n = (l.per as usize).min(1 << 17).min((1 << 29) / l.width); // within one chunk
        let mut x = vec![0; n * l.width];
        f.read_exact_at(&mut x, l.off + l.chunks / 2 * l.stride + (l.per - n as u64) / 2 * l.width as u64).unwrap();
        let (mut took, mut size) = ([0.0; 3], 0);
        let (mut cols, mut packed, mut work, mut y) = (Vec::new(), Vec::new(), rans::Work::default(), vec![0; n]);
        for simd in [Simd::None, Simd::Avx2, Simd::Avx512].into_iter().filter(|&s| s <= Simd::best()) {
        for _ in 0..2 { // the second time counts: the first has the memory to get
            (took, size) = ([0.0; 3], 0);
            for a in (0..l.width).step_by(64) {
                let t = Instant::now();
                gather(&x, l.width, a, (a + 64).min(l.width), &mut cols);
                took[0] += t.elapsed().as_secs_f64();
                let t = Instant::now();
                packed.clear();
                let mut at = vec![0];
                for c in cols.chunks(n) { rans::encode(c, &mut packed, &mut work, simd); at.push(packed.len()); }
                took[1] += t.elapsed().as_secs_f64();
                size += packed.len();
                packed.resize(packed.len() + rans::PAD, 0);
                let t = Instant::now();
                for k in 1..at.len() { rans::decode(&packed, at[k - 1], at[k], &mut y, simd).unwrap(); }
                took[2] += t.elapsed().as_secs_f64();
            }
        }
        let mb = x.len() as f64 / 1e6;
        println!("{} {:?}: {:.0} MB, ratio {:.2}; one thread, MB/s: channel order {:.0}, coding {:.0}, both {:.0}; decoding {:.0}", name.rsplit('/').next().unwrap(), simd, mb,
                 x.len() as f64 / size as f64, mb / took[0], mb / took[1], mb / (took[0] + took[1]), mb / took[2]);
        }
    }
}
