# meon-json — Cross-parser comparison

Throughput of [`meon-json`](https://github.com/vgnapuga/meon/blob/main/meon-json/README.md)
(built on the [`meon`](https://github.com/vgnapuga/meon/blob/main/meon/README.md)
engine) next to two validating JSON parsers, on the same corpora as the
intra-engine benches.

> **Four parsers, two different jobs.** `meon-json` is, by design, a
> **structural reader**: it parses JSON into flat span vectors — no validation,
> no number parsing, no string unescaping. `simd-json` and `sonic-rs` are
> validating parsers that materialise a tape / an owned value — they parse
> every number and unescape every string. A throughput gap is the difference
> between those jobs. `Throughput::Bytes` measures how fast the input is
> consumed, since the four produce different things.

* **meon**
  * [***GitHub***](https://github.com/vgnapuga/meon/blob/main/meon/README.md)
  * [***crates.io***](https://crates.io/crates/meon)
* **meon-macros**
  * [***GitHub***](https://github.com/vgnapuga/meon/blob/main/meon-macros/README.md)
  * [***crates.io***](https://crates.io/crates/meon-macros)
* **meon-md**
  * [***GitHub***](https://github.com/vgnapuga/meon/blob/main/meon-md/README.md)
  * [***crates.io***](https://crates.io/crates/meon-md)
* **meon-json**
  * [***GitHub***](https://github.com/vgnapuga/meon/blob/main/meon-json/README.md)
  * [***crates.io***](https://crates.io/crates/meon-json)

* [***FAQ.md***](https://github.com/vgnapuga/meon/blob/main/FAQ.md)
* [***CHANGELOG.md***](https://github.com/vgnapuga/meon/blob/main/CHANGELOG.md)
* [***ARCHITECTURE.md***](https://github.com/vgnapuga/meon/blob/main/ARCHITECTURE.md)
* [***BENCHMARKS.md***](https://github.com/vgnapuga/meon/blob/main/benches/README.md)
  * [***MD_COMPARE.md***](https://github.com/vgnapuga/meon/blob/main/benches/MD_COMPARE.md)
  * ***JSON_COMPARE.md***    <--
* [***FUZZING.md***](https://github.com/vgnapuga/meon/blob/main/fuzz/README.md)

---

## What is measured

One binary, `meon-json_compare`. Per corpus (`numbers` / `objects` / `nested`),
four parsers over identical input, each `black_box`-ed:

| Line              | Call                                | What it does                                                                  |
|-------------------|-------------------------------------|-------------------------------------------------------------------------------|
| `meon-structural` | `JsonParser::parse`                 | Flat span table. No validation, no number parsing, no string unescaping.      |
| `meon-typed`      | `parse` + `type_scalars`            | + first-byte scalar classification. Still no number-value parse, no unescape. |
| `simd-json`       | `simd_json::to_tape`                | Stage 1 + Stage 2 in one pass: structural + number parse/validate + unescape. |
| `sonic-rs`        | `sonic_rs::from_slice::<Value>`     | Full parse into an owned `Value` (validates, parses numbers, unescapes).      |

`simd-json` mutates its input buffer in place (string unescaping), so it is
handed a fresh clone per iteration; that clone is `iter_batched` setup and is
**not** timed. The other three read the original immutable bytes.

The same per-corpus composition report (structural + typed counts) as the
intra-engine benches is printed before timing.

### Cold and warmed scenarios

`meon-json_parse` is the **isolated** scenario: only `meon-json` is timed, and
no cross-parser validation gate or other parser's timed benchmark runs before
it. The shared composition report still runs before timing.

`meon-json_compare` is the **warmed** scenario: all four parsers run in the same
process, and a one-time validation gate runs `simd-json` and `sonic-rs` before
timing. The allocator, pages and caches are therefore shared and already warm.
`simd-json` and `sonic-rs` are measured under the same warmed conditions as the
two `meon-json` lines, so the four-way comparison inside `_compare` is
internally consistent.

Absolute numbers from `_parse` and `_compare` answer different questions and are
not interchangeable.

---

## Two different jobs

- **Different outputs.** `meon-structural` emits span vectors and materialises
  nothing. `meon-typed` adds only first-byte classification. `simd-json` and
  `sonic-rs` validate, parse every number to a value, and unescape every string.
  The throughput gap is the cost of that materialisation. A line doing the same
  job would also parse numbers to values and unescape strings — **neither meon
  line does that**, so even `meon-typed` is a different job from a tape or an
  owned value.

- **Reader, not validator — deliberate.** `meon-json` does not reject invalid
  JSON; it reports the structure it saw. `simd-json` and `sonic-rs` validate and
  error on malformed input. The comparison is not like-for-like on guarantees.

- **`meon-typed` is first-byte classification, not number validation.** It
  routes a scalar by its first byte (`1abc` types as a number); it never checks
  the rest of the run, parses a numeric value, or decodes a string.

- **Build-flag / SIMD parity.** meon uses AVX2 only under `--features avx2` +
  `RUSTFLAGS="-C target-cpu=native"`; on stable it runs the scalar SWAR path.
  `simd-json` and `sonic-rs` do their own runtime SIMD detection and use it on
  capable hardware regardless of meon's flag. A scalar-meon row next to the SIMD
  comparators is not a like-for-like SIMD comparison — each results block states
  the meon build it was taken under.

- **Output shapes differ.** SoA spans vs a tape vs an owned `Value`.
  `Throughput::Bytes` normalises by input size — it answers "how fast is the
  input consumed", since the four produce different things.

- **End-to-end cost, and a hidden meon edge.** Timed regions include each
  parser's own allocations (meon's `Vec`s, the simd-json tape, the sonic-rs
  value). The clone `simd-json` needs (to preserve the original, since it
  unescapes in place) is excluded from timing — so meon's zero-copy,
  non-mutating read is not credited here. If your use case must keep the
  original bytes, add that clone to `simd-json`'s cost.

- **Corpus bias.** The corpora are synthetic. The `numbers` corpus maximises the
  gap — meon never parses a number while the validating parsers parse and
  validate every one — so read each corpus on its own terms, not as one headline.

---

## Running

Inside `nix develop`:

```sh
# Stable, meon scalar SWAR path (simd-json / sonic-rs use runtime SIMD):
cargo bench --bench meon-json_compare

# Nightly, meon AVX2 path tuned for the host CPU:
RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-json_compare --features avx2
```

`simd-json` and `sonic-rs` detect and use SIMD at runtime; no Cargo feature is
needed for them. Only meon's AVX2 path is gated behind `--features avx2`.

Hardware and Criterion knobs are shared with the intra-engine benches — see
*Test hardware* in
[***BENCHMARKS.md***](https://github.com/vgnapuga/meon/blob/main/benches/README.md)
and the knobs in `benches/benches/docs_json.rs`.

---

## Corpora

Each corpus is one valid top-level JSON array, scaled by `REPEAT_COUNT`
(`benches/benches/docs_json.rs`). The `small` and `big` runs differ only in
`REPEAT_COUNT`, selected by the `small` / `big` Cargo features of the
`benches` package.

| Corpus    | Shape                                                                                     | Stresses                                                                         |
|-----------|-------------------------------------------------------------------------------------------|----------------------------------------------------------------------------------|
| `numbers` | Flat array of numbers / bools / nulls.                                                    | Scalar scanning. meon emits span vectors; validating parsers parse every number. |
| `objects` | Array of flat objects with mixed-typed fields (`id`/`name`/`active`/...).                 | Members, keys, typed scalars. A typical API payload.                             |
| `nested`  | Array of moderately nested objects (objects-in-objects, small arrays, an escaped string). | The unified nesting stack and the string rule.                                   |

> **Synthetic data notice.** All three corpora are generated programmatically
> with uniform, predictable structure. Real-world JSON typically has less
> regular structure than these — treat the figures as a demonstration of the
> architectural difference, not as expected production throughput.

### Corpus composition

**small (`--features benches/small`):**

```
┌─ corpus: numbers
│  size:            1.90 MiB  (1989441 bytes)
│  structural:         1     (0.0 per KiB)
│
│      objects:         0      arrays:         1     strings:         0
│      members:         0     scalars:         0       loose:         1
│  typed: nums:    150000       trues:     50000      falses:     50000     nulls:     50000
└─
┌─ corpus: objects
│  size:            1.39 MiB  (1456671 bytes)
│  structural:    240001     (168.7 per KiB)
│
│      objects:     20000      arrays:         1     strings:    120000
│      members:    100000     scalars:         0       loose:         1
│  typed: nums:     40000       trues:     10000      falses:     10000     nulls:     20000
└─
┌─ corpus: nested
│  size:            1.13 MiB  (1184451 bytes)
│  structural:    290001     (250.7 per KiB)
│
│      objects:     50000      arrays:     10001     strings:    130000
│      members:    100000     scalars:         0       loose:         1
│  typed: nums:     40000       trues:     10000      falses:         0     nulls:         0
└─
```

**big (`--features benches/big`):**

```
┌─ corpus: numbers
│  size:          218.34 MiB  (228944439 bytes)
│  structural:         1     (0.0 per KiB)
│
│      objects:         0      arrays:         1     strings:         0
│      members:         0     scalars:         0       loose:         1
│  typed: nums:  15000000       trues:   5000000      falses:   5000000     nulls:   5000000
└─
┌─ corpus: objects
│  size:          150.36 MiB  (157666671 bytes)
│  structural:  24000001     (155.9 per KiB)
│
│      objects:   2000000      arrays:         1     strings:  12000000
│      members:  10000000     scalars:         0       loose:         1
│  typed: nums:   4000000       trues:   1000000      falses:   1000000     nulls:   2000000
└─
┌─ corpus: nested
│  size:          122.49 MiB  (128444451 bytes)
│  structural:  29000001     (231.2 per KiB)
│
│      objects:   5000000      arrays:   1000001     strings:  13000000
│      members:  10000000     scalars:         0       loose:         1
│  typed: nums:   4000000       trues:   1000000      falses:         0     nulls:         0
└─
```

---

## Results

> Throughput (`thrpt`) is the headline. Compare a cell only against the same
> corpus in the same build block. Each cell is the Criterion `time` / `thrpt`
> triple (low / median / high).

### stable - `cargo bench --bench meon-json_compare`

**small (`--features benches/small`):**

| Corpus    | `meon-structural`          | `meon-typed`               | `simd-json`                | `sonic-rs`                 |
|-----------|----------------------------|----------------------------|----------------------------|----------------------------|
| `numbers` | [2.2231 ms]=[853.44 MiB/s] | [4.6676 ms]=[406.48 MiB/s] | [3.3384 ms]=[568.32 MiB/s] | [2.5349 ms]=[748.45 MiB/s] |
| `objects` | [3.4952 ms]=[397.45 MiB/s] | [4.7435 ms]=[292.86 MiB/s] | [2.2776 ms]=[609.92 MiB/s] | [1.1716 ms]=[1.1579 GiB/s] |
| `nested`  | [4.3490 ms]=[259.74 MiB/s] | [5.6700 ms]=[199.22 MiB/s] | [2.3959 ms]=[471.46 MiB/s] | [1.4505 ms]=[778.74 MiB/s] |

**big (`--features benches/big`):**

| Corpus    | `meon-structural`          | `meon-typed`               | `simd-json`                | `sonic-rs`                 |
|-----------|----------------------------|----------------------------|----------------------------|----------------------------|
| `numbers` | [241.06 ms]=[905.73 MiB/s] | [612.33 ms]=[356.57 MiB/s] | [917.11 ms]=[238.07 MiB/s] | [862.41 ms]=[253.17 MiB/s] |
| `objects` | [500.93 ms]=[300.17 MiB/s] | [686.90 ms]=[218.90 MiB/s] | [675.94 ms]=[222.45 MiB/s] | [422.73 ms]=[355.69 MiB/s] |
| `nested`  | [603.90 ms]=[202.84 MiB/s] | [765.74 ms]=[159.97 MiB/s] | [697.32 ms]=[175.67 MiB/s] | [472.53 ms]=[259.23 MiB/s] |

### nightly - `RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-json_compare --features meon/avx2`

> meon on AVX2; `simd-json` / `sonic-rs` on their own runtime SIMD.

**small (`--features benches/small`):**

| Corpus    | `meon-structural`          | `meon-typed`               | `simd-json`                | `sonic-rs`                 |
|-----------|----------------------------|----------------------------|----------------------------|----------------------------|
| `numbers` | [2.0810 ms]=[911.71 MiB/s] | [4.5396 ms]=[417.94 MiB/s] | [3.2611 ms]=[581.78 MiB/s] | [2.5418 ms]=[746.43 MiB/s] |
| `objects` | [3.2981 ms]=[421.21 MiB/s] | [4.6101 ms]=[301.34 MiB/s] | [2.2637 ms]=[613.67 MiB/s] | [1.1063 ms]=[1.2263 GiB/s] |
| `nested`  | [4.4051 ms]=[256.43 MiB/s] | [5.6495 ms]=[199.94 MiB/s] | [2.3565 ms]=[479.35 MiB/s] | [1.3628 ms]=[828.87 MiB/s] |

**big (`--features benches/big`):**

| Corpus    | `meon-structural`          | `meon-typed`               | `simd-json`                | `sonic-rs`                 |
|-----------|----------------------------|----------------------------|----------------------------|----------------------------|
| `numbers` | [215.65 ms]=[1012.5 MiB/s] | [585.86 ms]=[372.68 MiB/s] | [918.15 ms]=[237.80 MiB/s] | [829.96 ms]=[263.07 MiB/s] |
| `objects` | [484.95 ms]=[310.06 MiB/s] | [666.93 ms]=[225.46 MiB/s] | [667.39 ms]=[225.30 MiB/s] | [411.29 ms]=[365.59 MiB/s] |
| `nested`  | [594.41 ms]=[206.08 MiB/s] | [755.26 ms]=[162.19 MiB/s] | [700.05 ms]=[174.98 MiB/s] | [455.91 ms]=[268.68 MiB/s] |

---

## Scaling from small to big

How each parser holds up as the input grows past cache (median `thrpt`, MiB/s;
`simd-json` / `sonic-rs` from the stable run):

| Parser                      | `numbers`   | `objects`   | `nested`   |
|-----------------------------|-------------|-------------|------------|
| `meon-structural` - stable  | 853 -> 906  | 397 -> 300  | 260 -> 203 |
| `meon-structural` - nightly | 912 -> 1012 | 421 -> 310  | 256 -> 206 |
| `meon-typed` - stable       | 406 -> 357  | 293 -> 219  | 199 -> 160 |
| `meon-typed` - nightly      | 418 -> 373  | 301 -> 225  | 200 -> 162 |
| `simd-json`                 | 568 -> 238  | 610 -> 222  | 471 -> 176 |
| `sonic-rs`                  | 748 -> 253  | 1186 -> 356 | 779 -> 259 |

- **meon degrades little with scale.** `meon-structural` gains on `numbers`
  (854 -> 904 stable, 962 -> 1068 nightly) and loses about a quarter on
  `objects` / `nested` (-24% / -22% stable, -26% / -25% nightly). `meon-typed`
  loses 15-26%. The flat span table stays largely cache-resident.
- **The validating parsers lose more at big.** `simd-json` loses 62% on
  `objects`, 62% on `nested` and 33% on `numbers`. `sonic-rs` loses 54-66% on
  every corpus, most on `numbers`. Both materialise a tape / an owned `Value`,
  and that working set outgrows cache as the document grows.
- **The gap narrows with scale.** At small, `simd-json` and `sonic-rs` lead
  `meon-structural` on `objects` / `nested` by 1.4-2.0x. At big,
  `meon-structural` overtakes `simd-json` (303 vs 219 on `objects`, 193 vs 170
  on `nested`), while `sonic-rs` keeps a smaller lead (322 vs 303, 228 vs 193).
  On `numbers` meon leads at every scale, from 1.2x over `sonic-rs` at small to
  about 4x at big.
- **AVX2 helps meon-json slightly.** The nightly AVX2 rows follow the same
  scaling shape and are 4-18% faster than the stable SWAR rows; the largest gain
  is on `numbers` (12.6% at small, 18.1% at big).

---

## meon-json standalone extraction (no comparator equivalent)

`find_*` scans the raw source for **one** element kind only — e.g. every string
— with no cross-element context. `simd-json` and `sonic-rs` have no equivalent:
pulling just the strings from them means materialising the whole tape / owned
`Value` first. The numbers below are meon-only; they are here because
single-kind extraction is part of the architecture difference this document is
about.

Each line reports `full` vs `standalone` counts. For JSON the remaining
divergence comes from rules that do not see other rules: `find_objects` and
`find_arrays` track their own bracket nesting, but a bracket inside a string
is still a bracket to them, and `find_members` does not see surrounding
containers, so nested members are not found. `find_strings` is exact (string
content has no nesting), which is why it is the recommended single-sweep use.
Use the full `parse` or the context-aware finders when containment matters
(see
[`ARCHITECTURE.md §12`](https://github.com/vgnapuga/meon/blob/main/ARCHITECTURE.md#12-standalone-iterators)).
Shown for both `small` and `big`.

### stable - `cargo bench --bench meon-json_standalone`

**small (`--features benches/small`):**

#### Standalone - `find_*`
| Function       | `numbers`                  | `objects`                  | `nested`                   |
|----------------|----------------------------|----------------------------|----------------------------|
| `find_objects` | [21.168 µs]=[87.528 GiB/s] | [415.24 µs]=[3.2671 GiB/s] | [741.94 µs]=[1.4868 GiB/s] |
| `find_arrays`  | [45.917 µs]=[40.351 GiB/s] | [31.694 µs]=[42.804 GiB/s] | [228.15 µs]=[4.8351 GiB/s] |
| `find_strings` | [21.392 µs]=[86.614 GiB/s] | [1.9885 ms]=[698.63 MiB/s] | [2.1758 ms]=[519.15 MiB/s] |
| `find_members` | [19.694 µs]=[94.082 GiB/s] | [2.1805 ms]=[637.09 MiB/s] | [1.3375 ms]=[844.51 MiB/s] |

#### Context-aware - `context()` + `find_context_*`
| Function               | `numbers`                  | `objects`                  | `nested`                   |
|------------------------|----------------------------|----------------------------|----------------------------|
| `context`              | [20.626 µs]=[89.828 GiB/s] | [1.9531 ms]=[711.28 MiB/s] | [2.1001 ms]=[537.87 MiB/s] |
| `find_context_objects` | [20.962 µs]=[88.390 GiB/s] | [507.19 µs]=[2.6748 GiB/s] | [945.06 µs]=[1.1672 GiB/s] |
| `find_context_arrays`  | [48.777 µs]=[37.985 GiB/s] | [80.978 µs]=[16.753 GiB/s] | [329.17 µs]=[3.3511 GiB/s] |

#### Cold context - `find_context_*_cold`
| Function                    | `numbers`                  | `objects`                  | `nested`                   |
|-----------------------------|----------------------------|----------------------------|----------------------------|
| `find_context_objects_cold` | [42.910 µs]=[43.179 GiB/s] | [2.4769 ms]=[560.85 MiB/s] | [2.9730 ms]=[379.94 MiB/s] |
| `find_context_arrays_cold`  | [67.889 µs]=[27.292 GiB/s] | [2.0338 ms]=[683.06 MiB/s] | [2.3811 ms]=[474.40 MiB/s] |

**big (`--features benches/big`):**

#### Standalone - `find_*`
| Function       | `numbers`                  | `objects`                  | `nested`                   |
|----------------|----------------------------|----------------------------|----------------------------|
| `find_objects` | [9.3516 ms]=[22.801 GiB/s] | [47.569 ms]=[3.0869 GiB/s] | [78.542 ms]=[1.5231 GiB/s] |
| `find_arrays`  | [19.674 ms]=[10.838 GiB/s] | [13.272 ms]=[11.064 GiB/s] | [27.814 ms]=[4.3008 GiB/s] |
| `find_strings` | [9.3786 ms]=[22.735 GiB/s] | [197.52 ms]=[761.24 MiB/s] | [214.41 ms]=[571.30 MiB/s] |
| `find_members` | [9.4607 ms]=[22.537 GiB/s] | [217.83 ms]=[690.27 MiB/s] | [134.84 ms]=[908.42 MiB/s] |

#### Context-aware - `context()` + `find_context_*`
| Function               | `numbers`                  | `objects`                  | `nested`                   |
|------------------------|----------------------------|----------------------------|----------------------------|
| `context`              | [9.4476 ms]=[22.569 GiB/s] | [235.28 ms]=[639.08 MiB/s] | [252.87 ms]=[484.41 MiB/s] |
| `find_context_objects` | [9.4465 ms]=[22.572 GiB/s] | [58.707 ms]=[2.5012 GiB/s] | [98.314 ms]=[1.2167 GiB/s] |
| `find_context_arrays`  | [19.686 ms]=[10.831 GiB/s] | [19.791 ms]=[7.4194 GiB/s] | [36.647 ms]=[3.2642 GiB/s] |

#### Cold context - `find_context_*_cold`
| Function                    | `numbers`                  | `objects`                  | `nested`                   |
|-----------------------------|----------------------------|----------------------------|----------------------------|
| `find_context_objects_cold` | [18.834 ms]=[11.321 GiB/s] | [293.86 ms]=[511.69 MiB/s] | [349.79 ms]=[350.20 MiB/s] |
| `find_context_arrays_cold`  | [29.202 ms]=[7.3016 GiB/s] | [254.56 ms]=[590.68 MiB/s] | [290.25 ms]=[422.02 MiB/s] |

### nightly - `RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-json_standalone --features meon/avx2`

**small (`--features benches/small`):**

#### Standalone - `find_*`
| Function       | `numbers`                  | `objects`                  | `nested`                   |
|----------------|----------------------------|----------------------------|----------------------------|
| `find_objects` | [20.881 µs]=[88.732 GiB/s] | [318.58 µs]=[4.2584 GiB/s] | [618.11 µs]=[1.7846 GiB/s] |
| `find_arrays`  | [44.313 µs]=[41.812 GiB/s] | [32.620 µs]=[41.589 GiB/s] | [191.77 µs]=[5.7523 GiB/s] |
| `find_strings` | [21.875 µs]=[84.699 GiB/s] | [1.3608 ms]=[1020.9 MiB/s] | [1.4740 ms]=[766.33 MiB/s] |
| `find_members` | [19.965 µs]=[92.804 GiB/s] | [1.7261 ms]=[804.83 MiB/s] | [1.0663 ms]=[1.0346 GiB/s] |

#### Context-aware - `context()` + `find_context_*`
| Function               | `numbers`                  | `objects`                  | `nested`                   |
|------------------------|----------------------------|----------------------------|----------------------------|
| `context`              | [22.314 µs]=[83.033 GiB/s] | [1.5055 ms]=[922.75 MiB/s] | [1.6559 ms]=[682.15 MiB/s] |
| `find_context_objects` | [20.287 µs]=[91.330 GiB/s] | [425.83 µs]=[3.1858 GiB/s] | [740.60 µs]=[1.4895 GiB/s] |
| `find_context_arrays`  | [44.407 µs]=[41.724 GiB/s] | [89.325 µs]=[15.188 GiB/s] | [277.10 µs]=[3.9809 GiB/s] |

#### Cold context - `find_context_*_cold`
| Function                    | `numbers`                  | `objects`                  | `nested`                   |
|-----------------------------|----------------------------|----------------------------|----------------------------|
| `find_context_objects_cold` | [46.601 µs]=[39.759 GiB/s] | [1.9635 ms]=[707.51 MiB/s] | [2.3938 ms]=[471.88 MiB/s] |
| `find_context_arrays_cold`  | [66.482 µs]=[27.869 GiB/s] | [1.6160 ms]=[859.63 MiB/s] | [1.8979 ms]=[595.16 MiB/s] |

**big (`--features benches/big`):**

#### Standalone - `find_*`
| Function       | `numbers`                  | `objects`                  | `nested`                   |
|----------------|----------------------------|----------------------------|----------------------------|
| `find_objects` | [9.3605 ms]=[22.779 GiB/s] | [39.530 ms]=[3.7146 GiB/s] | [65.224 ms]=[1.8340 GiB/s] |
| `find_arrays`  | [19.479 ms]=[10.946 GiB/s] | [13.216 ms]=[11.111 GiB/s] | [24.282 ms]=[4.9264 GiB/s] |
| `find_strings` | [9.5225 ms]=[22.391 GiB/s] | [136.14 ms]=[1.0786 GiB/s] | [147.58 ms]=[830.02 MiB/s] |
| `find_members` | [9.3662 ms]=[22.765 GiB/s] | [172.91 ms]=[869.61 MiB/s] | [107.79 ms]=[1.1098 GiB/s] |

#### Context-aware - `context()` + `find_context_*`
| Function               | `numbers`                  | `objects`                  | `nested`                   |
|------------------------|----------------------------|----------------------------|----------------------------|
| `context`              | [9.4650 ms]=[22.527 GiB/s] | [192.18 ms]=[782.41 MiB/s] | [208.29 ms]=[588.10 MiB/s] |
| `find_context_objects` | [9.3429 ms]=[22.822 GiB/s] | [49.236 ms]=[2.9824 GiB/s] | [78.954 ms]=[1.5151 GiB/s] |
| `find_context_arrays`  | [19.768 ms]=[10.786 GiB/s] | [20.690 ms]=[7.0972 GiB/s] | [31.739 ms]=[3.7690 GiB/s] |

#### Cold context - `find_context_*_cold`
| Function                    | `numbers`                  | `objects`                  | `nested`                   |
|-----------------------------|----------------------------|----------------------------|----------------------------|
| `find_context_objects_cold` | [18.963 ms]=[11.244 GiB/s] | [243.10 ms]=[618.53 MiB/s] | [305.45 ms]=[401.03 MiB/s] |
| `find_context_arrays_cold`  | [28.902 ms]=[7.3774 GiB/s] | [214.70 ms]=[700.33 MiB/s] | [241.22 ms]=[507.81 MiB/s] |

---

## meon-json context-aware extraction (`context()` + `find_context_*`)

For JSON the opaque rule is the string: `context(source)` maps every string
region in one streaming pass, and the `find_context_*` variants skip candidate
delimiters inside them — a `{` inside a string value no longer counts as an
object open. Strings themselves keep only their context-free `find_strings`
(they *are* the context source). The current context-aware object/array
finders also track their own nesting; their budget is not shared with member
values as it is in the full parse. The logs below use historical semantics
and are retained as measurements of that older revision (see
[`ARCHITECTURE.md §12`](https://github.com/vgnapuga/meon/blob/main/ARCHITECTURE.md#12-standalone-iterators)).

Three groups per corpus:

- `context` — building the `ParseContext` alone. The map is built once per
  source and shared by every `find_context_*` over it, so this cost amortises
  across element kinds.
- `find_context_*` — the scan against a prebuilt map, with `full` vs
  `context-aware` counts alongside.
- `find_context_*_cold` — map build plus scan in a single call: the one-shot
  price when no map is reused.

---

## Reading the numbers

- A higher meon number reflects the job it does — span vectors, no validation,
  no number parsing, no unescaping. A consumer that needs typed values or
  decoded strings does that work on top of meon's spans.
- Compare a cell only against the same corpus in the same build block.
- `simd-json` and `sonic-rs` produce usable values directly; meon produces spans
  you project from. The gap is the cost of that materialisation, which your
  workload may or may not need.
- The `numbers` corpus shows the widest gap by construction; `objects` and
  `nested` are closer to a mixed real payload. Scale matters more than the
  small-input headline — see [Scaling from small to big](#scaling-from-small-to-big).
