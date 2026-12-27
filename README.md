# psrpack

Lossless compression of pulsar and fast-transient search data: SIGPROC filterbanks (`.fil`) and search-mode PSRFITS
(`.sf`, `.fits`), of any number of bits.

An 8-bit filterbank typically packs to about a third of its size, at hundreds of MB/s, and comes back byte for byte.
Single channels, or stretches of time, can be read without unpacking the rest.

```
psrpack pack   obs.fil obs.psrz           # nothing is written that has not been unpacked again and compared
psrpack unpack obs.psrz obs.fil
psrpack check  obs.psrz [obs.fil]         # its checksums; with the original, every byte
psrpack get    obs.psrz part.fil -s 100000:200000 -c 512:1024      # a part, as a filterbank of its own
psrpack info   obs.psrz
```

```python
from psrpack import PsrPack
z = PsrPack("obs.psrz")
z.header, z.shape           # tsamp, fch1, ...; (samples, channels)
z[:, 512]                   # one channel of the whole file, as a numpy array
z[1_000_000:1_010_000]      # ten thousand samples of every channel
```

## Install

```
cargo install --path .                    # the command
cargo build --release                     # the library python/psrpack.py loads (numpy is all else it needs)
```

Rust 1.89 or later. Runs on x86-64, with AVX-512 or AVX2 where the processor has them, and on others. The packed file is
the same whichever is used.

## Why it works

Search data are nearly all noise. Each sample is close to independent of the one before and of its neighbours, so there is
no pattern for a general compressor to find. What there is to save is in the values' probabilities. A channel's samples stay
within a few counts of its level, and that level, the bandpass, differs between channels but hardly changes with time. So
psrpack gives each channel its own table of probabilities, renewed every 131,072 samples, and codes its samples with it by
asymmetric numeral systems (rANS), which spends a fraction of a bit where a fraction is due.

A file's other parts (headers, frequencies, scales, weights) are deflated.

### What else could be coded

Bits a sample that an ideal coder would need, for 131,072 samples of the 4096 channels of `cut_lots_zerodm.fil` (8 bits):

| | Bits | Saved |
|---|---|---|
| The samples, one table for all channels | 5.73 | 28% |
| The channel's level taken off, one table | 3.35 | 58% |
| Differences from the sample before, a table a channel | 3.28 | 59% |
| Differences from the neighbouring channel, a table a channel | 3.27 | 59% |
| **The samples, a table a channel (psrpack)** | **2.82** | **65%** |

Differences make matters worse: the difference of two independent samples is noisier than either. Even a perfect model of
each sample given the one before it, or given its neighbour, would save only about 0.02 bits more. So for noise like this the entropy of the
single channels is close to a floor for lossless compression, and psrpack is within 0.3% of the file's size of it. To go
lower, bits have to be thrown away: each halving of the noise, in counts, saves one more bit a sample.

It is not a floor where interference or the gain changes a channel within a block. In the four Lovell files below, knowing the
sample before would save 0.05 to 0.17 bits, and tables renewed 16 times as often 0.03 to 0.15 (less what they take up). psrpack does not use that yet; on two of
those files another compressor finds some of it and does slightly better.

## Measured

Space saved on public files, samples only. The entropy is the mean over the channels, one table each for the whole stretch
tested; a method that follows changes in time can pass it. The last column is the method that comes closest to psrpack on the same samples, or beats it (+), in points. "By channel": the samples put in channel order first, which helps
any compressor.

<!-- results -->
| File | Channels, bits | Entropy | **psrpack** | zstd -1, by channel | gzip -9 | Closest or better, against psrpack |
|---|---|---|---|---|---|---|
| Green Bank: interference, zero-DM filtered | 4096, 8 | 64.7% | **64.6%** | 62.4% | 43.3% | xz -6, by channel: -2.1 |
| Green Bank: PSR J1935+1616 | 4096, 8 | 61.7% | **61.6%** | 59.7% | 39.3% | zstd -1, by channel: -1.9 |
| Lovell: the Crab pulsar | 672, 8 | 32.2% | **32.1%** | 31.9% | 28.8% | zstd -1, by channel: -0.2 |
| Lovell: PSR B0611+22 | 672, 8 | 19.1% | **19.4%** | 19.3% | 16.9% | zstd -3, by channel: +0.4 |
| Lovell: PSR B0919+06 | 672, 8 | 19.4% | **19.6%** | 19.4% | 17.7% | xz -6, by channel: +0.5 |
| Lovell: RRAT J1819-1458 | 672, 8 | 19.4% | **19.4%** | 19.2% | 17.9% | zstd -3, by channel: -0.1 |
| FAST: FRB 20201124A | 4096, 8 | 62.7% | **62.6%** | 60.5% | 52.0% | zstd -1, by channel: -2.1 |
| FAST: FRB 20180301A | 4096, 8 | 51.5% | **51.4%** | 50.3% | 38.5% | zstd -1, by channel: -1.1 |
| FAST: FRB 20121102A | 4096, 8 | 43.0% | **42.7%** | 40.9% | 29.2% | xz -6, by channel: -1.1 |
| Parkes: 4 polarisations | 512 x 4 pol, 8 | 33.6% | **33.5%** | 33.0% | 29.9% | zstd -19, by channel: -0.4 |
| Parkes: ultra-wideband receiver | 3328 x 4 pol, 8 | 26.4% | **25.7%** | 25.3% | 23.5% | xz -6, by channel: +3.1 |
| Parkes: project P928 | 512, 2 | 7.6% | **7.6%** | 7.2% | 4.6% | zstd -19, by channel: -0.2 |
| ASKAP: FRB 170416 | 336, 8 | 22.2% | **21.0%** | 21.3% | 20.9% | zstd -1: +0.3 |
| Parkes: HTRU survey | 896, 2 | 8.9% | **9.0%** | 8.7% | 5.6% | zstd -19, by channel: -0.3 |
| Parkes: multibeam survey | 96, 1 | 2.1% | **2.1%** | 1.2% | 1.0% | zstd -19, by channel: -0.2 |
<!-- end of results -->

