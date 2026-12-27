# Benchmarks in full

Made by `bench/bench.py --slow` with 16 threads on a Xeon Gold 6138 (2 GHz), working in memory. Methods marked * were given the first 64 MB of the
samples, the others up to 512 MB, so compare each with the psrpack row that is marked alike; "by channel" is after putting the samples in channel order, whose time is included: for bitshuffle that
is done by one thread, and is most of its packing time. psrpack's packing
time includes unpacking everything again to compare. The files are credited in the [README](../README.md#data).

**cut_lots_zerodm.fil** (SIGPROC, 4096 channels, 1 pol, 8 bits; 2147 MB)

Whole file with psrpack: 2147484045 to 760689957 bytes, **64.6% saved** (627 MB/s with 16 threads). Entropy of a byte: 5.73 bits with one table for all, 2.82 with one a channel (64.7% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 43.3% | 175 | 817 | 16 |
| gzip -9, by channel * | 56.9% | 51 | 616 | 16 |
| bzip2 -9 * | 55.3% | 178 | 294 | 16 |
| bzip2 -9, by channel * | 58.3% | 167 | 389 | 16 |
| xz -6 * | 53.4% | 40 | 571 | 16 |
| xz -6, by channel * | 62.1% | 51 | 586 | 16 |
| zstd -1 | 36.6% | 1250 | 9053 | 16 |
| zstd -1, by channel | 62.4% | 736 | 12244 | 16 |
| zstd -3 | 42.4% | 837 | 7076 | 16 |
| zstd -3, by channel | 59.0% | 607 | 8469 | 16 |
| zstd -19 * | 48.5% | 48 | 4279 | 16 |
| zstd -19, by channel * | 59.7% | 64 | 5795 | 16 |
| bitshuffle + LZ4 | 42.9% | 1223 | 12273 | 16 |
| bitshuffle + LZ4, by channel | 47.3% | 103 | 11567 | 16 |
| bitshuffle + zstd -5 | 47.9% | 554 | 9725 | 16 |
| bitshuffle + zstd -5, by channel | 52.5% | 102 | 8572 | 16 |
| FLAC (flacarray), by channel * | 58.2% | 50 | 131 | 1 |
| **psrpack** * | 64.2% | not timed | not timed | 16 |
| **psrpack** | 64.6% | 168 | 346 | 1 |
| **psrpack** | 64.6% | 571 | 925 | 16 |

**data_2021-02-09_11-19-11.fil** (SIGPROC, 4096 channels, 1 pol, 8 bits; 8590 MB)

Whole file with psrpack: 8589934848 to 3198033879 bytes, **62.8% saved** (954 MB/s with 16 threads). Entropy of a byte: 6.03 bits with one table for all, 3.07 with one a channel (61.7% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 39.3% | 173 | 817 | 16 |
| gzip -9, by channel * | 54.0% | 62 | 773 | 16 |
| bzip2 -9 * | 52.9% | 172 | 286 | 16 |
| bzip2 -9, by channel * | 55.7% | 168 | 384 | 16 |
| xz -6 * | 50.3% | 41 | 543 | 16 |
| xz -6, by channel * | 59.2% | 55 | 610 | 16 |
| zstd -1 | 32.3% | 931 | 8311 | 16 |
| zstd -1, by channel | 59.7% | 696 | 12252 | 16 |
| zstd -3 | 38.1% | 744 | 7759 | 16 |
| zstd -3, by channel | 56.7% | 591 | 9139 | 16 |
| zstd -19 * | 45.1% | 50 | 3363 | 16 |
| zstd -19, by channel * | 56.6% | 63 | 4164 | 16 |
| bitshuffle + LZ4 | 38.8% | 1207 | 11805 | 16 |
| bitshuffle + LZ4, by channel | 42.5% | 82 | 12916 | 16 |
| bitshuffle + zstd -5 | 43.9% | 538 | 10005 | 16 |
| bitshuffle + zstd -5, by channel | 47.1% | 80 | 8879 | 16 |
| FLAC (flacarray), by channel * | 56.5% | 50 | 127 | 1 |
| **psrpack** * | 61.2% | 447 | 817 | 16 |
| **psrpack** | 61.6% | 172 | 312 | 1 |
| **psrpack** | 61.6% | 538 | 854 | 16 |

**59299_68994_B0531+21_combined.fil** (SIGPROC, 672 channels, 1 pol, 8 bits; 4804 MB)

Whole file with psrpack: 4804122920 to 3264139461 bytes, **32.1% saved** (715 MB/s with 16 threads). Entropy of a byte: 5.49 bits with one table for all, 5.42 with one a channel (32.2% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 28.8% | 217 | 631 | 16 |
| gzip -9, by channel * | 29.5% | 221 | 757 | 16 |
| bzip2 -9 * | 27.6% | 101 | 153 | 16 |
| bzip2 -9, by channel * | 28.1% | 100 | 162 | 16 |
| xz -6 * | 30.1% | 23 | 312 | 16 |
| xz -6, by channel * | 31.1% | 23 | 256 | 16 |
| zstd -1 | 30.8% | 1576 | 10130 | 16 |
| zstd -1, by channel | 31.9% | 672 | 10312 | 16 |
| zstd -3 | 30.8% | 1072 | 9006 | 16 |
| zstd -3, by channel | 31.8% | 655 | 10007 | 16 |
| zstd -19 * | 30.7% | 34 | 4605 | 16 |
| zstd -19, by channel * | 31.2% | 35 | 3747 | 16 |
| bitshuffle + LZ4 | 2.3% | 1080 | 13470 | 16 |
| bitshuffle + LZ4, by channel | 4.0% | 103 | 12986 | 16 |
| bitshuffle + zstd -5 | 5.3% | 875 | 13270 | 16 |
| bitshuffle + zstd -5, by channel | 6.0% | 125 | 10791 | 16 |
| FLAC (flacarray), by channel * | 28.6% | 53 | 118 | 1 |
| **psrpack** * | 32.1% | not timed | not timed | 16 |
| **psrpack** | 32.1% | 127 | 315 | 1 |
| **psrpack** | 32.1% | 685 | 1501 | 16 |

**58461_70220_B0611+22_combined.fil** (SIGPROC, 672 channels, 1 pol, 8 bits; 4887 MB)

Whole file with psrpack: 4887279560 to 3924294688 bytes, **19.7% saved** (647 MB/s with 16 threads). Entropy of a byte: 6.60 bits with one table for all, 6.47 with one a channel (19.1% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 16.9% | 200 | 597 | 16 |
| gzip -9, by channel * | 18.9% | 160 | 625 | 16 |
| bzip2 -9 * | 14.3% | 97 | 143 | 16 |
| bzip2 -9, by channel * | 15.6% | 99 | 139 | 16 |
| xz -6 * | 17.3% | 30 | 311 | 16 |
| xz -6, by channel * | 19.4% | 30 | 249 | 16 |
| zstd -1 | 17.1% | 1573 | 7203 | 16 |
| zstd -1, by channel | 19.3% | 664 | 7222 | 16 |
| zstd -3 | 17.1% | 1268 | 6763 | 16 |
| zstd -3, by channel | 19.8% | 658 | 7215 | 16 |
| zstd -19 * | 17.1% | 52 | 3982 | 16 |
| zstd -19, by channel * | 18.8% | 51 | 4200 | 16 |
| bitshuffle + LZ4 | 0.0% | 1055 | 13502 | 16 |
| bitshuffle + LZ4, by channel | 1.9% | 100 | 12226 | 16 |
| bitshuffle + zstd -5 | 0.0% | 987 | 13149 | 16 |
| bitshuffle + zstd -5, by channel | 2.7% | 98 | 11276 | 16 |
| FLAC (flacarray), by channel * | 16.8% | 52 | 120 | 1 |
| **psrpack** * | 19.0% | not timed | not timed | 16 |
| **psrpack** | 19.4% | 113 | 328 | 1 |
| **psrpack** | 19.4% | 633 | 1485 | 16 |

**58455_01327_B0919+06_combined.fil** (SIGPROC, 672 channels, 1 pol, 8 bits; 4740 MB)

Whole file with psrpack: 4740408584 to 3606564933 bytes, **23.9% saved** (653 MB/s with 16 threads). Entropy of a byte: 6.53 bits with one table for all, 6.45 with one a channel (19.4% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 17.7% | 219 | 730 | 16 |
| gzip -9, by channel * | 19.5% | 131 | 768 | 16 |
| bzip2 -9 * | 14.7% | 96 | 145 | 16 |
| bzip2 -9, by channel * | 16.4% | 100 | 143 | 16 |
| xz -6 * | 17.9% | 31 | 320 | 16 |
| xz -6, by channel * | 20.3% | 27 | 250 | 16 |
| zstd -1 | 17.6% | 1619 | 7263 | 16 |
| zstd -1, by channel | 19.4% | 655 | 7039 | 16 |
| zstd -3 | 17.6% | 1393 | 7074 | 16 |
| zstd -3, by channel | 19.5% | 669 | 7125 | 16 |
| zstd -19 * | 17.8% | 51 | 3682 | 16 |
| zstd -19, by channel * | 19.6% | 51 | 3849 | 16 |
| bitshuffle + LZ4 | -0.0% | 1557 | 21938 | 16 |
| bitshuffle + LZ4, by channel | 1.6% | 105 | 12292 | 16 |
| bitshuffle + zstd -5 | -0.0% | 1576 | 20642 | 16 |
| bitshuffle + zstd -5, by channel | 2.5% | 120 | 10851 | 16 |
| FLAC (flacarray), by channel * | 17.6% | 52 | 120 | 1 |
| **psrpack** * | 19.8% | not timed | not timed | 16 |
| **psrpack** | 19.6% | 114 | 317 | 1 |
| **psrpack** | 19.6% | 626 | 1487 | 16 |

**57959_05145_J1819-1458_combined.fil** (SIGPROC, 672 channels, 1 pol, 8 bits; 4651 MB)

Whole file with psrpack: 4651402826 to 3751062075 bytes, **19.4% saved** (589 MB/s with 16 threads). Entropy of a byte: 6.50 bits with one table for all, 6.44 with one a channel (19.4% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 17.9% | 198 | 673 | 16 |
| gzip -9, by channel * | 19.0% | 143 | 792 | 16 |
| bzip2 -9 * | 14.6% | 98 | 142 | 16 |
| bzip2 -9, by channel * | 15.6% | 96 | 141 | 16 |
| xz -6 * | 17.6% | 32 | 269 | 16 |
| xz -6, by channel * | 18.8% | 31 | 260 | 16 |
| zstd -1 | 18.0% | 1634 | 7173 | 16 |
| zstd -1, by channel | 19.2% | 687 | 7118 | 16 |
| zstd -3 | 18.0% | 1229 | 6845 | 16 |
| zstd -3, by channel | 19.3% | 697 | 7076 | 16 |
| zstd -19 * | 18.0% | 52 | 3750 | 16 |
| zstd -19, by channel * | 19.1% | 51 | 3313 | 16 |
| bitshuffle + LZ4 | -0.0% | 1673 | 22796 | 16 |
| bitshuffle + LZ4, by channel | 0.9% | 101 | 11984 | 16 |
| bitshuffle + zstd -5 | -0.0% | 1532 | 19574 | 16 |
| bitshuffle + zstd -5, by channel | 1.2% | 102 | 12905 | 16 |
| FLAC (flacarray), by channel * | 16.1% | 52 | 119 | 1 |
| **psrpack** * | 19.5% | not timed | not timed | 16 |
| **psrpack** | 19.4% | 113 | 330 | 1 |
| **psrpack** | 19.4% | 628 | 1460 | 16 |

**FAST_FRB20201124_0001.fits** (PSRFITS, 4096 channels, 1 pol, 8 bits; 511 MB)

Whole file with psrpack: 511205760 to 188273437 bytes, **63.2% saved** (296 MB/s with 16 threads). Entropy of a byte: 3.68 bits with one table for all, 2.98 with one a channel (62.7% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 52.0% | 86 | 858 | 16 |
| gzip -9, by channel * | 55.6% | 53 | 1028 | 16 |
| bzip2 -9 * | 56.2% | 156 | 297 | 16 |
| bzip2 -9, by channel * | 56.8% | 130 | 326 | 16 |
| xz -6 * | 56.1% | 36 | 757 | 16 |
| xz -6, by channel * | 59.5% | 38 | 574 | 16 |
| zstd -1 | 54.8% | 1140 | 9590 | 16 |
| zstd -1, by channel | 60.5% | 331 | 9750 | 16 |
| zstd -3 | 51.2% | 604 | 6159 | 16 |
| zstd -3, by channel | 55.1% | 316 | 6885 | 16 |
| zstd -19 * | 53.9% | 35 | 4569 | 16 |
| zstd -19, by channel * | 58.3% | 40 | 4550 | 16 |
| bitshuffle + LZ4 | 49.8% | 1363 | 12969 | 16 |
| bitshuffle + LZ4, by channel | 51.4% | 97 | 12722 | 16 |
| bitshuffle + zstd -5 | 52.1% | 665 | 10277 | 16 |
| bitshuffle + zstd -5, by channel | 53.6% | 103 | 9092 | 16 |
| FLAC (flacarray), by channel * | 56.1% | 48 | 117 | 1 |
| **psrpack** * | 62.2% | not timed | not timed | 16 |
| **psrpack** | 62.6% | 163 | 283 | 1 |
| **psrpack** | 62.6% | 529 | 832 | 16 |

**FAST_FRB20180301_0001.fits** (PSRFITS, 4096 channels, 1 pol, 8 bits; 511 MB)

Whole file with psrpack: 511205760 to 244794832 bytes, **52.1% saved** (273 MB/s with 16 threads). Entropy of a byte: 4.74 bits with one table for all, 3.88 with one a channel (51.5% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 38.5% | 198 | 875 | 16 |
| gzip -9, by channel * | 44.1% | 99 | 1069 | 16 |
| bzip2 -9 * | 44.2% | 160 | 266 | 16 |
| bzip2 -9, by channel * | 45.2% | 128 | 296 | 16 |
| xz -6 * | 43.8% | 42 | 654 | 16 |
| xz -6, by channel * | 49.8% | 45 | 510 | 16 |
| zstd -1 | 41.3% | 1457 | 8937 | 16 |
| zstd -1, by channel | 50.3% | 340 | 12790 | 16 |
| zstd -3 | 40.3% | 626 | 7428 | 16 |
| zstd -3, by channel | 46.9% | 318 | 8525 | 16 |
| zstd -19 * | 41.3% | 45 | 4794 | 16 |
| zstd -19, by channel * | 47.6% | 51 | 5608 | 16 |
| bitshuffle + LZ4 | 37.2% | 1228 | 12032 | 16 |
| bitshuffle + LZ4, by channel | 39.8% | 73 | 12890 | 16 |
| bitshuffle + zstd -5 | 40.5% | 626 | 11348 | 16 |
| bitshuffle + zstd -5, by channel | 42.9% | 87 | 11024 | 16 |
| FLAC (flacarray), by channel * | 46.7% | 47 | 117 | 1 |
| **psrpack** * | 51.3% | not timed | not timed | 16 |
| **psrpack** | 51.4% | 153 | 282 | 1 |
| **psrpack** | 51.4% | 485 | 780 | 16 |

**FAST_FRB20121102_0001.fits** (PSRFITS, 4096 channels, 1 pol, 8 bits; 256 MB)

Whole file with psrpack: 255611520 to 144187857 bytes, **43.6% saved** (155 MB/s with 16 threads). Entropy of a byte: 5.53 bits with one table for all, 4.56 with one a channel (43.0% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 29.2% | 228 | 780 | 16 |
| gzip -9, by channel * | 36.1% | 148 | 884 | 16 |
| bzip2 -9 * | 35.8% | 146 | 230 | 16 |
| bzip2 -9, by channel * | 36.7% | 120 | 271 | 16 |
| xz -6 * | 37.8% | 44 | 437 | 16 |
| xz -6, by channel * | 41.3% | 47 | 420 | 16 |
| zstd -1 | 30.6% | 598 | 6979 | 16 |
| zstd -1, by channel | 40.9% | 363 | 9215 | 16 |
| zstd -3 | 31.4% | 635 | 8951 | 16 |
| zstd -3, by channel | 40.9% | 361 | 8646 | 16 |
| zstd -19 * | 30.6% | 56 | 4866 | 16 |
| zstd -19, by channel * | 37.6% | 59 | 4547 | 16 |
| bitshuffle + LZ4 | 24.8% | 1188 | 10499 | 16 |
| bitshuffle + LZ4, by channel | 26.8% | 85 | 10220 | 16 |
| bitshuffle + zstd -5 | 27.6% | 652 | 8332 | 16 |
| bitshuffle + zstd -5, by channel | 30.3% | 84 | 9386 | 16 |
| FLAC (flacarray), by channel * | 38.4% | 47 | 115 | 1 |
| **psrpack** * | 42.4% | not timed | not timed | 16 |
| **psrpack** | 42.7% | 136 | 275 | 1 |
| **psrpack** | 42.7% | 455 | 754 | 16 |

**s110408_165459.sf** (PSRFITS, 512 channels, 4 pol, 8 bits; 252 MB)

Whole file with psrpack: 252308160 to 167596448 bytes, **33.6% saved** (237 MB/s with 16 threads). Entropy of a byte: 5.37 bits with one table for all, 5.31 with one a channel (33.6% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 29.9% | 274 | 883 | 16 |
| gzip -9, by channel * | 30.3% | 297 | 998 | 16 |
| bzip2 -9 * | 28.8% | 151 | 229 | 16 |
| bzip2 -9, by channel * | 28.9% | 144 | 232 | 16 |
| xz -6 * | 31.2% | 48 | 470 | 16 |
| xz -6, by channel * | 32.0% | 48 | 477 | 16 |
| zstd -1 | 32.5% | 2009 | 13812 | 16 |
| zstd -1, by channel | 33.0% | 930 | 11144 | 16 |
| zstd -3 | 32.5% | 2511 | 13542 | 16 |
| zstd -3, by channel | 33.0% | 890 | 13336 | 16 |
| zstd -19 * | 32.3% | 65 | 10212 | 16 |
| zstd -19, by channel * | 32.7% | 71 | 14035 | 16 |
| bitshuffle + LZ4 | 24.0% | 1224 | 10598 | 16 |
| bitshuffle + LZ4, by channel | 24.2% | 88 | 11688 | 16 |
| bitshuffle + zstd -5 | 24.7% | 1067 | 10299 | 16 |
| bitshuffle + zstd -5, by channel | 24.9% | 110 | 11713 | 16 |
| FLAC (flacarray), by channel * | 28.5% | 48 | 115 | 1 |
| **psrpack** * | 33.1% | not timed | not timed | 16 |
| **psrpack** | 33.5% | 122 | 293 | 1 |
| **psrpack** | 33.5% | 459 | 782 | 16 |

**uwl_210104_051145_7.sf** (PSRFITS, 3328 channels, 4 pol, 8 bits; 1757 MB)

Whole file with psrpack: 1756788480 to 1301656960 bytes, **25.9% saved** (415 MB/s with 16 threads). Entropy of a byte: 6.00 bits with one table for all, 5.89 with one a channel (26.4% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 23.5% | 202 | 959 | 16 |
| gzip -9, by channel * | 24.7% | 306 | 1190 | 16 |
| bzip2 -9 * | 21.6% | 153 | 257 | 16 |
| bzip2 -9, by channel * | 22.4% | 159 | 263 | 16 |
| xz -6 * | 25.2% | 52 | 483 | 16 |
| xz -6, by channel * | 26.3% | 58 | 464 | 16 |
| zstd -1 | 24.2% | 1269 | 6992 | 16 |
| zstd -1, by channel | 25.3% | 1008 | 6077 | 16 |
| zstd -3 | 24.4% | 1165 | 5984 | 16 |
| zstd -3, by channel | 25.6% | 969 | 4711 | 16 |
| zstd -19 * | 24.2% | 88 | 6725 | 16 |
| zstd -19, by channel * | 25.0% | 87 | 5713 | 16 |
| bitshuffle + LZ4 | 1.4% | 982 | 11270 | 16 |
| bitshuffle + LZ4, by channel | 3.1% | 112 | 11100 | 16 |
| bitshuffle + zstd -5 | 7.1% | 632 | 11478 | 16 |
| bitshuffle + zstd -5, by channel | 5.3% | 111 | 9645 | 16 |
| FLAC (flacarray), by channel * | 22.1% | 41 | 110 | 1 |
| **psrpack** * | 23.2% | 365 | 670 | 16 |
| **psrpack** | 25.7% | 104 | 273 | 1 |
| **psrpack** | 25.7% | 421 | 763 | 16 |

**t160425_011009.sf** (PSRFITS, 512 channels, 1 pol, 2 bits; 1224 MB)

Whole file with psrpack: 1223792640 to 1110673333 bytes, **9.2% saved** (343 MB/s with 16 threads). Entropy of a byte: 7.56 bits with one table for all, 7.39 with one a channel (7.6% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 4.6% | 53 | 252 | 16 |
| gzip -9, by channel * | 6.9% | 22 | 268 | 16 |
| bzip2 -9 * | 1.3% | 21 | 31 | 16 |
| bzip2 -9, by channel * | 3.4% | 18 | 32 | 16 |
| xz -6 * | 4.3% | 7 | 67 | 16 |
| xz -6, by channel * | 6.9% | 6 | 68 | 16 |
| zstd -1 | 5.0% | 841 | 1818 | 16 |
| zstd -1, by channel | 7.2% | 142 | 1815 | 16 |
| zstd -3 | 4.8% | 567 | 1668 | 16 |
| zstd -3, by channel | 7.1% | 137 | 1650 | 16 |
| zstd -19 * | 5.0% | 12 | 1202 | 16 |
| zstd -19, by channel * | 7.4% | 11 | 1225 | 16 |
| bitshuffle + LZ4 | -0.0% | 1531 | 19673 | 16 |
| bitshuffle + LZ4, by channel | 1.5% | 79 | 12811 | 16 |
| bitshuffle + zstd -5 | -0.0% | 1471 | 20593 | 16 |
| bitshuffle + zstd -5, by channel | 2.0% | 97 | 10833 | 16 |
| FLAC (flacarray), by channel * | -3.4% | 52 | 115 | 1 |
| **psrpack** * | 7.6% | 408 | 885 | 16 |
| **psrpack** | 7.6% | 141 | 433 | 1 |
| **psrpack** | 7.6% | 566 | 1279 | 16 |

**askap_frb170416.fil** (SIGPROC, 336 channels, 1 pol, 8 bits; 6 MB)

Whole file with psrpack: 5505428 to 4350072 bytes, **21.0% saved** (48 MB/s with 16 threads). Entropy of a byte: 6.23 bits with one table for all, 6.22 with one a channel (22.2% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 20.9% | 98 | 314 | 16 |
| gzip -9, by channel * | 20.9% | 98 | 394 | 16 |
| bzip2 -9 * | 18.2% | 48 | 72 | 16 |
| bzip2 -9, by channel * | 18.1% | 49 | 75 | 16 |
| xz -6 * | 20.6% | 19 | 144 | 16 |
| xz -6, by channel * | 20.6% | 19 | 142 | 16 |
| zstd -1 | 21.3% | 472 | 1298 | 16 |
| zstd -1, by channel | 21.3% | 582 | 1695 | 16 |
| zstd -3 | 21.3% | 433 | 1309 | 16 |
| zstd -3, by channel | 21.3% | 500 | 1308 | 16 |
| zstd -19 * | 21.2% | 37 | 2526 | 16 |
| zstd -19, by channel * | 21.2% | 36 | 1432 | 16 |
| bitshuffle + LZ4 | -0.0% | 982 | 1871 | 16 |
| bitshuffle + LZ4, by channel | -0.0% | 375 | 6903 | 16 |
| bitshuffle + zstd -5 | -0.0% | 984 | 8667 | 16 |
| bitshuffle + zstd -5, by channel | -0.0% | 423 | 7630 | 16 |
| FLAC (flacarray), by channel * | 17.6% | 46 | 115 | 1 |
| **psrpack** * | 21.0% | 206 | 470 | 16 |
| **psrpack** | 21.0% | 81 | 240 | 1 |
| **psrpack** | 21.0% | 218 | 452 | 16 |

**bpsr_htru_beam01.sf** (PSRFITS, 896 channels, 1 pol, 2 bits; 946 MB)

Whole file with psrpack: 945964800 to 829415428 bytes, **12.3% saved** (389 MB/s with 16 threads). Entropy of a byte: 7.56 bits with one table for all, 7.29 with one a channel (8.9% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 5.6% | 73 | 392 | 16 |
| gzip -9, by channel * | 7.4% | 62 | 466 | 16 |
| bzip2 -9 * | 2.9% | 30 | 46 | 16 |
| bzip2 -9, by channel * | 3.8% | 28 | 46 | 16 |
| xz -6 * | 5.8% | 9 | 99 | 16 |
| xz -6, by channel * | 6.9% | 8 | 102 | 16 |
| zstd -1 | 6.5% | 706 | 2643 | 16 |
| zstd -1, by channel | 8.7% | 216 | 2706 | 16 |
| zstd -3 | 6.3% | 296 | 2528 | 16 |
| zstd -3, by channel | 8.5% | 186 | 2615 | 16 |
| zstd -19 * | 6.7% | 13 | 1942 | 16 |
| zstd -19, by channel * | 7.7% | 13 | 1330 | 16 |
| bitshuffle + LZ4 | -0.0% | 1722 | 20630 | 16 |
| bitshuffle + LZ4, by channel | 3.3% | 106 | 12335 | 16 |
| bitshuffle + zstd -5 | -0.0% | 1521 | 24552 | 16 |
| bitshuffle + zstd -5, by channel | 4.0% | 112 | 10685 | 16 |
| FLAC (flacarray), by channel * | -1.7% | 53 | 119 | 1 |
| **psrpack** * | 8.0% | not timed | not timed | 16 |
| **psrpack** | 9.0% | 131 | 414 | 1 |
| **psrpack** | 9.0% | 617 | 1749 | 16 |

**pks_multibeam_1bit.sf** (PSRFITS, 96 channels, 1 pol, 1 bits; 210 MB)

Whole file with psrpack: 209931840 to 197500087 bytes, **5.9% saved** (268 MB/s with 16 threads). Entropy of a byte: 7.87 bits with one table for all, 7.84 with one a channel (2.1% to save).

| Method | Saved | In, MB/s | Out, MB/s | Threads |
|---|---|---|---|---|
| gzip -9 * | 1.0% | 31 | 189 | 16 |
| gzip -9, by channel * | 1.4% | 28 | 185 | 16 |
| bzip2 -9 * | -0.3% | 10 | 16 | 16 |
| bzip2 -9, by channel * | -0.1% | 10 | 16 | 16 |
| xz -6 * | 0.3% | 3 | 34 | 16 |
| xz -6, by channel * | 0.9% | 3 | 58 | 16 |
| zstd -1 | 0.1% | 525 | 2589 | 16 |
| zstd -1, by channel | 1.2% | 280 | 2002 | 16 |
| zstd -3 | 0.0% | 329 | 2746 | 16 |
| zstd -3, by channel | 1.1% | 200 | 1880 | 16 |
| zstd -19 * | 1.2% | 7 | 868 | 16 |
| zstd -19, by channel * | 1.7% | 6 | 904 | 16 |
| bitshuffle + LZ4 | -0.0% | 1586 | 17843 | 16 |
| bitshuffle + LZ4, by channel | 0.1% | 450 | 11927 | 16 |
| bitshuffle + zstd -5 | -0.0% | 1524 | 18698 | 16 |
| bitshuffle + zstd -5, by channel | 0.4% | 421 | 8677 | 16 |
| FLAC (flacarray), by channel * | -9.3% | 52 | 118 | 1 |
| **psrpack** * | 1.9% | not timed | not timed | 16 |
| **psrpack** | 2.1% | 122 | 387 | 1 |
| **psrpack** | 2.1% | 459 | 1066 | 16 |
