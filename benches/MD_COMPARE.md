# meon-md — Cross-parser comparison

Throughput of [`meon-md`](https://github.com/vgnapuga/meon/blob/main/meon-md/README.md)
(built on the [`meon`](https://github.com/vgnapuga/meon/blob/main/meon/README.md)
engine) next to two CommonMark parsers, on the same corpora as the intra-engine
benches.

> **Three parsers, two different jobs.** `meon-md` is, by design, **not**
> CommonMark-compliant — it parses a Markdown subset into flat, type-indexed
> span vectors (O(1) access per element kind, single-type extraction via
> `find_*`, zero-copy spans). `pulldown-cmark` and `comrak` are full CommonMark
> and produce an event stream / an AST. A throughput gap is the difference
> between those jobs. `Throughput::Bytes` measures how fast the input is
> consumed, since the three produce different things.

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
  * ***MD_COMPARE.md***    <--
  * [***JSON_COMPARE.md***](https://github.com/vgnapuga/meon/blob/main/benches/JSON_COMPARE.md)
* [***FUZZING.md***](https://github.com/vgnapuga/meon/blob/main/fuzz/README.md)

---

## What is measured

One binary, `meon-md_compare`. Per corpus (`plain` / `hot` / `heavy`), three
parsers over identical input, each `black_box`-ed:

| Line             | Call                                             | What it produces                                          |
|------------------|--------------------------------------------------|-----------------------------------------------------------|
| `meon-md`        | `MarkdownParser::parse`                          | Flat, type-indexed span table for a Markdown subset.      |
| `pulldown-cmark` | `Parser::new(s)`, iterator fully drained         | Full CommonMark event stream, parse-only, no rendering.   |
| `comrak`         | `parse_document(&arena, s, &Options::default())` | Full CommonMark AST, no rendering. The upper bound.       |

`pulldown-cmark` is the closest in shape to meon's single pass (a forward event
stream, no owned tree). `comrak` is the upper bound: it builds an owned AST.

The same per-corpus composition report as the intra-engine benches is printed
before timing.

### Cold and warmed scenarios

`meon-md_parse` is the **isolated** scenario: only `meon-md` is timed, and no
cross-parser sanity pass or other parser's timed benchmark runs before it. The
shared composition report still runs before timing, but the measured process is
otherwise meon-only.

`meon-md_compare` is the **warmed** scenario: all three parsers run in the same
process, and a one-time sanity pass runs all three before timing. The allocator,
pages and caches are therefore shared and already warm. `pulldown-cmark` and
`comrak` are measured under the same warmed conditions as `meon-md`, so the
three-way comparison inside `_compare` is internally consistent.

Absolute numbers from `_parse` and `_compare` answer different questions and are
not interchangeable. Use `_parse` for an isolated single-parser run and
`_compare` for the warmed multi-parser scenario.

---

## Two different jobs

- **CommonMark non-compliance is deliberate.** `meon-md` targets a Markdown
  subset on purpose; it is not, and does not aim to be, a CommonMark parser.
  Its output is a flat, type-indexed span table — O(1) access per element kind,
  one-type extraction via `find_*`, zero-copy spans. A tree can be built on top
  of those spans if a consumer needs one. The comparators do the full CommonMark
  job and hand back an event stream / AST. The figures compare those two
  designs.

- **Feature delta.** The comparators handle reference-style links, raw HTML,
  HTML entities, indented code blocks, setext headings, link/emphasis
  precedence, tight/loose lists and more — none of which `meon-md` does, by
  design. They pay for that surface on every parse; meon does not.

- **Corpus bias.** The `plain` / `hot` / `heavy` corpora are written for
  `meon-md`'s feature set, so they under-exercise the CommonMark features the
  comparators still handle. Real CommonMark documents shift the comparators'
  cost relative to what is shown here.

- **Synthetic-data upper bound.** The corpora are programmatic and uniform.
  Treat every figure as an upper-bound estimate, not expected production
  throughput.

- **Build-flag / SIMD parity.** meon uses AVX2 only under `--features avx2` +
  `RUSTFLAGS="-C target-cpu=native"`; on stable it runs the scalar SWAR path.
  `pulldown-cmark` has its own opt-in `simd` scanner (not enabled by default
  here, see [Running](#running)); `comrak` is scalar. Every results block below
  states the exact build it was taken under; only rows built with comparable
  flags belong side by side.

- **Output shapes differ.** SoA spans vs an event stream vs an AST.
  `Throughput::Bytes` normalises by input size — it answers "how fast is the
  input consumed", since the three produce different things.

- **End-to-end cost.** Timed regions include each parser's own allocations
  (meon's output `Vec`s, comrak's arena). comrak gets a fresh arena per
  iteration; pulldown's event iterator is fully drained so nothing is skipped
  lazily. Corpus generation and the `&str` view are outside the timed region.

---

## Running

Inside `nix develop`:

```sh
# Stable, scalar (meon SWAR path, pulldown scalar, comrak scalar):
cargo bench --bench meon-md_compare

# Nightly, meon AVX2 path tuned for the host CPU:
RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-md_compare --features avx2
```

Dependency build flags (in `benches/Cargo.toml`), chosen to keep the comparators
on their parse-only path:

- `pulldown-cmark` - `default-features = false` (drops `html` rendering). To
  give pulldown its SIMD scanner for a fairer AVX row, add `features = ["simd"]`
  and note it in the results block.
- `comrak` - `default-features = false` (drops `syntect` / rendering deps; keeps
  `parse_document`, `Arena`, `Options`).

Hardware and Criterion knobs are shared with the intra-engine benches — see
*Test hardware* in
[***BENCHMARKS.md***](https://github.com/vgnapuga/meon/blob/main/benches/README.md)
and the knobs in `benches/benches/docs_md.rs`.

---

## Corpora

Each base document is tiled `REPEAT_COUNT` times so the working set exceeds
cache. The `small` and `big` runs differ only in `REPEAT_COUNT`, selected
by the `small` / `big` Cargo features of the `benches` package.

| Corpus  | Shape                                                                  | Stresses                                                          |
|---------|------------------------------------------------------------------------|-------------------------------------------------------------------|
| `plain` | Prose only, no markup.                                                 | Fallback/text path, line loop. Ceiling case (near-pure scanning). |
| `hot`   | Light, evenly spread markup (~one of each common inline per paragraph).| Bit more complicated than typical real-world document.            |
| `heavy` | Dense: headings, rules, quotes, fences, lists, nested inline.          | Every rule family at once, including nesting. Stress case.        |

> **Synthetic data notice.** All three corpora are generated programmatically
> with uniform, predictable structure. Real-world documents typically have
> **lower element density** and less regular patterns than `hot` or `heavy`.
> Treat the numbers as upper-bound estimates for your specific workload, not
> as expected production throughput.

### Corpus composition

**small (`--features benches/small`):**

```
┌─ corpus: plain
│  size:          2.80 MiB  (2937800 bytes)
│  elements:         2     (0.0 per KiB)
│  span mem:      0.00 MiB  (~0.0% of input, 8 B/span lower bound)
│
│          headings:         0 √    thematic_breaks:         0 √         paragraphs:         1 √
│       blockquotes:         0 √       fenced_codes:         0 √       bullet_items:         0 √
│     ordered_items:         0 √              bolds:         0 √            italics:         0 √
│      bold_italics:         0 √              codes:         0 √              links:         0 √
│         autolinks:         0 √        hard_breaks:         0 √              texts:         1 √
└─

┌─ corpus: hot
│  size:          0.79 MiB  (830600 bytes)
│  elements:     70000     (86.3 per KiB)
│  span mem:      0.53 MiB  (~67.4% of input, 8 B/span lower bound)
│
│          headings:      5000 √    thematic_breaks:         0 √         paragraphs:      5000 √
│       blockquotes:         0 √       fenced_codes:         0 √       bullet_items:         0 √
│     ordered_items:         0 √              bolds:      5000 √            italics:      5000 √
│      bold_italics:         0 √              codes:      5000 √              links:      5000 √
│         autolinks:      5000 √        hard_breaks:         0 √              texts:     35000 √
└─

┌─ corpus: heavy
│  size:          1.50 MiB  (1575020 bytes)
│  elements:    144000     (93.6 per KiB)
│  span mem:      1.10 MiB  (~73.1% of input, 8 B/span lower bound)
│
│          headings:      2000 √    thematic_breaks:      2000 √         paragraphs:      4000 √
│       blockquotes:      4000 √       fenced_codes:      4000 √       bullet_items:      6000 √
│     ordered_items:      4000 √              bolds:     12000 √            italics:     12000 √
│      bold_italics:      6000 √              codes:     10000 √              links:      6000 √
│         autolinks:      4000 √        hard_breaks:         0 √              texts:     68000 √
└─
```

**big (`--features benches/big`):**

```
┌─ corpus: plain
│  size:        280.17 MiB  (293780000 bytes)
│  elements:         2     (0.0 per KiB)
│  span mem:      0.00 MiB  (~0.0% of input, 8 B/span lower bound)
│
│          headings:         0 √    thematic_breaks:         0 √         paragraphs:         1 √
│       blockquotes:         0 √       fenced_codes:         0 √       bullet_items:         0 √
│     ordered_items:         0 √              bolds:         0 √            italics:         0 √
│      bold_italics:         0 √              codes:         0 √              links:         0 √
│         autolinks:         0 √        hard_breaks:         0 √              texts:         1 √
└─

┌─ corpus: hot
│  size:         79.21 MiB  (83060000 bytes)
│  elements:   7000000     (86.3 per KiB)
│  span mem:     53.41 MiB  (~67.4% of input, 8 B/span lower bound)
│
│          headings:    500000 √    thematic_breaks:         0 √         paragraphs:    500000 √
│       blockquotes:         0 √       fenced_codes:         0 √       bullet_items:         0 √
│     ordered_items:         0 √              bolds:    500000 √            italics:    500000 √
│      bold_italics:         0 √              codes:    500000 √              links:    500000 √
│         autolinks:    500000 √        hard_breaks:         0 √              texts:   3500000 √
└─

┌─ corpus: heavy
│  size:        150.21 MiB  (157502000 bytes)
│  elements:  14400000     (93.6 per KiB)
│  span mem:    109.86 MiB  (~73.1% of input, 8 B/span lower bound)
│
│          headings:    200000 √    thematic_breaks:    200000 √         paragraphs:    400000 √
│       blockquotes:    400000 √       fenced_codes:    400000 √       bullet_items:    600000 √
│     ordered_items:    400000 √              bolds:   1200000 √            italics:   1200000 √
│      bold_italics:    600000 √              codes:   1000000 √              links:    600000 √
│         autolinks:    400000 √        hard_breaks:         0 √              texts:   6800000 √
└─
```

---

## Results

> Throughput (`thrpt`) is the headline. Compare a cell only against the same
> corpus in the same build block. Each cell is the Criterion `time` / `thrpt`
> triple (low / median / high).

### stable - `cargo bench --bench meon-md_compare`

**small (`--features benches/small`):**

| Corpus  | `meon-md`                  | `pulldown-cmark`           | `comrak`                   |
|---------|----------------------------|----------------------------|----------------------------|
| `plain` | [958.96 µs]=[2.8531 GiB/s] | [3.1357 ms]=[893.48 MiB/s] | [8.5942 ms]=[326.00 MiB/s] |
| `hot`   | [799.49 µs]=[990.79 MiB/s] | [5.7558 ms]=[137.62 MiB/s] | [12.526 ms]=[63.239 MiB/s] |
| `heavy` | [1.8508 ms]=[811.59 MiB/s] | [13.009 ms]=[115.46 MiB/s] | [31.617 ms]=[47.508 MiB/s] |

**big (`--features benches/big`):**

| Corpus  | `meon-md`                  | `pulldown-cmark`           | `comrak`                  |
|---------|----------------------------|----------------------------|---------------------------|
| `plain` | [99.134 ms]=[2.7599 GiB/s] | [512.57 ms]=[546.60 MiB/s] | [1.7446 s]=[160.59 MiB/s] |
| `hot`   | [79.546 ms]=[995.80 MiB/s] | [883.96 ms]=[89.611 MiB/s] | [2.5298 s]=[31.312 MiB/s] |
| `heavy` | [182.91 ms]=[821.19 MiB/s] | [2.1923 s]=[68.515 MiB/s]  | [5.7502 s]=[26.122 MiB/s] |

### nightly - `RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-md_compare --features meon/avx2`

> meon on AVX2; `pulldown-cmark` and `comrak` scalar (no `simd` feature). The
> meon column is AVX2 against scalar comparators — not a like-for-like SIMD row.

**small (`--features benches/small`):**

| Corpus  | `meon-md`                  | `pulldown-cmark`           | `comrak`                   |
|---------|----------------------------|----------------------------|----------------------------|
| `plain` | [606.24 µs]=[4.5132 GiB/s] | [3.2188 ms]=[870.43 MiB/s] | [11.473 ms]=[244.21 MiB/s] |
| `hot`   | [674.90 µs]=[1.1462 GiB/s] | [5.7446 ms]=[137.89 MiB/s] | [12.522 ms]=[63.259 MiB/s] |
| `heavy` | [1.6391 ms]=[916.40 MiB/s] | [13.207 ms]=[113.73 MiB/s] | [31.933 ms]=[47.037 MiB/s] |

**big (`--features benches/big`):**

| Corpus  | `meon-md`                  | `pulldown-cmark`           | `comrak`                  |
|---------|----------------------------|----------------------------|---------------------------|
| `plain` | [64.128 ms]=[4.2665 GiB/s] | [582.70 ms]=[480.82 MiB/s] | [1.7635 s]=[158.88 MiB/s] |
| `hot`   | [69.126 ms]=[1.1191 GiB/s] | [931.26 ms]=[85.059 MiB/s] | [2.4501 s]=[32.330 MiB/s] |
| `heavy` | [166.94 ms]=[899.76 MiB/s] | [2.1978 s]=[68.345 MiB/s]  | [5.7569 s]=[26.091 MiB/s] |

---
  
## Scaling from small to big

The clearest expression of the architecture difference is how each parser holds
up as the input grows past cache (stable build, median `thrpt`):

| Parser              | `plain`            | `hot`              | `heavy`          |
|---------------------|--------------------|--------------------|------------------|
| `meon-md` - stable  | 2.85 -> 2.76 GiB/s | 991 -> 996 MiB/s   | 812 -> 821 MiB/s |
| `meon-md` - nightly | 4.51 -> 4.27 GiB/s | 1.15 -> 1.12 GiB/s | 916 -> 900 MiB/s |
| `pulldown-cmark`    | 893 -> 547 MiB/s   | 138 -> 90 MiB/s    | 115 -> 69 MiB/s  |
| `comrak`            | 326 -> 161 MiB/s   | 63 -> 31 MiB/s     | 48 -> 26 MiB/s   |

- **`meon-md` holds throughput nearly flat** from small to big: stable stays
  within ~4% (`heavy` even ticks up slightly), nightly within ~6%. The output
  is a compact, contiguous span table (`u32` pairs), so the working set stays
  cache-friendly as the document grows.
- **`pulldown-cmark` loses ~39–46%** at big — event-stream bookkeeping plus a
  growing working set push past cache.
- **`comrak` loses ~41–54%** and is slowest in absolute terms throughout — it
  materialises an owned AST, so allocation and pointer-chasing dominate as the
  document grows.

A flat span table degrades far less with scale than an event stream or an owned
tree. The AVX2 run shows the same pattern.

---

## meon-md standalone extraction (no comparator equivalent)

`find_*` scans the raw source for **one** element kind only — e.g. every bold
span — with no cross-element context. `pulldown-cmark` and `comrak` have no
equivalent: pulling just the bold spans from them means walking the full event
stream or AST. The numbers below are meon-only; they are here because per-type
extraction is part of the architecture difference this document is about.

Each line reports `full` vs `standalone` counts. By design they can differ: a
standalone scan has no fence/escape context (see
[`ARCHITECTURE.md §12`](https://github.com/vgnapuga/meon/blob/main/ARCHITECTURE.md#12-standalone-iterators)).
Shown for both `small` and `big`.

### stable - `cargo bench --bench meon-md_standalone`

**small (`--features benches/small`):**

#### Standalone - `find_*`
| Function               | `plain`                    | `hot`                      | `heavy`                    |
|------------------------|----------------------------|----------------------------|----------------------------|
| `find_codes`           | [28.955 µs]=[94.493 GiB/s] | [92.078 µs]=[8.4011 GiB/s] | [242.08 µs]=[6.0594 GiB/s] |
| `find_italics`         | [34.822 µs]=[78.573 GiB/s] | [150.68 µs]=[5.1337 GiB/s] | [428.05 µs]=[3.4268 GiB/s] |
| `find_bolds`           | [31.095 µs]=[87.991 GiB/s] | [156.44 µs]=[4.9448 GiB/s] | [440.67 µs]=[3.3287 GiB/s] |
| `find_bold_italics`    | [29.422 µs]=[92.994 GiB/s] | [130.88 µs]=[5.9103 GiB/s] | [408.39 µs]=[3.5918 GiB/s] |
| `find_autolinks`       | [31.420 µs]=[87.079 GiB/s] | [91.357 µs]=[8.4674 GiB/s] | [80.297 µs]=[18.268 GiB/s] |
| `find_links`           | [31.694 µs]=[86.328 GiB/s] | [204.77 µs]=[3.7777 GiB/s] | [251.81 µs]=[5.8253 GiB/s] |
| `find_headings`        | [31.170 µs]=[87.777 GiB/s] | [91.188 µs]=[8.4831 GiB/s] | [46.029 µs]=[31.868 GiB/s] |
| `find_thematic_breaks` | [43.259 µs]=[63.249 GiB/s] | [77.404 µs]=[9.9937 GiB/s] | [297.59 µs]=[4.9291 GiB/s] |
| `find_fenced_codes`    | [29.656 µs]=[92.259 GiB/s] | [65.211 µs]=[11.862 GiB/s] | [253.88 µs]=[5.7778 GiB/s] |
| `find_blockquotes`     | [33.771 µs]=[81.018 GiB/s] | [40.930 µs]=[18.900 GiB/s] | [123.29 µs]=[11.898 GiB/s] |
| `find_bullet_items`    | [43.502 µs]=[62.895 GiB/s] | [76.625 µs]=[10.095 GiB/s] | [278.35 µs]=[5.2698 GiB/s] |
| `find_ordered_items`   | [271.41 µs]=[10.081 GiB/s] | [102.92 µs]=[7.5163 GiB/s] | [230.81 µs]=[6.3551 GiB/s] |
 
#### Context-aware - `context()` + `find_context_*`
| Function                       | `plain`                    | `hot`                      | `heavy`                    |
|--------------------------------|----------------------------|----------------------------|----------------------------|
| `context`                      | [40.799 µs]=[67.061 GiB/s] | [418.99 µs]=[1.8462 GiB/s] | [693.50 µs]=[2.1151 GiB/s] |
| `find_context_italics`         | [30.273 µs]=[90.379 GiB/s] | [183.23 µs]=[4.2219 GiB/s] | [512.38 µs]=[2.8628 GiB/s] |
| `find_context_bolds`           | [28.890 µs]=[94.706 GiB/s] | [185.47 µs]=[4.1708 GiB/s] | [565.38 µs]=[2.5945 GiB/s] |
| `find_context_bold_italics`    | [32.293 µs]=[84.725 GiB/s] | [153.04 µs]=[5.0547 GiB/s] | [477.69 µs]=[3.0707 GiB/s] |
| `find_context_headings`        | [32.748 µs]=[83.549 GiB/s] | [111.21 µs]=[6.9561 GiB/s] | [59.326 µs]=[24.725 GiB/s] |
| `find_context_thematic_breaks` | [43.632 µs]=[62.708 GiB/s] | [77.705 µs]=[9.9551 GiB/s] | [335.07 µs]=[4.3777 GiB/s] |
| `find_context_blockquotes`     | [31.310 µs]=[87.387 GiB/s] | [41.322 µs]=[18.720 GiB/s] | [138.65 µs]=[10.579 GiB/s] |
| `find_context_bullet_items`    | [39.759 µs]=[68.816 GiB/s] | [76.699 µs]=[10.086 GiB/s] | [318.70 µs]=[4.6027 GiB/s] |
| `find_context_ordered_items`   | [275.29 µs]=[9.9389 GiB/s] | [102.22 µs]=[7.5672 GiB/s] | [271.64 µs]=[5.3999 GiB/s] |
 
#### Cold context - `find_context_*_cold`
| Function                            | `plain`                    | `hot`                      | `heavy`                    |
|-------------------------------------|----------------------------|----------------------------|----------------------------|
| `find_context_italics_cold`         | [71.604 µs]=[38.211 GiB/s] | [600.76 µs]=[1.2876 GiB/s] | [1.1982 ms]=[1.2242 GiB/s] |
| `find_context_bolds_cold`           | [77.061 µs]=[35.505 GiB/s] | [593.69 µs]=[1.3030 GiB/s] | [1.2789 ms]=[1.1470 GiB/s] |
| `find_context_bold_italics_cold`    | [70.879 µs]=[38.601 GiB/s] | [563.16 µs]=[1.3736 GiB/s] | [1.1890 ms]=[1.2337 GiB/s] |
| `find_context_headings_cold`        | [76.181 µs]=[35.915 GiB/s] | [525.00 µs]=[1.4735 GiB/s] | [754.24 µs]=[1.9448 GiB/s] |
| `find_context_thematic_breaks_cold` | [82.677 µs]=[33.093 GiB/s] | [496.15 µs]=[1.5591 GiB/s] | [1.0432 ms]=[1.4062 GiB/s] |
| `find_context_blockquotes_cold`     | [75.900 µs]=[36.048 GiB/s] | [459.08 µs]=[1.6850 GiB/s] | [832.02 µs]=[1.7630 GiB/s] |
| `find_context_bullet_items_cold`    | [79.719 µs]=[34.321 GiB/s] | [488.41 µs]=[1.5838 GiB/s] | [1.0169 ms]=[1.4425 GiB/s] |
| `find_context_ordered_items_cold`   | [333.74 µs]=[8.1981 GiB/s] | [514.94 µs]=[1.5022 GiB/s] | [973.69 µs]=[1.5065 GiB/s] |

**big (`--features benches/big`):**

#### Standalone - `find_*`
| Function               | `plain`                    | `hot`                      | `heavy`                    |
|------------------------|----------------------------|----------------------------|----------------------------|
| `find_codes`           | [12.017 ms]=[22.769 GiB/s] | [9.7519 ms]=[7.9323 GiB/s] | [25.693 ms]=[5.7091 GiB/s] |
| `find_italics`         | [12.001 ms]=[22.798 GiB/s] | [15.876 ms]=[4.8726 GiB/s] | [44.293 ms]=[3.3117 GiB/s] |
| `find_bolds`           | [12.119 ms]=[22.576 GiB/s] | [15.935 ms]=[4.8546 GiB/s] | [44.936 ms]=[3.2643 GiB/s] |
| `find_bold_italics`    | [12.040 ms]=[22.725 GiB/s] | [13.764 ms]=[5.6199 GiB/s] | [42.176 ms]=[3.4779 GiB/s] |
| `find_autolinks`       | [11.907 ms]=[22.978 GiB/s] | [9.9131 ms]=[7.8034 GiB/s] | [10.646 ms]=[13.778 GiB/s] |
| `find_links`           | [12.033 ms]=[22.738 GiB/s] | [20.585 ms]=[3.7578 GiB/s] | [26.488 ms]=[5.5378 GiB/s] |
| `find_headings`        | [12.102 ms]=[22.608 GiB/s] | [9.8073 ms]=[7.8876 GiB/s] | [8.8660 ms]=[16.545 GiB/s] |
| `find_thematic_breaks` | [13.761 ms]=[19.883 GiB/s] | [8.4656 ms]=[9.1376 GiB/s] | [30.760 ms]=[4.7688 GiB/s] |
| `find_fenced_codes`    | [11.999 ms]=[22.802 GiB/s] | [7.5859 ms]=[10.197 GiB/s] | [26.625 ms]=[5.5093 GiB/s] |
| `find_blockquotes`     | [12.081 ms]=[22.648 GiB/s] | [5.3278 ms]=[14.519 GiB/s] | [14.837 ms]=[9.8867 GiB/s] |
| `find_bullet_items`    | [13.856 ms]=[19.746 GiB/s] | [8.3481 ms]=[9.2662 GiB/s] | [28.802 ms]=[5.0928 GiB/s] |
| `find_ordered_items`   | [29.119 ms]=[9.3962 GiB/s] | [10.479 ms]=[7.3819 GiB/s] | [23.892 ms]=[6.1396 GiB/s] |

#### Context-aware - `context()` + `find_context_*`
| Function                       | `plain`                    | `hot`                      | `heavy`                    |
|--------------------------------|----------------------------|----------------------------|----------------------------|
| `context`                      | [13.791 ms]=[19.840 GiB/s] | [41.414 ms]=[1.8679 GiB/s] | [79.049 ms]=[1.8556 GiB/s] |
| `find_context_italics`         | [12.064 ms]=[22.680 GiB/s] | [18.689 ms]=[4.1390 GiB/s] | [51.715 ms]=[2.8364 GiB/s] |
| `find_context_bolds`           | [12.025 ms]=[22.752 GiB/s] | [18.828 ms]=[4.1086 GiB/s] | [58.678 ms]=[2.4998 GiB/s] |
| `find_context_bold_italics`    | [12.018 ms]=[22.767 GiB/s] | [16.269 ms]=[4.7547 GiB/s] | [48.841 ms]=[3.0033 GiB/s] |
| `find_context_headings`        | [11.996 ms]=[22.807 GiB/s] | [11.889 ms]=[6.5064 GiB/s] | [10.020 ms]=[14.640 GiB/s] |
| `find_context_thematic_breaks` | [13.821 ms]=[19.797 GiB/s] | [8.4988 ms]=[9.1020 GiB/s] | [34.653 ms]=[4.2330 GiB/s] |
| `find_context_blockquotes`     | [12.050 ms]=[22.705 GiB/s] | [5.2660 ms]=[14.690 GiB/s] | [15.909 ms]=[9.2205 GiB/s] |
| `find_context_bullet_items`    | [13.880 ms]=[19.712 GiB/s] | [8.4063 ms]=[9.2021 GiB/s] | [33.364 ms]=[4.3966 GiB/s] |
| `find_context_ordered_items`   | [29.771 ms]=[9.1902 GiB/s] | [10.446 ms]=[7.4053 GiB/s] | [27.881 ms]=[5.2612 GiB/s] |

#### Cold context - `find_context_*_cold`
| Function                            | `plain`                    | `hot`                      | `heavy`                    |
|-------------------------------------|----------------------------|----------------------------|----------------------------|
| `find_context_italics_cold`         | [25.695 ms]=[10.648 GiB/s] | [61.185 ms]=[1.2643 GiB/s] | [132.45 ms]=[1.1074 GiB/s] |
| `find_context_bolds_cold`           | [25.994 ms]=[10.525 GiB/s] | [61.262 ms]=[1.2627 GiB/s] | [136.99 ms]=[1.0708 GiB/s] |
| `find_context_bold_italics_cold`    | [26.083 ms]=[10.490 GiB/s] | [58.216 ms]=[1.3288 GiB/s] | [130.15 ms]=[1.1271 GiB/s] |
| `find_context_headings_cold`        | [25.863 ms]=[10.579 GiB/s] | [53.281 ms]=[1.4519 GiB/s] | [90.237 ms]=[1.6256 GiB/s] |
| `find_context_thematic_breaks_cold` | [27.812 ms]=[9.8378 GiB/s] | [49.975 ms]=[1.5479 GiB/s] | [113.95 ms]=[1.2873 GiB/s] |
| `find_context_blockquotes_cold`     | [25.883 ms]=[10.571 GiB/s] | [46.857 ms]=[1.6509 GiB/s] | [95.844 ms]=[1.5305 GiB/s] |
| `find_context_bullet_items_cold`    | [27.763 ms]=[9.8550 GiB/s] | [49.904 ms]=[1.5501 GiB/s] | [112.41 ms]=[1.3049 GiB/s] |
| `find_context_ordered_items_cold`   | [44.449 ms]=[6.1555 GiB/s] | [52.885 ms]=[1.4627 GiB/s] | [108.03 ms]=[1.3578 GiB/s] |

### nightly - `RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-md_standalone --features avx2`

**small (`--features benches/small`):**

#### Standalone - `find_*`
| Function               | `plain`                    | `hot`                      | `heavy`                    |
|------------------------|----------------------------|----------------------------|----------------------------|
| `find_codes`           | [30.117 µs]=[90.848 GiB/s] | [73.252 µs]=[10.560 GiB/s] | [203.12 µs]=[7.2218 GiB/s] |
| `find_italics`         | [32.973 µs]=[82.979 GiB/s] | [132.16 µs]=[5.8531 GiB/s] | [366.92 µs]=[3.9977 GiB/s] |
| `find_bolds`           | [32.818 µs]=[83.369 GiB/s] | [133.42 µs]=[5.7979 GiB/s] | [376.11 µs]=[3.9000 GiB/s] |
| `find_bold_italics`    | [29.557 µs]=[92.568 GiB/s] | [123.55 µs]=[6.2610 GiB/s] | [361.07 µs]=[4.0625 GiB/s] |
| `find_autolinks`       | [30.864 µs]=[88.648 GiB/s] | [72.678 µs]=[10.644 GiB/s] | [66.361 µs]=[22.104 GiB/s] |
| `find_links`           | [28.807 µs]=[94.979 GiB/s] | [167.15 µs]=[4.6279 GiB/s] | [208.91 µs]=[7.0214 GiB/s] |
| `find_headings`        | [28.875 µs]=[94.755 GiB/s] | [76.237 µs]=[10.147 GiB/s] | [41.863 µs]=[35.039 GiB/s] |
| `find_thematic_breaks` | [41.082 µs]=[66.600 GiB/s] | [72.719 µs]=[10.638 GiB/s] | [275.66 µs]=[5.3212 GiB/s] |
| `find_fenced_codes`    | [31.189 µs]=[87.725 GiB/s] | [62.681 µs]=[12.341 GiB/s] | [227.06 µs]=[6.4601 GiB/s] |
| `find_blockquotes`     | [30.473 µs]=[89.787 GiB/s] | [36.617 µs]=[21.126 GiB/s] | [107.71 µs]=[13.619 GiB/s] |
| `find_bullet_items`    | [40.895 µs]=[66.903 GiB/s] | [68.859 µs]=[11.234 GiB/s] | [230.54 µs]=[6.3628 GiB/s] |
| `find_ordered_items`   | [254.07 µs]=[10.769 GiB/s] | [95.290 µs]=[8.1179 GiB/s] | [199.74 µs]=[7.3437 GiB/s] |
 
#### Context-aware - `context()` + `find_context_*`
| Function                       | `plain`                    | `hot`                      | `heavy`                    |
|--------------------------------|----------------------------|----------------------------|----------------------------|
| `context`                      | [41.002 µs]=[66.729 GiB/s] | [354.62 µs]=[2.1814 GiB/s] | [578.91 µs]=[2.5338 GiB/s] |
| `find_context_italics`         | [32.981 µs]=[82.957 GiB/s] | [148.05 µs]=[5.2248 GiB/s] | [417.18 µs]=[3.5161 GiB/s] |
| `find_context_bolds`           | [30.586 µs]=[89.454 GiB/s] | [154.60 µs]=[5.0037 GiB/s] | [480.47 µs]=[3.0530 GiB/s] |
| `find_context_bold_italics`    | [30.507 µs]=[89.686 GiB/s] | [131.21 µs]=[5.8954 GiB/s] | [395.64 µs]=[3.7075 GiB/s] |
| `find_context_headings`        | [35.182 µs]=[77.768 GiB/s] | [95.412 µs]=[8.1075 GiB/s] | [54.731 µs]=[26.801 GiB/s] |
| `find_context_thematic_breaks` | [44.112 µs]=[62.026 GiB/s] | [72.919 µs]=[10.608 GiB/s] | [312.80 µs]=[4.6894 GiB/s] |
| `find_context_blockquotes`     | [32.558 µs]=[84.037 GiB/s] | [36.550 µs]=[21.164 GiB/s] | [124.57 µs]=[11.775 GiB/s] |
| `find_context_bullet_items`    | [40.188 µs]=[68.081 GiB/s] | [68.714 µs]=[11.258 GiB/s] | [273.83 µs]=[5.3568 GiB/s] |
| `find_context_ordered_items`   | [254.30 µs]=[10.759 GiB/s] | [95.348 µs]=[8.1130 GiB/s] | [242.08 µs]=[6.0594 GiB/s] |
 
#### Cold context - `find_context_*_cold`
| Function                            | `plain`                    | `hot`                      | `heavy`                    |
|-------------------------------------|----------------------------|----------------------------|----------------------------|
| `find_context_italics_cold`         | [70.964 µs]=[38.555 GiB/s] | [498.54 µs]=[1.5516 GiB/s] | [995.12 µs]=[1.4740 GiB/s] |
| `find_context_bolds_cold`           | [72.680 µs]=[37.645 GiB/s] | [504.80 µs]=[1.5324 GiB/s] | [1.0545 ms]=[1.3910 GiB/s] |
| `find_context_bold_italics_cold`    | [72.379 µs]=[37.801 GiB/s] | [486.11 µs]=[1.5913 GiB/s] | [978.47 µs]=[1.4991 GiB/s] |
| `find_context_headings_cold`        | [73.586 µs]=[37.182 GiB/s] | [451.51 µs]=[1.7133 GiB/s] | [634.30 µs]=[2.3125 GiB/s] |
| `find_context_thematic_breaks_cold` | [83.899 µs]=[32.611 GiB/s] | [425.33 µs]=[1.8187 GiB/s] | [883.55 µs]=[1.6602 GiB/s] |
| `find_context_blockquotes_cold`     | [73.745 µs]=[37.102 GiB/s] | [389.03 µs]=[1.9884 GiB/s] | [703.26 µs]=[2.0858 GiB/s] |
| `find_context_bullet_items_cold`    | [83.745 µs]=[32.671 GiB/s] | [421.31 µs]=[1.8361 GiB/s] | [844.62 µs]=[1.7367 GiB/s] |
| `find_context_ordered_items_cold`   | [292.64 µs]=[9.3494 GiB/s] | [446.07 µs]=[1.7342 GiB/s] | [816.05 µs]=[1.7975 GiB/s] |

**big (`--features benches/big`):**

#### Standalone - `find_*`
| Function               | `plain`                    | `hot`                      | `heavy`                    |
|------------------------|----------------------------|----------------------------|----------------------------|
| `find_codes`           | [12.019 ms]=[22.763 GiB/s] | [8.1787 ms]=[9.4582 GiB/s] | [21.499 ms]=[6.8230 GiB/s] |
| `find_italics`         | [12.000 ms]=[22.800 GiB/s] | [13.704 ms]=[5.6448 GiB/s] | [37.460 ms]=[3.9158 GiB/s] |
| `find_bolds`           | [12.097 ms]=[22.618 GiB/s] | [13.828 ms]=[5.5940 GiB/s] | [38.370 ms]=[3.8229 GiB/s] |
| `find_bold_italics`    | [12.067 ms]=[22.674 GiB/s] | [12.811 ms]=[6.0381 GiB/s] | [36.513 ms]=[4.0173 GiB/s] |
| `find_autolinks`       | [12.097 ms]=[22.618 GiB/s] | [8.0175 ms]=[9.6483 GiB/s] | [9.7114 ms]=[15.104 GiB/s] |
| `find_links`           | [11.948 ms]=[22.900 GiB/s] | [16.860 ms]=[4.5881 GiB/s] | [21.873 ms]=[6.7064 GiB/s] |
| `find_headings`        | [11.966 ms]=[22.866 GiB/s] | [8.2804 ms]=[9.3421 GiB/s] | [8.6747 ms]=[16.909 GiB/s] |
| `find_thematic_breaks` | [13.799 ms]=[19.827 GiB/s] | [7.9798 ms]=[9.6939 GiB/s] | [28.388 ms]=[5.1672 GiB/s] |
| `find_fenced_codes`    | [12.138 ms]=[22.541 GiB/s] | [7.2786 ms]=[10.628 GiB/s] | [23.774 ms]=[6.1700 GiB/s] |
| `find_blockquotes`     | [12.085 ms]=[22.640 GiB/s] | [5.0310 ms]=[15.376 GiB/s] | [13.499 ms]=[10.867 GiB/s] |
| `find_bullet_items`    | [13.777 ms]=[19.860 GiB/s] | [7.7999 ms]=[9.9176 GiB/s] | [24.011 ms]=[6.1091 GiB/s] |
| `find_ordered_items`   | [28.384 ms]=[9.6394 GiB/s] | [10.197 ms]=[7.5858 GiB/s] | [21.129 ms]=[6.9424 GiB/s] |
 
#### Context-aware - `context()` + `find_context_*`
| Function                       | `plain`                    | `hot`                      | `heavy`                    |
|--------------------------------|----------------------------|----------------------------|----------------------------|
| `context`                      | [13.933 ms]=[19.637 GiB/s] | [35.857 ms]=[2.1573 GiB/s] | [67.467 ms]=[2.1742 GiB/s] |
| `find_context_italics`         | [12.002 ms]=[22.796 GiB/s] | [15.307 ms]=[5.0535 GiB/s] | [41.508 ms]=[3.5339 GiB/s] |
| `find_context_bolds`           | [11.950 ms]=[22.895 GiB/s] | [15.961 ms]=[4.8466 GiB/s] | [48.594 ms]=[3.0186 GiB/s] |
| `find_context_bold_italics`    | [11.977 ms]=[22.844 GiB/s] | [13.675 ms]=[5.6568 GiB/s] | [40.133 ms]=[3.6549 GiB/s] |
| `find_context_headings`        | [12.144 ms]=[22.529 GiB/s] | [10.355 ms]=[7.4704 GiB/s] | [9.8345 ms]=[14.915 GiB/s] |
| `find_context_thematic_breaks` | [13.800 ms]=[19.826 GiB/s] | [8.0139 ms]=[9.6526 GiB/s] | [32.519 ms]=[4.5107 GiB/s] |
| `find_context_blockquotes`     | [12.019 ms]=[22.764 GiB/s] | [5.0412 ms]=[15.345 GiB/s] | [14.397 ms]=[10.189 GiB/s] |
| `find_context_bullet_items`    | [13.762 ms]=[19.881 GiB/s] | [7.7948 ms]=[9.9240 GiB/s] | [28.235 ms]=[5.1952 GiB/s] |
| `find_context_ordered_items`   | [28.456 ms]=[9.6150 GiB/s] | [10.147 ms]=[7.6238 GiB/s] | [25.345 ms]=[5.7876 GiB/s] |
 
#### Cold context - `find_context_*_cold`
| Function                            | `plain`                    | `hot`                      | `heavy`                    |
|-------------------------------------|----------------------------|----------------------------|----------------------------|
| `find_context_italics_cold`         | [26.212 ms]=[10.438 GiB/s] | [51.190 ms]=[1.5111 GiB/s] | [110.07 ms]=[1.3326 GiB/s] |
| `find_context_bolds_cold`           | [25.730 ms]=[10.634 GiB/s] | [51.774 ms]=[1.4941 GiB/s] | [116.81 ms]=[1.2557 GiB/s] |
| `find_context_bold_italics_cold`    | [25.902 ms]=[10.563 GiB/s] | [49.558 ms]=[1.5609 GiB/s] | [107.74 ms]=[1.3615 GiB/s] |
| `find_context_headings_cold`        | [25.946 ms]=[10.545 GiB/s] | [46.160 ms]=[1.6758 GiB/s] | [77.732 ms]=[1.8871 GiB/s] |
| `find_context_thematic_breaks_cold` | [27.705 ms]=[9.8756 GiB/s] | [43.327 ms]=[1.7854 GiB/s] | [100.15 ms]=[1.4646 GiB/s] |
| `find_context_blockquotes_cold`     | [25.815 ms]=[10.599 GiB/s] | [41.086 ms]=[1.8828 GiB/s] | [82.467 ms]=[1.7787 GiB/s] |
| `find_context_bullet_items_cold`    | [27.680 ms]=[9.8845 GiB/s] | [43.517 ms]=[1.7776 GiB/s] | [96.512 ms]=[1.5199 GiB/s] |
| `find_context_ordered_items_cold`   | [42.507 ms]=[6.4366 GiB/s] | [45.480 ms]=[1.7009 GiB/s] | [93.458 ms]=[1.5695 GiB/s] |

---

## meon-md context-aware extraction (`context()` + `find_context_*`)

`context(source)` builds the opaque-region map — fenced blocks, code spans,
autolinks and fully opaque links/images — in a forward scan with bounded
searches; `find_context_*` is the same standalone
matcher with candidate delimiters inside those regions skipped and line
structure respected. Transparent symmetric/asymmetric and non-fence line/block
rules get a variant; the opaque sources keep only their
context-free `find_*`. This closes the fence/opacity divergence the section
above documents — the `full` vs `context-aware` counts are reported alongside
(see
[`ARCHITECTURE.md §12`](https://github.com/vgnapuga/meon/blob/main/ARCHITECTURE.md#12-standalone-iterators)).

Three groups per corpus:

- `context` — building the `ParseContext` alone. The map is built once per
  source and shared by every `find_context_*` over it, so this cost amortises
  across element kinds.
- `find_context_*` — the scan against a prebuilt map; the per-candidate
  overhead relative to the context-free `find_*` above.
- `find_context_*_cold` — map build plus scan in a single call: the one-shot
  price when no map is reused.

---

## Reading the numbers

- The figures show an architectural difference (flat type-indexed spans vs event
  stream vs AST) and `meon-md`'s deliberate Markdown-subset scope. A consumer
  that needs a tree can build one over meon's spans.
- Compare a cell only against the same corpus in the same build block.
- `pulldown-cmark` is the closest-shape pair; `comrak` is the upper bound (it
  owns a tree). The gap between them brackets the cost of AST construction over a
  pure event stream.
- **Scaling is the real signal.** meon holds throughput flat from small to big;
  the comparators lose 34–51%. A flat span table is what stays cache-resident.
- The corpora are written for `meon-md`'s subset; a real-world CommonMark
  workload shifts the comparators' cost relative to what is shown.