Every method, with speeds, is in [docs/benchmarks.md](docs/benchmarks.md); `bench/bench.py` makes the tables.

psrpack saves most on 11 of the 15, by 0.1 to 2.1 points. It loses:

- on two Lovell files, by 0.4 and 0.5 points, to compressors that follow changes in time (above);
- on the ultra-wideband file, by 3.1 points, to `xz`: there each of 13,312 columns (channels times polarisations) needs a table for only 5,000 samples in the
  part compared, and the tables take 3.6 points;
- on the ASKAP file, by 0.3 points: at 6 MB it is small, and the tables take 1.3.

**`zstd -1` in channel order comes close to psrpack** nearly everywhere, and it unpacks 8-bit data several times faster (without putting the
samples back in time order, or writing a file, which psrpack's times include). If that matters more to you than the last point or two, or you want a format that every
system can read, use it. 1- and 2-bit data are nearly random already, and stay about as they are whatever is done.

**Bitshuffle** needs whole bits that hardly change. With LZ4 it saves 43% of the Green Bank file (psrpack 65%), 25-50% of the FAST files (43-63%), and next to
nothing of most Lovell files (19%), whose noise fills nearly all eight bits. With zstd, and in channel order, it gains up to 10 points and stays behind. It unpacks at 10 GB/s and more.

**Times** cost nothing. A filterbank has only its start and the sampling time; the times in PSRFITS rows are packed with everything else that is not samples, which
shrinks from 0.2-4% of these files to under 0.1%.

### Speed

The whole program, on `cut_lots_zerodm.fil` (2.1 GB) in memory, on a node with two 20-core Xeon Gold 6138 (2 GHz), in MB/s of unpacked data:

| Threads | Pack | Unpack | Check |
|---|---|---|---|
| 1 | 186 | 388 | 435 |
| 2 | 339 | 692 | 792 |
| 4 | 547 | 1125 | 1407 |
| 8 | 771 | 1453 | 2218 |
| 16 | 1004 | 1668 | 3048 |
| 40 | 1131 | 1697 | 3757 |

Packing includes unpacking every block again to compare it: on one thread, a little under half of the time. Of the rest most is coding and
channel order; the checksums take 3%. From about 16 threads on, reading and writing the file set the pace. Disks are usually slower still.

The coder by itself, one block at a time in memory, against what the processor can do (`examples/speed.rs`):

![Roofline of the coder on one core and on 40](docs/roofline.png)

Labels are speeds in unpacked data. The ceilings are measured (32-bit integer additions; reads from each cache and from memory);
operations a sample are counted from the AVX-512 loops, by hand, and the same count is used for all three versions, so heights are approximate.
Coding and decoding lie to the right of the memory's slope: they are limited by computation. They stay under the ceiling
because each step of a stream needs the one before, and the decoder looks its table up in memory. The AVX-512 encoder holds tables of up to 64
values in registers, which makes it twice as fast as the AVX2 one. All versions write the same bytes.

## Is it safe?

- Packing unpacks every block again and compares it before writing it.
- Every block, and everything else, has a CRC-32. Reading a part checks the end state of each channel's coder, which damage
  changes. The tests flip bits and cut files short; none goes unnoticed.
- An output file gets its name only when it is complete and on the disk, and nothing is ever overwritten. psrpack never
  deletes the original.
- The format is described at the top of `src/lib.rs`, in enough detail to write another reader. Keep the source with
  archived data, as with any format of its own.

## Limits

- Reading a few samples costs a block (131,072 samples) of the channels asked for.
- Every channel's table costs some tens of bytes a block, so files of few samples a channel gain less.
- 16-bit data are packed a byte at a time: without loss, but not as well as they could be.
- PSRFITS samples are read as they are stored, before `DAT_SCL` and `DAT_OFFS`. Fold-mode files are refused.

## Compared with others

| | Lossless | Made for | Compression, against psrpack | Reads a part | Code |
|---|---|---|---|---|---|
| **psrpack** | yes | SIGPROC, PSRFITS | | channels and times | here |
| [hrzip](https://msstconference.org/2026/papers/MSST26_paper_29.pdf) | yes | PSRFITS from FAST | probably less (below) | | none found |
| [CHAMPSS](https://arxiv.org/abs/2504.16293) | **no**: five levels | CHIME's pulsar survey | more, at a cost in signal | | |
| gzip, bzip2, xz | yes | anything | mostly less (xz more on two files); slower to pack | no | everywhere |
| zstd, in channel order | yes | anything | mostly slightly less; unpacks much faster | if you cut it up yourself | everywhere |
| [bitshuffle](https://arxiv.org/abs/1503.00638) + LZ4 | yes | radio data; [blimpy](https://github.com/UCBerkeleySETI/blimpy)'s HDF5 filterbanks | much less; unpacks much faster | through HDF5 | yes |
| [flacarray](https://github.com/hpc4cmb/flacarray) (FLAC) | yes, for integers | arrays that vary smoothly | less | yes | yes |
| [fpack](https://arxiv.org/abs/1112.2671) (Rice) | yes, for integers | FITS images | not measured | by tile | yes |

gzip, bzip2, xz, zstd, bitshuffle and flacarray were run here on the same samples; the rest is from their authors' papers.

**hrzip** is the closest relative: it also codes along each channel without loss, with adaptive Exp-Golomb-type codes in blocks of
64 samples. Its authors give a mean ratio of 1.82 for four sets of 8-bit FAST data, 3% less than LZMA, at 109 MB/s on one thread of a
Xeon Gold 5318Y. We could get neither the program nor those data. On three other FAST files psrpack's ratio is
2.16 (geometric mean, whole files), and on the same samples 8 to 16% more than
that of LZMA (`xz -6`), or 2 to 7% if LZMA is given them in channel order. Those files had been cut and reduced to one polarisation, and
LZMA's settings differ, so this is an indication, not a comparison.

**Rice codes**, which fpack uses, reach 75-90% of the ideal compression of noisy images ([Pence et al. 2009](https://arxiv.org/abs/0903.2140)).

**The coder** follows [Duda's](https://arxiv.org/abs/1311.2540) asymmetric numeral systems as interleaved by
[Giesen](https://arxiv.org/abs/1402.3392) ([ryg_rans](https://github.com/rygorous/ryg_rans)).

## Data

None of these files are part of this repository.

- Green Bank: Kania (2025), [doi:10.5281/zenodo.16737518](https://doi.org/10.5281/zenodo.16737518), CC BY 4.0.
- Lovell: Morello, Rajwade & Stappers (2021), [doi:10.5281/zenodo.5256885](https://doi.org/10.5281/zenodo.5256885), CC BY 4.0; described in "IQRM: real-time adaptive RFI masking for
  radio transient and pulsar searches", MNRAS.
- FAST: the FAST-FREX data set, [doi:10.57760/sciencedb.15070](https://doi.org/10.57760/sciencedb.15070), CC BY-NC-ND 4.0: `FRB20121102_0001`, `FRB20180301_0001`, `FRB20201124_0001`.
- Parkes (Murriyang) and ASKAP: the [CSIRO Data Access Portal](https://data.csiro.au):
  - 4 polarisations: project P793, [doi:10.4225/08/5234C934F0CA3](https://doi.org/10.4225/08/5234C934F0CA3), CC BY 3.0
  - project P928, [doi:10.4225/08/5abe44ff489db](https://doi.org/10.4225/08/5abe44ff489db), CC BY 4.0
  - ultra-wideband receiver: project P1056, [doi:10.25919/fejc-ap72](https://doi.org/10.25919/fejc-ap72), CC BY 4.0
  - multibeam survey: project P477, [doi:10.25919/n304-5n46](https://doi.org/10.25919/n304-5n46), CC BY 4.0
  - HTRU survey: project P630, [doi:10.25919/ykcz-w149](https://doi.org/10.25919/ykcz-w149), CC BY 4.0
  - ASKAP: the latitude-50 FRB sample, [doi:10.25919/5b6ae6b515850](https://doi.org/10.25919/5b6ae6b515850), CC BY-NC-ND 4.0

## Licence

Copyright (C) 2026 Joseph William Kania. GNU General Public License, version 3 or (at your option) any later version: see
[LICENSE](LICENSE). It comes without any warranty.
