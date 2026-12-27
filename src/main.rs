// Copyright (C) 2026 Joseph William Kania
// SPDX-License-Identifier: GPL-3.0-or-later
//! psrpack: radio telescopes' search-mode data (SIGPROC filterbanks, PSRFITS) packed without loss.
//!
//!   psrpack pack   IN OUT.psrz [-t threads]        every block is unpacked again and compared before it is written
//!   psrpack unpack IN.psrz OUT [-t threads]
//!   psrpack check  IN.psrz [ORIGINAL]              its checksums; with ORIGINAL, every byte against it too
//!   psrpack get    IN.psrz OUT.fil [-s FIRST:END] [-c FIRST:END]   samples and channels FIRST up to END (either may be left
//!                                                  out), as a filterbank with its header put right (8-bit SIGPROC)
//!   psrpack info   IN.psrz
//! OUT must not exist; it appears under its name only when it is complete and on the disk. IN is never changed.
use psrpack::{check, get, open, pack, unpack};
use std::io::Write;
use std::time::Instant;

/// println!, but no panic when nobody reads it any more (`psrpack info x | head -1`).
macro_rules! say { ($($x:tt)*) => {{ let _ = writeln!(std::io::stdout(), $($x)*); }} }

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    if let Some(i) = a.iter().position(|x| x == "-t") {
        let n = a.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or_else(|| { eprintln!("psrpack: -t needs a number"); std::process::exit(2) });
        rayon::ThreadPoolBuilder::new().num_threads(n).build_global().unwrap();
        a.drain(i..i + 2);
    }
    fn range(a: &mut Vec<String>, flag: &str) -> (u64, Option<u64>) {
        let Some(i) = a.iter().position(|x| x == flag) else { return (0, None) };
        let v = a.get(i + 1).cloned().unwrap_or_default();
        a.drain(i..(i + 2).min(a.len()));
        let p = |x: &str| if x.is_empty() { Some(None) } else { x.parse::<u64>().ok().map(Some) };
        match v.split_once(':').and_then(|(x, y)| Some((p(x)?, p(y)?))) {
            Some((x, y)) => (x.unwrap_or(0), y),
            None => { eprintln!("psrpack: {} needs FIRST:END", flag); std::process::exit(2) }
        }
    }
    let (s, c) = if a.first().is_some_and(|x| x == "get") { (range(&mut a, "-s"), range(&mut a, "-c")) } else { ((0, None), (0, None)) };
    let t = Instant::now();
    let r = match (a.first().map(|s| s.as_str()), a.len()) {
        (Some("pack"), 3) => pack(&a[1], &a[2]),
        (Some("unpack"), 3) => unpack(&a[1], &a[2]),
        (Some("check"), 2 | 3) => check(&a[1], a.get(2)),
        (Some("get"), 3) => get(&a[1], &a[2], s, (c.0 as usize, c.1.map(|x| x as usize))),
        (Some("info"), 2) => open(&a[1]).map(|z| { say!("{:?}: {} samples of {} channels, {} polarisation(s), {} bits; {} blocks of {} samples", z.layout.kind, z.nsamp(), z.layout.nchan, z.layout.npol, z.layout.nbits, z.index.len(), z.block); (z.layout.size, z.packed) }),
        _ => { eprintln!("usage: psrpack pack IN OUT.psrz | unpack IN.psrz OUT | get IN.psrz OUT.fil [-s FIRST:END] [-c FIRST:END] | check IN.psrz [ORIGINAL] | info IN.psrz   [-t threads]"); std::process::exit(2) }
    };
    match r {
        Ok((n, z)) => { let s = t.elapsed().as_secs_f64(); say!("{}: {} bytes, packed {} ({:.1}% saved), {:.1} s, {:.0} MB/s", a[0], n, z, 100.0 - 100.0 * z as f64 / n.max(1) as f64, s, n as f64 / 1e6 / s) }
        Err(e) => { eprintln!("psrpack: {}: {}", a[1], e); std::process::exit(1) }
    }
}
