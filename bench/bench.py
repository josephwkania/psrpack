# Copyright (C) 2026 Joseph William Kania
# SPDX-License-Identifier: GPL-3.0-or-later
"""psrpack against general compressors on real files.   bench.py [--threads 16] [--slow] FILE...

Every method gets the same samples: the middle of the file, at most 512 MB; those marked * its first 64 MB, for their slowness (compare
them with the psrpack row that is marked so too).
"by channel": the samples of each byte column put together first, which any compressor gains from. Everything is unpacked
and compared. Sizes are of the samples alone, so psrpack's here is the packed file less the packed headers. Work is done in
$TMPDIR: point it at memory to time the coding, not the disk. Needs numpy, zstandard, blosc2, flacarray; what is missing is
left out. Prints a Markdown table."""
import argparse
import bz2
import gzip
import lzma
import os
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

import numpy as np

TOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(TOP, "python"))
from psrpack import PsrPack  # noqa: E402

EXE = os.path.join(TOP, "target", "release", "psrpack")


def entropy(x):
    """Bits a byte: (all columns together, each column by itself)."""
    def h(c):
        c = c[c > 0] / float(c.sum())
        return -(c * np.log2(c)).sum()
    n = np.array([np.bincount(x[:, i], minlength=256) for i in range(x.shape[1])])
    return h(n.sum(0)), np.mean([h(c) for c in n])


def fil(path, x):
    """The samples X as a filterbank of 8-bit columns."""
    def s(w):
        return np.int32(len(w)).tobytes() + w
    with open(path, "wb") as f:
        f.write(s(b"HEADER_START") + s(b"nchans") + np.int32(x.shape[1]).tobytes() + s(b"nbits") + np.int32(8).tobytes() + s(b"HEADER_END"))
        x.tofile(f)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("files", nargs="+")
    ap.add_argument("--threads", type=int, default=16)
    ap.add_argument("--slow", action="store_true", help="gzip -9, bzip2, xz and zstd -19 too")
    a = ap.parse_args()
    pool = ThreadPoolExecutor(a.threads)
    for name in a.files:
        with tempfile.TemporaryDirectory() as t:
            whole = os.path.join(t, "whole.psrz")
            r = subprocess.run([EXE, "pack", name, whole, "-t", str(a.threads)], stdout=subprocess.PIPE, universal_newlines=True, check=True).stdout
            subprocess.run([EXE, "check", whole, name, "-t", str(a.threads)], stdout=subprocess.DEVNULL, check=True)
            z = PsrPack(whole)
            size, packed = os.path.getsize(name), os.path.getsize(whole)
            n = min(z.nsamp, (1 << 29) // z.ncol)
            x = z.read((z.nsamp - n) // 2, n)
            about = "%s, %d channels, %d pol, %d bits" % (z.kind.upper(), z.nchans, z.npol, z.nbits)
            z.close()
            os.remove(whole)
            one, each = entropy(x)
            print("\n**%s** (%s; %.0f MB)\n\nWhole file with psrpack: %d to %d bytes, **%.1f%% saved** (%s MB/s with %d threads). Entropy of a byte: %.2f bits with one table for all, "
                  "%.2f with one a channel (%.1f%% to save).\n\n| Method | Saved | In, MB/s | Out, MB/s | Threads |\n|---|---|---|---|---|" % (
                      os.path.basename(name), about, size / 1e6, size, packed, 100 - 100.0 * packed / size, r.split(",")[-1].split()[0], a.threads, one, each, 100 - 12.5 * each), flush=True)

            def row(what, got, raw, t1, t2, threads):
                print("| %s | %.1f%% | %.0f | %.0f | %d |" % (what, 100 - 100.0 * got / raw, raw / 1e6 / t1, raw / 1e6 / t2, threads), flush=True)

            def parts(y, columns):
                k = max(1, z.ncol // 64)
                return [np.ascontiguousarray(y[:, i::k].T if columns else p).tobytes() for i, p in enumerate(np.array_split(y, k))]

            def bench(what, pack, unpack, y, columns, threads):
                do = pool.map if threads > 1 else map
                t0 = time.time()
                b = parts(y, columns) if threads == 1 else list(pool.map(lambda i: parts_one(y, columns, i), range(max(1, z.ncol // 64))))
                c = list(do(pack, b))
                t1 = time.time()
                d = list(do(unpack, c))
                t2 = time.time()
                assert d == b, what
                row(what, sum(map(len, c)), y.size, t1 - t0, t2 - t1, threads)

            def parts_one(y, columns, i):
                k = max(1, z.ncol // 64)
                return np.ascontiguousarray(y[:, i::k].T).tobytes() if columns else np.array_split(y, k)[i].tobytes()
            few = x[:(1 << 26) // z.ncol]
            if a.slow:
                for lab, f, g in (("gzip -9", lambda b: gzip.compress(b, 9), gzip.decompress), ("bzip2 -9", bz2.compress, bz2.decompress),
                                  ("xz -6", lambda b: lzma.compress(b, preset=6), lzma.decompress)):
                    for col in (False, True):
                        bench(lab + (", by channel" if col else "") + " *", f, g, few, col, a.threads)
            try:
                import zstandard
                for lev in (1, 3) + ((19,) if a.slow else ()):
                    for col in (False, True):
                        bench("zstd -%d" % lev + (", by channel" if col else "") + (" *" if lev > 9 else ""), lambda b: zstandard.ZstdCompressor(level=lev).compress(b),
                              lambda b: zstandard.ZstdDecompressor().decompress(b), few if lev > 9 else x, col, a.threads)
            except ImportError:
                pass
            try:
                import blosc2
                for codec, lab, lev in ((blosc2.Codec.LZ4, "LZ4", 5), (blosc2.Codec.ZSTD, "zstd -5", 5)):
                    for col in (False, True):
                        t0 = time.time()
                        b = (np.ascontiguousarray(x.T) if col else x).tobytes()
                        c = blosc2.compress2(b, codec=codec, clevel=lev, filters=[blosc2.Filter.BITSHUFFLE], typesize=1, nthreads=a.threads)
                        t1 = time.time()
                        d = blosc2.decompress2(c, nthreads=a.threads)
                        t2 = time.time()
                        assert d == b
                        row("bitshuffle + " + lab + (", by channel" if col else ""), len(c), x.size, t1 - t0, t2 - t1, a.threads)
            except ImportError:
                pass
            try:
                from flacarray import FlacArray
                y = np.ascontiguousarray(few.T).astype(np.int32)
                t0 = time.time()
                c = FlacArray.from_array(y)
                t1 = time.time()
                assert (c.to_array() == y).all()
                row("FLAC (flacarray), by channel *", c.nbytes, few.size, t1 - t0, time.time() - t1, 1)
            except ImportError:
                pass
            s = [os.path.join(t, q) for q in ("s.fil", "s.psrz", "s.out")]
            for y, threads in ((few, a.threads), (x, 1), (x, a.threads)):
                fil(s[0], y)
                took = []
                for q in (["pack", s[0], s[1]], ["unpack", s[1], s[2]]):
                    r = subprocess.run([EXE] + q + ["-t", str(threads)], stdout=subprocess.PIPE, universal_newlines=True, check=True).stdout
                    took.append(y.size / 1e6 / float(r.split(",")[-1].split()[0]))
                row("**psrpack**" + (" *" if y is few else ""), os.path.getsize(s[1]), y.size, took[0], took[1], threads)
                os.remove(s[1])
                os.remove(s[2])


if __name__ == "__main__":
    main()
