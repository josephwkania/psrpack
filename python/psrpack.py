# Copyright (C) 2026 Joseph William Kania
# SPDX-License-Identifier: GPL-3.0-or-later
"""Reads parts of a psrpack file (.psrz) as numpy arrays, without unpacking the rest.

    from psrpack import PsrPack
    z = PsrPack("data.psrz")
    z.header                      # {"nchans": 4096, "tsamp": 0.000256, "fch1": ..., "tstart": ...}; PSRFITS: SUBINT's keywords
    z.shape                       # (samples, columns): channels, one polarisation after the other. Below 8 bits: bytes
    z[1000:2000]                  # [1000 samples, all channels], uint8
    z[:, 512]                     # one channel, the whole file
    z[5_000_000:, 100:200]        # as numpy: slices (steps too), single numbers, negative ones
    z.read(start, n, col, ncol) # the same without the slicing
    z.freqs                       # each channel's frequency (MHz)

A channel is coded a block (131,072 samples) at a time: reading few channels is quick, a few samples cost a block. Only what
is asked for is read from the disk. Damage in it raises OSError. Needs numpy and libpsrpack.so, beside this file or in
$PSRPACK_LIB (cargo build --release). Threads: $RAYON_NUM_THREADS, else all.

PSRFITS samples are given as they are stored, before DAT_SCL and DAT_OFFS; z.raw_header has the file up to its first sample.
"""
import ctypes
import os
import struct

import numpy as np

_INT = {"nchans", "nbits", "nifs", "telescope_id", "machine_id", "data_type", "barycentric", "pulsarcentric", "nbeams", "ibeam",
        "nsamples"}
_lib = None


def _load():
    global _lib
    if _lib is None:
        here = os.path.dirname(os.path.abspath(__file__))
        for p in (os.environ.get("PSRPACK_LIB"), os.path.join(here, "libpsrpack.so"),
                  os.path.join(here, "..", "target", "release", "libpsrpack.so"),
                  os.path.join(here, "..", "target", "release", "libpsrpack.dylib")):
            if p and os.path.exists(p):
                break
        else:
            raise OSError("libpsrpack.so is not beside psrpack.py; set PSRPACK_LIB")
        lib = ctypes.CDLL(p)
        u64, ptr = ctypes.c_uint64, ctypes.c_void_p
        lib.psrpack_open.argtypes, lib.psrpack_open.restype = [ctypes.c_char_p, ctypes.POINTER(u64), ctypes.c_char_p, ctypes.c_size_t], ptr
        lib.psrpack_header.argtypes, lib.psrpack_header.restype = [ptr, ptr], None
        lib.psrpack_read.argtypes = [ptr, u64, u64, u64, u64, ptr, ctypes.c_char_p, ctypes.c_size_t]
        lib.psrpack_close.argtypes, lib.psrpack_close.restype = [ptr], None
        _lib = lib
    return _lib


def _cards(b):
    """The keywords of the last FITS header in B (SUBINT's)."""
    out = {}
    for i in range(0, len(b) - 79, 80):
        c = b[i:i + 80].decode("latin-1")
        if c.startswith("XTENSION="):
            out = {}
        if c[8:10] == "= ":
            v = c[10:].strip()
            if v.startswith("'"):
                v = v[1:].split("'")[0].rstrip()
            else:
                v = v.split("/")[0].strip()
                for f in (int, float):
                    try:
                        v = f(v)
                        break
                    except ValueError:
                        pass
                v = {"T": True, "F": False}.get(v, v) if isinstance(v, str) else v
            out[c[:8].rstrip()] = v
        elif c.startswith("END" + " " * 77) and "XTENSION" in out and out.get("EXTNAME") == "SUBINT":
            return out
    return out


def _header(b):
    out, p = {}, 0

    def word():
        nonlocal p
        n = struct.unpack_from("<i", b, p)[0]
        p += 4 + n
        return b[p - n:p].decode("latin-1")
    word()
    while True:
        k = word()
        if k == "HEADER_END":
            return out
        if k in ("source_name", "rawdatafile"):
            out[k] = word()
        elif k in _INT:
            out[k], p = struct.unpack_from("<i", b, p)[0], p + 4
        else:
            out[k], p = struct.unpack_from("<d", b, p)[0], p + 8


class PsrPack:
    def __init__(self, path):
        self._z, lib = None, _load()
        info, err = (ctypes.c_uint64 * 8)(), ctypes.create_string_buffer(400)
        self._z = lib.psrpack_open(os.fsencode(path), info, err, len(err))
        if not self._z:
            raise OSError("{}: {}".format(path, err.value.decode()))
        self.nsamp, self.ncol, self.block = int(info[0]), int(info[1]), int(info[2])
        self.nchans, self.npol, self.nbits = int(info[4]), int(info[5]), int(info[6])
        self.kind = ("sigproc", "psrfits")[int(info[7])]
        raw = ctypes.create_string_buffer(int(info[3]))
        lib.psrpack_header(self._z, raw)
        self.raw_header = raw.raw[:int(info[3])]
        self.header = (_header if self.kind == "sigproc" else _cards)(self.raw_header)
        self.shape = (self.nsamp, self.ncol)

    @property
    def freqs(self):
        if self.kind != "sigproc":
            raise ValueError("a PSRFITS file has them in SUBINT's DAT_FREQ column")
        return self.header["fch1"] + self.header["foff"] * np.arange(self.nchans)

    def read(self, start=0, n=None, col=0, ncol=None):
        """[N samples from START, NCOL columns from COL], uint8."""
        if not self._z:
            raise ValueError("the file is closed")
        n = self.nsamp - start if n is None else n
        ncol = self.ncol - col if ncol is None else ncol
        if min(start, n, col, ncol) < 0 or start + n > self.nsamp or col + ncol > self.ncol:
            raise IndexError("outside the file's {} samples of {} columns".format(*self.shape))
        out, err = np.empty((n, ncol), np.uint8), ctypes.create_string_buffer(400)
        if out.size and _load().psrpack_read(self._z, start, n, col, ncol, out.ctypes.data, err, len(err)):
            raise OSError(err.value.decode())
        return out

    def __getitem__(self, key):
        key = key if isinstance(key, tuple) else (key,)
        if len(key) > 2:
            raise IndexError("two axes: samples and columns")
        want, then = [], []
        for k, size in zip(key + (slice(None),) * (2 - len(key)), self.shape):
            if isinstance(k, slice):
                r = range(size)[k]
                a, z = (min(r[0], r[-1]), max(r[0], r[-1]) + 1) if len(r) else (0, 0)
                want.append((a, z - a))
                then.append(slice(None, None, k.step or 1))          # the step, from whichever end
            else:
                i = range(size)[int(k)]
                want.append((i, 1))
                then.append(0)
        return self.read(want[0][0], want[0][1], want[1][0], want[1][1])[tuple(then)]

    def __len__(self):
        return self.nsamp

    def close(self):
        if self._z:
            _load().psrpack_close(self._z)
            self._z = None

    __del__ = close

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()
