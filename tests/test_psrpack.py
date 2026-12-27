# Copyright (C) 2026 Joseph William Kania
# SPDX-License-Identifier: GPL-3.0-or-later
"""psrpack against made-up files: SIGPROC and PSRFITS of 1 to 16 bits, odd sizes, reading parts, damage.

    cargo build --release && python -m pytest tests
"""
import os
import random
import resource
import signal
import struct
import subprocess
import sys

import numpy as np
import pytest

TOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(TOP, "python"))
from psrpack import PsrPack  # noqa: E402

EXE = os.environ.get("PSRPACK", os.path.join(TOP, "target", "release", "psrpack"))


def run(*a, ok=True, limit=None):
    """The command's output. OK: whether it should succeed. LIMIT: bytes it may write to a file, as if the disk were full."""
    def full():
        signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
        resource.setrlimit(resource.RLIMIT_FSIZE, (limit, limit))
    r = subprocess.run([EXE] + [str(x) for x in a], stdout=subprocess.PIPE, stderr=subprocess.PIPE, universal_newlines=True, preexec_fn=full if limit else None)
    assert (r.returncode == 0) == ok and r.returncode in (0, 1, 2), r
    return r.stdout + r.stderr


def samples(n, width, bits=8, seed=1):
    """Noise with a level and scatter of each column's own; some dead columns."""
    r = np.random.RandomState(seed)
    if bits < 8:
        return r.binomial(255, 0.5, (n, width)).astype(np.uint8) if bits == 4 else r.randint(0, 256, (n, width)).astype(np.uint8)
    x = r.uniform(5, 200, width) + r.uniform(0.5, 6, width) * r.randn(n, width)
    x[:, ::17] = 0
    return np.clip(np.rint(x), 0, 255).astype(np.uint8)


