# meon — Benchmarks

Throughput benchmarks for the [`meon-md`](https://github.com/vgnapuga/meon/blob/main/meon-md/README.md)
and [`meon-json`](https://github.com/vgnapuga/meon/blob/main/meon-json/README.md)
reference grammars, built on the [`meon`](https://github.com/vgnapuga/meon/blob/main/meon/README.md)
engine. They exist to track engine performance across changes and feature
flags, and to set its flat span vectors next to parsers that build other
output shapes (see [Scope & fairness](#scope--fairness)).

| Bench                 | Measures                                                                                                                                           |
|-----------------------|----------------------------------------------------------------------------------------------------------------------------------------------------|
| `meon-md_parse`       | `MarkdownParser::parse` — full single-pass parse.                                                                                                  |
| `meon-md_standalone`  | `find_*` iterators — one element kind, no context; plus the `context()` map build and the context-aware `find_context_*` variants (warm and cold). |
| `meon-md_compare`     | meon-md vs `pulldown-cmark` / `comrak` — cross-parser throughput.                                                                                  |
| `meon-md_offsets`     | small corpora with `Span<u16/u32/u64>`; 32 MiB corpora with `u32/u64`.                                                                             |
| `meon-json_parse`     | `JsonParser::parse` (+ `type_scalars`) — structural / typed parse.                                                                                 |
| `meon-json_standalone`| `find_*` iterators, the `context()` map and `find_context_*` variants.                                                                             |
| `meon-json_offsets`   | small corpora with `Span<u16/u32/u64>`; 32 MiB corpora with `u32/u64`.                                                                             |
| `meon-json_compare`   | meon-json vs `simd-json` / `sonic-rs` — cross-parser throughput.                                                                                   |

### Cold and warmed scenarios

- `meon-md_parse` and `meon-json_parse` — **isolated**: only the engine parser
  is timed; no cross-parser sanity pass or other parser's timed benchmark runs
  before it.
- `meon-md_compare` and `meon-json_compare` — **warmed**: all compared parsers
  run in one process after a one-time sanity/validation pass, so the allocator,
  pages and caches are shared and already warm. `pulldown-cmark`, `comrak`,
  `simd-json` and `sonic-rs` are measured under the same conditions as the
  corresponding meon parser.
- Absolute numbers from `_parse` and `_compare` answer different questions and
  are not interchangeable.

Per-corpus composition reports, full result tables, and the cross-parser
numbers live in their own documents — this file is the overview, how-to-run,
fairness frame and test hardware. For the cross-parser comparisons see
[***MD_COMPARE.md***](https://github.com/vgnapuga/meon/blob/main/benches/MD_COMPARE.md)
(Markdown) and
[***JSON_COMPARE.md***](https://github.com/vgnapuga/meon/blob/main/benches/JSON_COMPARE.md)
(JSON).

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
* ***BENCHMARKS.md***    <--
  * [***MD_COMPARE.md***](https://github.com/vgnapuga/meon/blob/main/benches/MD_COMPARE.md)
  * [***JSON_COMPARE.md***](https://github.com/vgnapuga/meon/blob/main/benches/JSON_COMPARE.md)
* [***FUZZING.md***](https://github.com/vgnapuga/meon/blob/main/fuzz/README.md)

---

## Corpora

### Markdown corpora (`meon-md_*`)

Each base document is tiled `REPEAT_COUNT` times so the working set
comfortably exceeds cache. The `small` feature keeps the default tiling;
`big` multiplies it by 100. With neither feature set, `small` is used.

| Corpus  | Shape                                                                  | Stresses                                                          |
|---------|------------------------------------------------------------------------|-------------------------------------------------------------------|
| `plain` | Prose only, no markup.                                                 | Fallback/text path, line loop. Ceiling case (near-pure scanning). |
| `hot`   | Light, evenly spread markup (~one of each common inline per paragraph).| Typical real-world document.                                      |
| `heavy` | Dense: headings, rules, quotes, fences, lists, nested inline.          | Every rule family at once, including nesting. Stress case.        |

> **Synthetic data notice.** Regular generated corpora do not establish a
> lower bound for production throughput. Real inputs differ in delimiter
> distribution, nesting, matched/unmatched rules and size; measure the workload
> you intend to parse.

Current Markdown reports include a pulldown-cmark composition cross-check
before the timed loops. Counts exclude container paragraphs and collapse
direct emphasis/strong wrappers to bold-italic; text is compared by byte
coverage excluding LF. A check mark means agreement under this mapping, not
CommonMark compliance or equality of all spans.

Current composition and historical measurements are in
[***MD_COMPARE.md***](https://github.com/vgnapuga/meon/blob/main/benches/MD_COMPARE.md).

### JSON corpora (`meon-json_*`)

Each corpus is one valid top-level JSON array, scaled by `REPEAT_COUNT`
(`benches/benches/docs_json.rs`); the `small` and `big` runs differ only in
that factor, selected by the corresponding Cargo feature.

| Corpus    | Shape                                                                  | Stresses                                                                 |
|-----------|------------------------------------------------------------------------|--------------------------------------------------------------------------|
| `numbers` | Flat array of numbers / bools / nulls.                                 | Scalar scanning. meon emits span vectors; validating parsers parse every number. |
| `objects` | Array of flat objects with mixed-typed fields.                         | Members, keys, typed scalars. A typical API payload.                     |
| `nested`  | Array of moderately nested objects (objects-in-objects, small arrays). | The unified nesting stack and the string rule.                           |

> **Synthetic data notice.** These corpora are generated programmatically with
> uniform structure; real JSON is less regular. Treat the figures as a
> demonstration of the architectural difference (a structural reader vs a
> validating parser), not as expected production throughput.

Exact per-corpus composition is in
[***JSON_COMPARE.md***](https://github.com/vgnapuga/meon/blob/main/benches/JSON_COMPARE.md).

---

## Running

Inside `nix develop`:

```sh
# Stable, scalar SWAR path:
cargo bench --bench meon-md_parse
cargo bench --bench meon-md_standalone
cargo bench --bench meon-md_compare
cargo bench --bench meon-md_offsets
cargo bench --bench meon-json_parse
cargo bench --bench meon-json_standalone
cargo bench --bench meon-json_offsets
cargo bench --bench meon-json_compare

# Nightly, AVX2 SIMD path, tuned for the host CPU:
RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-md_parse        --features meon/avx2
RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-md_standalone   --features meon/avx2
RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-md_compare      --features meon/avx2
RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-md_offsets      --features meon/avx2
RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-json_parse      --features meon/avx2
RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-json_standalone --features meon/avx2
RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-json_offsets    --features meon/avx2
RUSTFLAGS="-C target-cpu=native" cargo bench --bench meon-json_compare    --features meon/avx2

# Working-set size: `small` (default) or `big` (100x larger).
cargo bench --bench meon-md_parse        --features benches/small
cargo bench --bench meon-json_parse      --features benches/big
```

Criterion knobs (`SAMPLE_SIZE`, `SAMPLE_TIME`, `WARMUP_TIME`) live in
`benches/benches/docs_md.rs` and `benches/benches/docs_json.rs`. Defaults favour
a quick local run; raise them for publication-grade numbers.

---

## Scope & fairness

- **Intra-engine first.** `meon-md_parse` / `meon-md_standalone` /
  `meon-json_parse` measure *this* engine over *these* corpora — "did my
  change regress?" and "how much does AVX2 help?".
- **Cross-parser comparisons are architectural.** `meon-md` emits flat span
  vectors for a Markdown *subset* (no AST, reference-link resolution, or
  rendering); `meon-json` is a *structural reader* (no validation, number
  parsing, or string unescaping). The comparisons — against `pulldown-cmark` /
  `comrak`
  ([***MD_COMPARE.md***](https://github.com/vgnapuga/meon/blob/main/benches/MD_COMPARE.md))
  and against `simd-json` / `sonic-rs`
  ([***JSON_COMPARE.md***](https://github.com/vgnapuga/meon/blob/main/benches/JSON_COMPARE.md))
  — are framed there as different jobs with different output shapes: span
  vectors on one side, an event stream, AST, tape or owned value on the other.
- **End-to-end cost.** The timed region includes the internal `Vec`
  allocations, because that is what a real caller pays. Input and output are
  `black_box`-ed; document generation is outside the timed region.

---

## Performance notes

- **`max_nest` costs stack space, not per-line work.** The block-level
  active-block stack and the inline engine's bounded stacks are `[T; max_nest]`
  arrays initialised once per call rather than once per line, so per-line cost
  is flat in the cap and throughput follows the nesting a document actually
  uses. `meon-md` uses `4`, `meon-json` uses `64`. A very large cap still
  enlarges the stack frame, so keep it to what the grammar needs.
- **Output vectors allocate on first use.** Each field reserves
  `source.len() / div` elements when its rule first matches and stays
  unallocated otherwise, so the timed region pays for the element kinds the
  document contains rather than for every kind the grammar declares.
- **AVX-512 is implemented but not benchmarked.** The `avx512` feature exists
  (see [`swar.rs`](https://github.com/vgnapuga/meon/blob/main/meon/src/swar.rs))
  but no AVX-512 hardware was available during development. Contributions with
  real numbers are welcome.

---

## Test hardware

```
CPU:             AMD Ryzen 5 5625U (Zen 3)
RAM:             16 GB
OS:              NixOS 26.11
rustc (stable):  1.86.0
rustc (nightly): 1.98.0-nightly
Environment:     nix develop (isolated shell)
```

---

## Microarchitecture

Hardware counters for the full `meon-md_parse` pass over each corpus, taken on
the hardware above (`perf stat`, 10 runs, user-space counters, stable build,
`--profile-time 10`). Each cell reads `small -> big`:

| Corpus  | insn/cycle   | branch-misses  | cache-misses   |
|---------|--------------|----------------|----------------|
| `plain` | 5.24 -> 4.63 | 0.08% -> 0.05% | 1.53% -> 1.64% |
| `hot`   | 4.51 -> 3.86 | 0.08% -> 0.09% | 4.43% -> 2.45% |
| `heavy` | 3.99 -> 3.60 | 0.11% -> 0.11% | 7.38% -> 2.34% |

IPC holds at 3.6-5.2 with branch-misses near 0.1%, and the cache-miss rate
stays low as the input scales ~100x from `small` to `big` — the flat
span-vector working set stays largely cache-resident.

<details>
    <summary>small</summary>
    
    ```
    Performance counter stats for 'cargo bench --bench meon-md_parse --features benches/small -- plain/full --profile-time 10' (10 runs):
   
            10 255,34 msec task-clock:u                     #    0,999 CPUs utilized               ( +-  0,30% )
       42 674 110 004      cycles:u                         #    4,161 GHz                         ( +-  0,28% )  (83,31%)
      223 816 076 890      instructions:u                   #    5,24  insn per cycle              ( +-  0,29% )  (83,34%)
       33 134 188 619      branches:u                       #    3,231 G/sec                       ( +-  0,29% )  (83,35%)
           25 870 916      branch-misses:u                  #    0,08% of all branches             ( +-  0,30% )  (83,36%)
        1 944 807 734      cache-references:u               #  189,639 M/sec                       ( +-  0,29% )  (83,34%)
           29 813 164      cache-misses:u                   #    1,53% of all cache refs           ( +-  1,75% )  (83,33%)
   
              10,2609 +- 0,0305 seconds time elapsed  ( +-  0,30% )
    
    
    Performance counter stats for 'cargo bench --bench meon-md_parse --features benches/small -- hot/full --profile-time 10' (10 runs):
   
            10 268,06 msec task-clock:u                     #    0,999 CPUs utilized               ( +-  0,19% )
       42 681 927 715      cycles:u                         #    4,157 GHz                         ( +-  0,26% )  (83,35%)
      192 523 379 134      instructions:u                   #    4,51  insn per cycle              ( +-  0,26% )  (83,32%)
       35 395 367 986      branches:u                       #    3,447 G/sec                       ( +-  0,26% )  (83,35%)
           29 908 597      branch-misses:u                  #    0,08% of all branches             ( +-  0,25% )  (83,33%)
          714 819 216      cache-references:u               #   69,616 M/sec                       ( +-  0,26% )  (83,34%)
           31 667 471      cache-misses:u                   #    4,43% of all cache refs           ( +-  0,70% )  (83,33%)
  
              10,2773 +- 0,0181 seconds time elapsed  ( +-  0,18% )
    
    
    Performance counter stats for 'cargo bench --bench meon-md_parse --features benches/small -- heavy/full --profile-time 10' (10 runs):
  
            10 289,39 msec task-clock:u                     #    0,999 CPUs utilized               ( +-  0,13% )
       42 958 477 158      cycles:u                         #    4,175 GHz                         ( +-  0,10% )  (83,33%)
      171 612 691 428      instructions:u                   #    3,99  insn per cycle              ( +-  0,13% )  (83,32%)
       34 550 630 866      branches:u                       #    3,358 G/sec                       ( +-  0,13% )  (83,32%)
           37 801 388      branch-misses:u                  #    0,11% of all branches             ( +-  0,15% )  (83,35%)
          686 437 644      cache-references:u               #   66,713 M/sec                       ( +-  0,14% )  (83,35%)
           50 685 291      cache-misses:u                   #    7,38% of all cache refs           ( +-  0,79% )  (83,35%)
  
              10,2946 +- 0,0131 seconds time elapsed  ( +-  0,13% )
    ```

</details>

<details>
    <summary>big</summary>
    
    ```
    Performance counter stats for 'cargo bench --bench meon-md_parse --features benches/big -- plain/full --profile-time 10' (10 runs):
   
            15 767,77 msec task-clock:u                     #    1,000 CPUs utilized               ( +-  0,14% )
       56 643 970 983      cycles:u                         #    3,592 GHz                         ( +-  0,19% )  (83,32%)
      262 141 871 724      instructions:u                   #    4,63  insn per cycle              ( +-  0,18% )  (83,33%)
       42 058 678 359      branches:u                       #    2,667 G/sec                       ( +-  0,17% )  (83,33%)
           21 520 618      branch-misses:u                  #    0,05% of all branches             ( +-  3,50% )  (83,35%)
        2 430 397 699      cache-references:u               #  154,137 M/sec                       ( +-  0,18% )  (83,34%)
           39 841 212      cache-misses:u                   #    1,64% of all cache refs           ( +-  0,60% )  (83,33%)
   
              15,7724 +- 0,0220 seconds time elapsed  ( +-  0,14% )
    
    
    Performance counter stats for 'cargo bench --bench meon-md_parse --features benches/big -- hot/full --profile-time 10' (10 runs):
  
            15 806,14 msec task-clock:u                     #    0,999 CPUs utilized               ( +-  0,12% )
       45 490 581 293      cycles:u                         #    2,878 GHz                         ( +-  0,12% )  (83,34%)
      175 791 563 783      instructions:u                   #    3,86  insn per cycle              ( +-  0,15% )  (83,35%)
       33 813 950 707      branches:u                       #    2,139 G/sec                       ( +-  0,14% )  (83,35%)
           30 811 378      branch-misses:u                  #    0,09% of all branches             ( +-  0,82% )  (83,34%)
        1 200 582 401      cache-references:u               #   75,957 M/sec                       ( +-  0,13% )  (83,32%)
           29 400 810      cache-misses:u                   #    2,45% of all cache refs           ( +-  1,18% )  (83,32%)
  
              15,8152 +- 0,0179 seconds time elapsed  ( +-  0,11% )
    
    
    Performance counter stats for 'cargo bench --bench meon-md_parse --features benches/big -- heavy/full --profile-time 10' (10 runs):
  
            15 764,41 msec task-clock:u                     #    1,000 CPUs utilized               ( +-  0,17% )
       46 306 752 294      cycles:u                         #    2,937 GHz                         ( +-  0,19% )  (83,33%)
      166 886 658 528      instructions:u                   #    3,60  insn per cycle              ( +-  0,25% )  (83,34%)
       34 221 901 527      branches:u                       #    2,171 G/sec                       ( +-  0,25% )  (83,35%)
           37 571 311      branch-misses:u                  #    0,11% of all branches             ( +-  0,87% )  (83,34%)
        1 438 624 691      cache-references:u               #   91,258 M/sec                       ( +-  0,24% )  (83,34%)
           33 614 659      cache-misses:u                   #    2,34% of all cache refs           ( +-  0,65% )  (83,32%)
  
              15,7681 +- 0,0274 seconds time elapsed  ( +-  0,17% )
    ```

</details>