def fil(path, x, nbits=8, nifs=1, extra=b""):
    def s(w):
        return struct.pack("<i", len(w)) + w.encode()
    h = s("HEADER_START") + s("source_name") + s("made up")
    for k, v in (("nchans", x.shape[1] * 8 // nbits // nifs), ("nbits", nbits), ("nifs", nifs)):
        h += s(k) + struct.pack("<i", v)
    for k, v in (("tsamp", 64e-6), ("tstart", 60000.5), ("fch1", 1500.0), ("foff", -0.5)):
        h += s(k) + struct.pack("<d", v)
    with open(str(path), "wb") as f:
        f.write(h + s("HEADER_END") + x.tobytes() + extra)
    return x


def fits(path, x, nsblk, nchan, npol=1, nbits=8, extra=b"", after=b""):
    """A PSRFITS file: a primary header, a table before SUBINT, SUBINT with its scales, whatever follows."""
    def hdu(cards):
        b = "".join("{:<80}".format(c) for c in cards + ["END"])
        return b.ljust(-(-len(b) // 2880) * 2880).encode()

    def c(k, v):
        return "{:<8}= {:>20} / x".format(k, v) if not isinstance(v, str) else "{:<8}= '{:<8}' / a string".format(k, v)

    def pad(b):
        return b + b"\0" * (-len(b) % 2880)
    rows, r = len(x) // nsblk, np.random.RandomState(5)
    freq, scl = np.linspace(1500, 1200, nchan).astype(">f8").tobytes(), nchan * npol
    data = b"".join(struct.pack(">d", 8.0 * i) + freq + r.uniform(0.9, 1.1, scl).astype(">f4").tobytes() + x[i * nsblk:(i + 1) * nsblk].tobytes()
                    for i in range(rows))
    width = len(data) // max(rows, 1) if rows else 8 + 8 * nchan + 4 * scl + nsblk * x.shape[1]
    b = hdu(["SIMPLE  =                    T", c("BITPIX", 8), c("NAXIS", 0), c("FITSTYPE", "PSRFITS"), c("OBS_MODE", "SEARCH")])
    b += hdu([c("XTENSION", "BINTABLE"), c("BITPIX", 8), c("NAXIS", 2), c("NAXIS1", 10), c("NAXIS2", 3), c("PCOUNT", 0), c("GCOUNT", 1), c("TFIELDS", 1),
              c("TTYPE1", "DATA"), c("TFORM1", "10A"), c("EXTNAME", "HISTORY")]) + pad(b"x" * 30)
    b += hdu([c("XTENSION", "BINTABLE"), c("BITPIX", 8), c("NAXIS", 2), c("NAXIS1", width), c("NAXIS2", rows), c("PCOUNT", 0), c("GCOUNT", 1), c("TFIELDS", 4),
              c("TTYPE1", "OFFS_SUB"), c("TFORM1", "1D"), c("TTYPE2", "DAT_FREQ"), c("TFORM2", "%dD" % nchan), c("TTYPE3", "DAT_SCL"), c("TFORM3", "%dE" % scl),
              c("TTYPE4", "DATA"), c("TFORM4", "%dB" % (nsblk * x.shape[1])), c("EXTNAME", "SUBINT"), c("NCHAN", nchan), c("NPOL", npol), c("NBITS", nbits),
              c("NSBLK", nsblk), c("TBIN", 6.4e-5)]) + pad(data) + after
    with open(str(path), "wb") as f:
        f.write(b)
    return x


def there_and_back(tmp, src):
    a, b = tmp / "x.psrz", tmp / "x.out"
    for f in (a, b):
        if f.exists():
            f.unlink()
    run("pack", src, a)
    run("unpack", a, b)
    assert open(str(src), "rb").read() == open(str(b), "rb").read()
    run("check", a, src)
    return a


@pytest.mark.parametrize("n,extra", [(0, b""), (1, b""), (15, b"abc"), (16, b""), (4096, b""), (140000, b"z" * 99)])
def test_filterbanks_of_any_length(tmp_path, n, extra):
    x = fil(tmp_path / "a.fil", samples(n, 100), extra=extra)
    z = PsrPack(str(there_and_back(tmp_path, tmp_path / "a.fil")))
    assert z.shape == x.shape and z.header["nchans"] == 100 and np.array_equal(z[:], x)


@pytest.mark.parametrize("bits", [1, 2, 4, 8, 16])
def test_other_bits_and_polarisations(tmp_path, bits):
    fil(tmp_path / "a.fil", samples(3000, 128, bits), nbits=bits, nifs=2 if bits < 16 else 1)
    z = PsrPack(str(there_and_back(tmp_path, tmp_path / "a.fil")))
    assert (z.nbits, z.npol, z.ncol, z.nchans * z.npol * bits) == (bits, 2 if bits < 16 else 1, 128, 1024)


@pytest.mark.parametrize("npol,bits,rows", [(1, 8, 3), (4, 8, 7), (1, 4, 5), (2, 2, 2), (1, 1, 1), (1, 8, 0), (1, 8, 40)])
def test_psrfits(tmp_path, npol, bits, rows):
    x = samples(rows * 512, 96 * npol * bits // 8, bits)
    fits(tmp_path / "a.sf", x, 512, 96, npol, bits, after=b"trailing" * 360)
    z = PsrPack(str(there_and_back(tmp_path, tmp_path / "a.sf")))
    assert (z.kind, z.nchans, z.npol, z.nbits, z.shape) == ("psrfits", 96, npol, bits, x.shape)
    assert np.array_equal(z[:], x) and z.header["NSBLK"] == 512 and z.header["TBIN"] == 6.4e-5
    if rows:
        assert np.array_equal(z[500:530, 3:9], x[500:530, 3:9])


def test_psrfits_rows_across_blocks(tmp_path):
    """A block (131,072 samples) ends inside a subintegration."""
    x = fits(tmp_path / "a.sf", samples(290 * 1000, 40), 1000, 40)
    z = PsrPack(str(there_and_back(tmp_path, tmp_path / "a.sf")))
    assert z.block % 1000 and np.array_equal(z[:], x) and np.array_equal(z[131000:132500, 7:9], x[131000:132500, 7:9])


def test_very_wide_samples(tmp_path):
    x = np.resize(np.random.RandomState(1).randint(20, 30, 1000003).astype(np.uint8), (4300, 140000))
    fil(tmp_path / "a.fil", x)                                     # more columns than samples a block; two blocks
    z = PsrPack(str(there_and_back(tmp_path, tmp_path / "a.fil")))
    assert z.block < len(x) and np.array_equal(z[4000:, 139990:], x[4000:, 139990:])


def test_it_reaches_the_entropy(tmp_path):
    x = fil(tmp_path / "a.fil", samples(131072, 64))
    n = np.array([np.bincount(c, minlength=256) for c in x.T], float)
    with np.errstate(divide="ignore", invalid="ignore"):
        entropy = -np.nansum(n * np.log2(n / len(x))) / 8
    assert os.path.getsize(str(there_and_back(tmp_path, tmp_path / "a.fil"))) < 1.01 * entropy


def test_reading_parts(tmp_path):
    x = fil(tmp_path / "a.fil", samples(300000, 70))
    z = PsrPack(str(there_and_back(tmp_path, tmp_path / "a.fil")))
    s = np.s_
    for k in (s[5], s[-1], s[-3:], s[100:200], s[:7, 9], s[7, 9], s[10:50:7, 3:60:11], s[50:10:-3, 20:3:-2], s[3:3], s[:4, 9:9], s[131070:131075], s[:, 69],
              s[131071:262145, 2:66]):
        assert np.array_equal(z[k], x[k]), k
    for k in (s[300000], s[0, 70]):
        with pytest.raises(IndexError):
            z[k]
    run("get", tmp_path / "x.psrz", tmp_path / "p.fil", "-s", "1000:200000", "-c", "10:31")
    run("pack", tmp_path / "p.fil", tmp_path / "p.psrz")
    p = PsrPack(str(tmp_path / "p.psrz"))
    assert np.array_equal(p[:], x[1000:200000, 10:31])
    assert p.header["fch1"] == 1495.0 and abs(p.header["tstart"] - 60000.5 - 0.064 / 86400) < 1e-10 and p.header["nchans"] == 21


def test_damage_is_seen(tmp_path):
    random.seed(1)
    fil(tmp_path / "a.fil", samples(20000, 40))
    good = open(str(there_and_back(tmp_path, tmp_path / "a.fil")), "rb").read()
    for k in range(120):
        b = bytearray(good)
        if k % 4:
            b[random.randrange(len(b))] ^= 1 << random.randrange(8)
        else:
            b = b[:random.randrange(len(b))]
        (tmp_path / "d.psrz").write_bytes(bytes(b))
        run("check", tmp_path / "d.psrz", ok=False)


def test_damage_in_the_part_that_is_read(tmp_path):
    random.seed(2)
    x = fil(tmp_path / "a.fil", samples(20000, 40))
    good = open(str(there_and_back(tmp_path, tmp_path / "a.fil")), "rb").read()
    seen = 0
    for k in range(80):
        b = bytearray(good)
        b[random.randrange(600, len(b) - 40)] ^= 1 << k % 8
        (tmp_path / "d.psrz").write_bytes(bytes(b))
        with PsrPack(str(tmp_path / "d.psrz")) as z:
            for c in range(0, 40, 8):                              # right or an error, never wrong
                try:
                    assert np.array_equal(z.read(100, 50, c, 8), x[100:150, c:c + 8])
                except OSError as e:
                    assert "damaged" in str(e)
                    seen += 1
    assert seen >= 80
    run("get", tmp_path / "d.psrz", tmp_path / "p.fil", ok=False)
    assert not (tmp_path / "p.fil").exists()


def leftovers(tmp):
    return [f for f in os.listdir(str(tmp)) if ".part" in f]


def test_a_full_disk_leaves_nothing_behind(tmp_path):
    fil(tmp_path / "a.fil", samples(300000, 64))
    z = there_and_back(tmp_path, tmp_path / "a.fil")
    for a in (("pack", tmp_path / "a.fil", tmp_path / "n.psrz"), ("unpack", z, tmp_path / "n.fil"), ("get", z, tmp_path / "n.fil", "-c", "1:60")):
        out = run(*a, ok=False, limit=1000000)
        assert "too large" in out.lower(), out
        assert not os.path.exists(str(a[2])) and not leftovers(tmp_path)


def test_check_finds_another_original(tmp_path):
    x = fits(tmp_path / "a.sf", samples(40 * 512, 96), 512, 96)
    z, good = there_and_back(tmp_path, tmp_path / "a.sf"), open(str(tmp_path / "a.sf"), "rb").read()
    size = len(good)
    first = good.index(x[:4].tobytes())
    for at, words in ((100, "outside its samples"), (first - 5, "outside its samples"), (first + 50, "after sample"), (size - 1, "outside its samples")):
        b = bytearray(good)
        b[at] ^= 1
        (tmp_path / "b.sf").write_bytes(bytes(b))
        assert words in run("check", z, tmp_path / "b.sf", ok=False)
    (tmp_path / "b.sf").write_bytes(good + b"x")
    assert "another size" in run("check", z, tmp_path / "b.sf", ok=False)


def test_threads_give_the_same_file(tmp_path):
    fil(tmp_path / "a.fil", samples(150000, 70))
    run("pack", tmp_path / "a.fil", tmp_path / "1.psrz", "-t", 1)
    run("pack", tmp_path / "a.fil", tmp_path / "7.psrz", "-t", 7)
    assert (tmp_path / "1.psrz").read_bytes() == (tmp_path / "7.psrz").read_bytes()


def test_info_and_wrong_commands(tmp_path):
    fits(tmp_path / "a.sf", samples(5 * 512, 24, 2), 512, 96, 1, 2)
    z = there_and_back(tmp_path, tmp_path / "a.sf")
    assert "2560 samples of 96 channels, 1 polarisation(s), 2 bits" in run("info", z)
    for a in ((), ("pack",), ("frob", "a", "b"), ("info", z, "-t", "many"), ("get", z, tmp_path / "p.fil", "-s", "5")):
        assert run(*a, ok=False)
    assert "8-bit SIGPROC" in run("get", z, tmp_path / "p.fil", ok=False)


def test_damaged_and_foreign_originals(tmp_path):
    fil(tmp_path / "a.fil", samples(100, 40))
    fits(tmp_path / "a.sf", samples(2 * 512, 96), 512, 96)
    b, s = (tmp_path / "a.fil").read_bytes(), (tmp_path / "a.sf").read_bytes()
    for bad, words in ((b[:60], "cut short|damaged"), (b.replace(b"nchans" + struct.pack("<i", 40), b"nchans" + struct.pack("<i", 0)), "whole bytes"), (s[:3000], "cut short|no SUBINT"), (s[:2880], "no SUBINT"),
                       (s.replace(b"SUBINT  ", b"SUBINX  "), "no SUBINT"), (s.replace(b"'DATA    '", b"'DATE    '"), "no DATA"),
                       (s.replace(b"NSBLK   =                  512", b"NSBLK   =                  513"), "not search-mode"), (s[:-6000], "do not fit")):
        (tmp_path / "bad").write_bytes(bad)
        out = run("pack", tmp_path / "bad", tmp_path / "n.psrz", ok=False)
        assert any(w in out for w in words.split("|")), (words, out)
        assert not (tmp_path / "n.psrz").exists() and not leftovers(tmp_path)


def test_files_of_version_0_2(tmp_path):
    z = os.path.join(TOP, "tests", "data", "v0.2.psrz")
    x = (np.random.RandomState(2).randint(0, 12, (3000, 16, 4)).sum(2) + 12 * np.arange(16)).astype(np.uint8)
    fil(tmp_path / "a.fil", x)
    run("check", z, tmp_path / "a.fil")
    run("unpack", z, tmp_path / "b.fil")
    assert (tmp_path / "a.fil").read_bytes() == (tmp_path / "b.fil").read_bytes()
    assert np.array_equal(PsrPack(z)[100:200, 3:9], x[100:200, 3:9])
    b = bytearray(open(z, "rb").read())
    b[7:8] = b"3"
    (tmp_path / "new.psrz").write_bytes(bytes(b))
    assert "newer psrpack" in run("check", tmp_path / "new.psrz", ok=False)


def test_channels_that_wander(tmp_path):
    r = np.random.RandomState(5)
    x = samples(70000, 24)
    y = x.copy()
    y[:, ::4] = np.clip(120 + np.cumsum(r.randint(-1, 2, (len(x), 6)), 0) // 4, 0, 255)
    fil(tmp_path / "a.fil", y)
    z = there_and_back(tmp_path, tmp_path / "a.fil")
    assert np.array_equal(PsrPack(str(z))[69000:, 3:9], y[69000:, 3:9])
    size = os.path.getsize(str(z))
    for c in range(0, 24, 4):                                      # their part of the file: under 1.5 bits a sample
        y[:, c] = 7
    fil(tmp_path / "b.fil", y)
    assert size - os.path.getsize(str(there_and_back(tmp_path, tmp_path / "b.fil"))) < 6 * 70000 * 1.5 / 8


def test_it_refuses(tmp_path):
    fil(tmp_path / "a.fil", samples(100, 40))
    z = there_and_back(tmp_path, tmp_path / "a.fil")
    assert "exists" in run("pack", tmp_path / "a.fil", z, ok=False)
    (tmp_path / "text").write_text("hello" * 1000)
    assert "neither" in run("pack", tmp_path / "text", tmp_path / "t.psrz", ok=False)
    assert not leftovers(tmp_path)
    with pytest.raises(OSError):
        PsrPack(str(tmp_path / "a.fil"))
