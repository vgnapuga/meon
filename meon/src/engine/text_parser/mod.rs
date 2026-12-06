//! Runtime parsing macros: `parse_text!`, `parse_inline!`, `parse_line!`,
//! `parse_block!`, and `define_standalone_fns!`.
//!
//! These macros are the engine core. They are `#[macro_export]`-ed so that
//! qualified paths emitted by `define_parser!` (e.g. `meon::parse_text!(...)`)
//! resolve correctly from any dependent crate. They are marked
//! `#[doc(hidden)]` because they are not part of the stable public API —
//! grammar authors interact with `define_parser!` only.

pub mod standalone;

pub mod inline;
pub use crate::parse_inline;

pub mod line;
pub use crate::parse_line;

pub mod block;
pub use crate::parse_block;

/// Full single-pass text parser — the `parse_text!` macro.
///
/// # Three rule families
///
/// Every grammar element belongs to one family, chosen by where it can begin
/// and end in the source.
///
/// **Inline** elements live inside a run of text and are found by scanning for
/// trigger bytes. `inline` fields hold a user type with several spans
/// (`Vec<T>`, e.g. a link); `inline_simple` fields hold one span each
/// (`Vec<Span>`, e.g. bold, or the `fallback` plain text, optionally merged
/// with `merge_simple = true`).
///
/// **Line** elements cover exactly one line: they start at its first byte and
/// consume it, so no inline scan runs on the line itself. `line(byte, max)`
/// and `line_simple(bytes, min)` both produce `Vec<(Type, Span)>`, matched by
/// [`crate::parse_line!`].
///
/// **Block** elements start on one line and end on a later one, tracked by the
/// active block stack. `block` items (`(pattern)`, `num(...)`) are per-line
/// leaves with metadata, `Vec<(Type, Span)>`. `block_simple` covers `fence`
/// (open fence line through close fence line, inline scanning suppressed
/// inside), `cont` (consecutive lines starting with the marker) and the
/// `fallback` paragraph run, all `Vec<Span>`. Matched by [`crate::parse_block!`].
///
/// # Per-line dispatch
///
/// ```text
/// 1. Blank line          → flush the run, close every open frame — unless a
///                          fence is the innermost one: the line is then fence
///                          content and every frame stays open — advance. A
///                          line of `sep` and `tab` bytes alone is blank.
/// 2. parse_block! peel   → continue or close the frames already open.
/// 3. parse_block! open   → open new fence / cont / block items.
/// 4. parse_line!         → match a whole-line rule.
/// 5. Inline scan         → trailing content after a matched marker, or a
///                          deferred multi-line run (below).
/// ```
///
/// Steps 2–4 short-circuit on the first match. While a fence is the innermost
/// open frame the line is consumed whole and step 5 does not run. If an outer
/// continuation closes mid-line, the line is reprocessed from its start
/// against the shallower stack.
///
/// # Multi-line runs
///
/// A line that matches no rule while no block is open is not scanned at once.
/// Its start is recorded in `para_start` and the loop moves to the next line;
/// the run grows while the following lines also fall through. The run is
/// flushed as **one** `parse_inline!` call — and its paragraph span recorded —
/// at a blank line, at a line where a line or block rule matches, or at the
/// end of input. Inside the run every `eol` is ordinary content, so the
/// inline stack survives it: a grammar with empty `lines {}` / `blocks {}`
/// sections (JSON) gets one run over the whole input, blank lines aside. The
/// `eol` that ends the run's last line is not part of the scanned run, the
/// same as for a single-line call; the paragraph span still includes it.
///
/// Lines of `cont` frames alone run the same way: a line whose content
/// follows the markers of the open frames, all of them `cont` frames, starts
/// a run, and the next lines of the same frames alone — the same depth, no
/// frame or item opened, content that is not `sep` and `tab` bytes alone —
/// go on with it. The markers of every line after the first are no content
/// of the run: the inline scan steps past them at each `eol`, and its forward
/// searches skip the bytes among them. An element can still span them, as
/// a pair across two lines of the frames does. The run is flushed at the
/// first line that does not go on with it, or at the end of input.
///
/// Trailing content after any other matched line or block marker is scanned
/// by a single-line `parse_inline!` call; it cannot continue onto another
/// line.
///
/// # Standalone iterators
///
/// The generated `find_*` methods (see [`crate::define_standalone_fns!`]) scan
/// the source independently of this macro. They carry no cross-element state,
/// so they may match bytes the full parse suppresses (a delimiter inside a
/// fence); counts can differ by design.
///
/// # Expansion
///
/// ```text
/// parse_text!(src; state=…, off=…, sep=…, eol=…, tab=…, escape=…, max_nest=…, crlf=…,
///            max_inline_span=…, max_line_span=…, max_block_span=…, reparse=…;
///            <sections>)
///    ├─ @cs   — split the sections into [inline], [lines], [blocks]
///    ├─ @ci   — inline settings: merge_simple, fallback, hard_break, the
///    │          on_trigger byte sets
///    ├─ @cb   — block settings: block_simple rules, block rules, fallback
///    └─ @body — the parsing loop
/// ```
///
/// Scanning uses the prefix whose end offset fits in the selected span type.
/// The returned content borrows the original source in full.
/// The generated parser supplies its concrete state type. Direct calls can
/// omit `state` to use the `ParseState` alias from `define_content!`.
///
/// # Loop state
///
/// - `pos` always advances; the loop is O(n) in the source length.
/// - `_active_stack: [(usize, usize); max_nest]` and `_active_depth` —
///   the open block frames (see [`crate::parse_block!`] for the encoding).
/// - `para_start` — start of the current fallthrough run, `None` when no run
///   is open. Also the run's inline-scan start.
///
/// Plain text is emitted only by `parse_inline!`: by the run's own call for a
/// deferred run, by the single-line call for content after a matched marker.
/// Bytes outside both — `eol` bytes between runs, lines consumed by a `line`
/// rule or a fence — belong to no fallback span.
///
/// # Context bytes and span caps
///
/// | Parameter         | Meaning                                            | Default |
/// |-------------------|----------------------------------------------------|---------|
/// | `sep`             | Word separator                                     | —       |
/// | `eol`             | Line terminator                                    | —       |
/// | `tab`             | Tab character                                      | —       |
/// | `escape`          | Escape prefix                                      | —       |
/// | `max_nest`        | Nesting cap shared by the inline and block stacks  | `1`     |
/// | `crlf`            | A `\r` before `eol` is part of the line end       | `false` |
/// | `max_inline_span` | Optional inline span cap, in bytes                 | absent  |
/// | `max_line_span`   | Optional line span cap, in bytes                   | absent  |
/// | `max_block_span`  | Optional block span cap, in bytes                  | absent  |
///
/// `max_nest` bounds the unified inline stack of [`crate::parse_inline!`]
/// (symmetric and asymmetric with `parse_inside = true`, key_value) and the
/// block stack of [`crate::parse_block!`]. At `1` nothing self-nests and at
/// most one block is open. A `symmetric` or `asymmetric` rule with
/// `parse_inside = false` never touches the stack.
///
/// The three `max_*_span` values are optional tokens: `[]` means no cap and
/// generates no check, fallback or reparse code; `[N]` enables the cap.
/// `define_parser!` normalizes `0` and the selected offset type's maximum to
/// `[]`. Each cap counts bytes of the rule's content, excluding its own
/// delimiters and skipped separators. `chained` and `key_value` sum the
/// lengths of their two components. `line_simple` has no content.
/// A fence counts the body between the fence lines, including its line
/// endings. Continuation prefixes recognized by the parser are excluded from
/// content length. Paragraphs and continuation blocks exclude their
/// terminating line ending.
///
/// A span longer than its cap is not emitted. An inline transparent span
/// keeps its inner spans and text; an inline `parse_inside = false` span and a
/// `chained` element are reparsed inside; a `key_value` pair is dropped
/// without reparse; a line or block item span goes to `blocks { fallback =>
/// ... }`; an over-long fence is reparsed as paragraph runs and is no longer
/// opaque. A plain paragraph longer than the block cap has no block span;
/// its inline scan still runs.
///
/// # Known limitations
///
/// - Overlapping inline rules are dispatched by a fixed kind order
///   (`symmetric`, `asymmetric`, `chained`, `key_value`); declaration order
///   is preserved only within a kind. There is no format-specific precedence
///   table.
#[macro_export]
macro_rules! parse_text {
    // `max_nest` and `crlf` are always present: `define_parser!` defaults
    // them to `1` and `false` before emitting this call.
    (
        $src:expr ;
        sep = $sep:literal, eol = $eol:literal,
        tab = $tab:literal, escape = $esc:literal, max_nest = $maxn:literal,
        crlf = $crlf:ident,
        max_inline_span = $max_inline:tt,
        max_line_span = $max_line:tt,
        max_block_span = $max_block:tt,
        reparse = $reparse:tt ;
        $($sections:tt)*
    ) => {
        $crate::parse_text!(
            $src ;
            off = u32,
            sep = $sep, eol = $eol, tab = $tab, escape = $esc, max_nest = $maxn,
            crlf = $crlf, max_inline_span = $max_inline, max_line_span = $max_line,
            max_block_span = $max_block, reparse = $reparse ;
            $($sections)*
        )
    };

    (
        $src:expr ;
        off = $off:ty,
        $($rest:tt)*
    ) => {
        $crate::parse_text!($src; state = ParseState, off = $off, $($rest)*)
    };

    (
        $src:expr ;
        state = $parse_state:ty, off = $off:ty,
        sep = $sep:literal, eol = $eol:literal,
        tab = $tab:literal, escape = $esc:literal, max_nest = $maxn:literal,
        crlf = $crlf:ident,
        max_inline_span = $max_inline:tt,
        max_line_span = $max_line:tt,
        max_block_span = $max_block:tt,
        reparse = $reparse:tt ;
        $($sections:tt)*
    ) => {
        $crate::parse_text!(@cs
            ctx = ($src, $parse_state, $off, $sep, $eol, $tab, $esc, $maxn, $crlf,
                   $max_inline, $max_line, $max_block, $reparse)
            il  = []
            ln  = []
            bl  = []
            rem = [$($sections)*]
        )
    };

    (@cs ctx=$ctx:tt il=[$($il:tt)*] ln=$ln:tt bl=$bl:tt
        rem = [inline { $($new:tt)* } $($rest:tt)*]
    ) => {
        $crate::parse_text!(@cs ctx=$ctx
            il=[$($il)* $($new)*] ln=$ln bl=$bl rem=[$($rest)*])
    };

    (@cs ctx=$ctx:tt il=$il:tt ln=[$($ln:tt)*] bl=$bl:tt
        rem = [lines { $($new:tt)* } $($rest:tt)*]
    ) => {
        $crate::parse_text!(@cs ctx=$ctx
            il=$il ln=[$($ln)* $($new)*] bl=$bl rem=[$($rest)*])
    };

    (@cs ctx=$ctx:tt il=$il:tt ln=$ln:tt bl=[$($bl:tt)*]
        rem = [blocks { $($new:tt)* } $($rest:tt)*]
    ) => {
        $crate::parse_text!(@cs ctx=$ctx
            il=$il ln=$ln bl=[$($bl)* $($new)*] rem=[$($rest)*])
    };

    (@cs ctx=$ctx:tt il=[$($il:tt)*] ln=[$($ln:tt)*] bl=[$($bl:tt)*] rem=[]) => {
        $crate::parse_text!(@ci ctx=$ctx
            ln=[$($ln)*] bl=[$($bl)*]
            ms=[] ftx=[] ilt=[]
            hb=[] finders=[]
            rem=[$($il)*])
    };

    (@ci ctx=$ctx:tt ln=$ln:tt bl=$bl:tt
        ms=$ms:tt ftx=$ftx:tt ilt=$ilt:tt hb=$hb:tt finders=$finders:tt
        rem = [merge_simple = $flag:ident ; $($rest:tt)*]
    ) => {
        $crate::parse_text!(@ci ctx=$ctx ln=$ln bl=$bl
            ms=[$flag] ftx=$ftx ilt=$ilt hb=$hb finders=$finders
            rem=[$($rest)*])
    };

    (@ci ctx=$ctx:tt ln=$ln:tt bl=$bl:tt
        ms=$ms:tt ftx=$ftx:tt ilt=$ilt:tt hb=$hb:tt finders=$finders:tt
        rem = [fallback => $tx:ident ; $($rest:tt)*]
    ) => {
        $crate::parse_text!(@ci ctx=$ctx ln=$ln bl=$bl
            ms=$ms ftx=[$tx] ilt=$ilt hb=$hb finders=$finders
            rem=[$($rest)*])
    };

    (@ci ctx=$ctx:tt ln=$ln:tt bl=$bl:tt
        ms=$ms:tt ftx=$ftx:tt ilt=[$($ilt:tt)*] hb=$hb:tt finders=$finders:tt
        rem = [hard_break($hb_esc:literal, $sp:literal, $sp_min:literal) => $hb_fld:ident ; $($rest:tt)*]
    ) => {
        $crate::parse_text!(@ci ctx=$ctx ln=$ln bl=$bl ms=$ms ftx=$ftx
            ilt=[$($ilt)* hard_break($hb_esc, $sp, $sp_min) => $hb_fld ;]
            hb=[$hb_esc, $sp, $sp_min => $hb_fld]
            finders=$finders
            rem=[$($rest)*])
    };

    // Collect on_trigger(...) { ... } blocks.
    (@ci ctx=$ctx:tt ln=$ln:tt bl=$bl:tt
        ms=$ms:tt ftx=$ftx:tt ilt=[$($ilt:tt)*] hb=$hb:tt finders=[$($f:tt)*]
        rem = [on_trigger($($fn_b:literal),+) { $($inner:tt)* } $($rest:tt)*]
    ) => {
        $crate::parse_text!(@ci ctx=$ctx ln=$ln bl=$bl ms=$ms ftx=$ftx
            ilt=[$($ilt)* on_trigger($($fn_b),+) { $($inner)* }]
            hb=$hb finders=[$($f)* $($fn_b)*]
            rem=[$($rest)*])
    };

    (@ci
        ctx=($src:expr, $parse_state:ty, $off:ty, $sep:literal, $eol:literal, $tab:literal, $esc:literal, $maxn:literal,
             $crlf:ident, $max_inline:tt, $max_line:tt, $max_block:tt, $reparse:tt)
        ln=[$($ln:tt)*] bl=[$($bl:tt)*]
        ms=[$merge_il:tt] ftx=[$tx:ident] ilt=[$($ilt:tt)*]
        hb=$hb:tt finders=$finders:tt
        rem=[]
    ) => {
        $crate::parse_text!(@cb
            ctx=($src, $parse_state, $off, $sep, $eol, $tab, $esc, $maxn, $crlf,
                 $max_inline, $max_line, $max_block, $reparse)
            merge_il=$merge_il tx=$tx ilt=[$($ilt)*] ln=[$($ln)*]
            hb=$hb finders=$finders
            sr=[] br=[] fpara=[]
            rem=[$($bl)*])
    };

    (@ci
        ctx=($src:expr, $parse_state:ty, $off:ty, $sep:literal, $eol:literal, $tab:literal, $esc:literal, $maxn:literal,
             $crlf:ident, $max_inline:tt, $max_line:tt, $max_block:tt, $reparse:tt)
        ln=[$($ln:tt)*] bl=[$($bl:tt)*]
        ms=[] ftx=[$tx:ident] ilt=[$($ilt:tt)*]
        hb=$hb:tt finders=$finders:tt
        rem=[]
    ) => {
        $crate::parse_text!(@cb
            ctx=($src, $parse_state, $off, $sep, $eol, $tab, $esc, $maxn, $crlf,
                 $max_inline, $max_line, $max_block, $reparse)
            merge_il=false tx=$tx ilt=[$($ilt)*] ln=[$($ln)*]
            hb=$hb finders=$finders
            sr=[] br=[] fpara=[]
            rem=[$($bl)*])
    };

    (@cb ctx=$ctx:tt merge_il=$merge_il:tt tx=$tx:ident ilt=$ilt:tt ln=$ln:tt
        hb=$hb:tt finders=$finders:tt
        sr=[$($sr:tt)*] br=$br:tt fpara=$fpara:tt
        rem = [block_simple { $($new:tt)* } $($rest:tt)*]
    ) => {
        $crate::parse_text!(@cb ctx=$ctx merge_il=$merge_il tx=$tx ilt=$ilt ln=$ln
            hb=$hb finders=$finders
            sr=[$($sr)* $($new)*] br=$br fpara=$fpara rem=[$($rest)*])
    };

    (@cb ctx=$ctx:tt merge_il=$merge_il:tt tx=$tx:ident ilt=$ilt:tt ln=$ln:tt
        hb=$hb:tt finders=$finders:tt
        sr=$sr:tt br=[$($br:tt)*] fpara=$fpara:tt
        rem = [block { $($new:tt)* } $($rest:tt)*]
    ) => {
        $crate::parse_text!(@cb ctx=$ctx merge_il=$merge_il tx=$tx ilt=$ilt ln=$ln
            hb=$hb finders=$finders
            sr=$sr br=[$($br)* $($new)*] fpara=$fpara rem=[$($rest)*])
    };

    (@cb ctx=$ctx:tt merge_il=$merge_il:tt tx=$tx:ident ilt=$ilt:tt ln=$ln:tt
        hb=$hb:tt finders=$finders:tt
        sr=$sr:tt br=$br:tt fpara=$fpara:tt
        rem = [fallback => $para:ident ; $($rest:tt)*]
    ) => {
        $crate::parse_text!(@cb ctx=$ctx merge_il=$merge_il tx=$tx ilt=$ilt ln=$ln
            hb=$hb finders=$finders
            sr=$sr br=$br fpara=[$para] rem=[$($rest)*])
    };

    (@cb ctx=$ctx:tt merge_il=$merge_il:tt tx=$tx:ident ilt=$ilt:tt ln=$ln:tt
        hb=$hb:tt finders=$finders:tt
        sr=$sr:tt br=$br:tt fpara=$fpara:tt
        rem = [fallback => $para:ident]
    ) => {
        $crate::parse_text!(@cb ctx=$ctx merge_il=$merge_il tx=$tx ilt=$ilt ln=$ln
            hb=$hb finders=$finders
            sr=$sr br=$br fpara=[$para] rem=[])
    };

    (@cb
        ctx=($src:expr, $parse_state:ty, $off:ty, $sep:literal, $eol:literal, $tab:literal, $esc:literal, $maxn:literal,
             $crlf:ident, $max_inline:tt, $max_line:tt, $max_block:tt, $reparse:tt)
        merge_il=$merge_il:tt tx=$tx:ident ilt=[$($ilt:tt)*] ln=[$($ln:tt)*]
        hb=$hb:tt finders=[$($f:literal)*]
        sr=[$($sr:tt)*] br=[$($br:tt)*] fpara=[$para:ident]
        rem=[]
    ) => {
        $crate::parse_text!(@body
            $src, $parse_state, $off, $sep, $eol, $tab, $esc, $maxn, $crlf,
            $max_inline, $max_line, $max_block, $reparse,
            $tx, $merge_il,
            [$($ilt)*], [$($ln)*],
            [$($sr)*], [$($br)*],
            $para,
            hb = $hb,
            finders = [$($f)*]
        )
    };


    (@body
            $src:expr, $parse_state:ty, $off:ty, $sep:literal, $eol:literal, $tab:literal, $esc:literal, $maxn:literal,
            $crlf:ident, $max_inline:tt, $max_line:tt, $max_block:tt, $reparse:tt,
            $tx:ident, $merge_il:tt,
            [$($ilt:tt)*], [$($ln:tt)*],
            [$($sr:tt)*], [$($br:tt)*],
            $para:ident,
            hb = $hb:tt,
            finders = [$($f:literal)*]
        ) => {{
            let source: &[u8] = $src;
            type __Span = $crate::span::Span<$off>;
            let src = __Span::input_prefix(source);
            macro_rules! __span {
                ($a:expr, $b:expr) => {
                    __Span::from_usize($a as usize, $b as usize)
                };
                ($a:expr, $b:expr,) => {
                    __span!($a, $b)
                };
            }
            let len = src.len();
            let mut state = <$parse_state>::new(len);

            let mut _active_stack: [(usize, usize); $maxn] = [(0, 0); $maxn];
            let mut _active_depth: usize = 0;
            let mut _cont_prefix_bytes = $crate::parse_block!(@choose $max_block, { () }, { [0usize; $maxn] });
            let mut pos: usize = 0;
            let _reparse_depth: usize = 0;
            let mut para_start: ::core::option::Option<usize> = ::core::option::Option::None;
            // The open `cont` run: where its scan starts, where its last line
            // ends, and the marker bytes of the frames it runs in.
            let mut cont_run: ::core::option::Option<(usize, usize, usize)> = ::core::option::Option::None;
            let mut cont_bytes: [u8; $maxn] = [0u8; $maxn];

            let paragraph_content_end = |start, end| {
                $crate::engine::text_parser::standalone::cont::block_content_end(
                    src, start, end, $crate::LineBreaks::new($eol, $crlf, &[]),
                )
            };

            macro_rules! close_para {
                ($end:expr) => {
                    if let ::core::option::Option::Some(s) = para_start.take() {
                        $crate::parse_text!(@push_paragraph
                            $max_block, state, $para, s, $end, paragraph_content_end, __span!(s, $end));
                    }
                };
            }

            macro_rules! flush_para_inline {
                ($end:expr) => {
                    if let ::core::option::Option::Some(s) = para_start {
                        let end = paragraph_content_end(s, $end);
                        if s < end {
                            scan_para_run(&mut state, src, s, end);
                        }
                    }
                };
            }

            // The scan of a paragraph run, out of line for the same reason as
            // `scan_cont_run`.
            #[inline(never)]
            fn scan_para_run(state: &mut $parse_state, src: &[u8], _ps: usize, _pe: usize) {
                let _reparse_depth: usize = 0;
                $crate::parse_inline!(@off $off,
                    state, src, _ps, _pe,
                    $tx, $merge_il, $esc, $sep, $tab, $eol, $maxn, true, crlf = $crlf,
                    max_inline = $max_inline, reparse = $reparse, depth = _reparse_depth ;
                    $($ilt)*
                );
            }

            // The scan of a `cont` run, out of line: the loop flushes a run
            // from several places, and one copy of the inline engine serves
            // them all.
            #[inline(never)]
            fn scan_cont_run(
                state: &mut $parse_state,
                src: &[u8],
                (_cs, _ce, _cd): (usize, usize, usize),
                cont_bytes: &[u8; $maxn],
            ) {
                let _reparse_depth: usize = 0;
                $crate::parse_inline!(@off $off,
                    state, src, _cs, _ce,
                    $tx, $merge_il, $esc, $sep, $tab, $eol, $maxn,
                    cont(cont_bytes, _cd), crlf = $crlf,
                    max_inline = $max_inline, reparse = $reparse, depth = _reparse_depth ; $($ilt)*
                );
            }
            macro_rules! flush_cont {
                () => {
                    if let ::core::option::Option::Some(_run) = cont_run.take() {
                        scan_cont_run(&mut state, src, _run, &cont_bytes);
                    }
                };
            }

            // Is `src[$from..$to]` `sep` and `tab` bytes alone?
            macro_rules! blank {
                ($from:expr, $to:expr) => {
                    ::core::iter::Iterator::all(&mut src[$from..$to].iter(), |&b| b == $sep || b == $tab)
                };
            }

            while pos < len {
                let current_byte = match src.get(pos) {
                    ::core::option::Option::Some(&b) => b,
                    ::core::option::Option::None => break,
                };

                // The line's `eol`, and where its content ends: before the
                // `\r` that comes right before that `eol` when `crlf` is set.
                let line_eol = if current_byte == $eol {
                    pos
                } else {
                    $crate::memchr::memchr($eol, &src[pos..]).map_or(len, |i| pos + i)
                };
                let current_line_end = if $crlf && line_eol < len && line_eol > pos && src[line_eol - 1] == b'\r' {
                    line_eol - 1
                } else {
                    line_eol
                };
                let next_line_start = if line_eol < len { line_eol + 1 } else { len };

                // A line of `sep` and `tab` bytes alone is as blank as an empty
                // one. Most lines begin with neither, which tells them apart at
                // once.
                if pos == current_line_end
                    || ((current_byte == $sep || current_byte == $tab)
                        && blank!(pos, current_line_end))
                {
                    flush_cont!();
                    flush_para_inline!(pos);
                    close_para!(pos);

                    let is_fence = if $maxn == 1 {
                        _active_depth > 0 && _active_stack[0].0 != 0
                    } else {
                        _active_depth > 0 && _active_stack.get(_active_depth - 1).map_or(false, |stack| stack.0 != 0)
                    };

                    if is_fence {
                        $crate::parse_block!(@blank_cont $max_block, _cont_prefix_bytes, _active_stack,
                            _active_depth, src, pos, current_line_end, $sep, $tab);
                    } else {
                        $crate::parse_text!(@close_stack _active_stack, _active_depth, _cont_prefix_bytes, state, src, pos,
                            max_block = $max_block, max_inline = $max_inline,
                            para = $para, reparse = $reparse, eol = $eol, crlf = $crlf,
                            sep = $sep, tab = $tab, maxn = $maxn ;
                            block_simple { $($sr)* } block { $($br)* });
                    }
                    pos = next_line_start;
                    continue;
                }

                // With no block open, a line whose first byte begins no block
                // or line rule goes on the paragraph run as the dispatch below
                // would leave it. A `sep` or `tab` byte may stand before a
                // marker, and takes the dispatch.
                if _active_depth == 0
                    && current_byte != $sep
                    && current_byte != $tab
                    && !$crate::parse_text!(@starts current_byte ;
                        sr=[$($sr)*] br=[$($br)*] ln=[$($ln)*])
                {
                    flush_cont!();
                    if para_start.is_none() {
                        para_start = ::core::option::Option::Some(pos);
                    }
                    pos = next_line_start;
                    continue;
                }

                let line_start = pos;
                let mut _counted_depth = 0usize;

                let mut line_consumed = false;
                let mut line_start_progress = true;
                let mut loop_continue_signal = false;
                // What the block stack made of the line: whether it opened a
                // block, and where the content starts.
                let mut block_hit: ::core::option::Option<(bool, usize)> = ::core::option::Option::None;

                while line_start_progress {
                    line_start_progress = false;
                    let _old_depth = _active_depth;

                    match $crate::parse_block!(
                        _active_stack, _active_depth, state, src, pos, current_line_end,
                        nl = next_line_start,
                        sep = $sep, tab = $tab, max_nest = $maxn,
                        max_block = $max_block, max_inline = $max_inline,
                        para = $para, reparse = $reparse, eol = $eol, crlf = $crlf,
                        cont_prefixes = [_cont_prefix_bytes, _counted_depth] ;
                        block_simple { $($sr)* } block { $($br)* }
                    ) {
                        ::core::option::Option::Some((opened, cs)) => {
                            if opened {
                                flush_para_inline!(pos);
                                close_para!(pos);
                            }
                            block_hit = ::core::option::Option::Some((opened, cs));
                            pos = cs;

                            if cs >= current_line_end {
                                pos = next_line_start;
                                loop_continue_signal = true;
                            }
                            line_consumed = true;
                            break;
                        }
                        ::core::option::Option::None => {}
                    }

                    if _active_depth != _old_depth {
                        line_start_progress = true;
                        continue;
                    }

                    match $crate::parse_line!(
                        state, src, pos, current_line_end, sep = $sep,
                        max_line = $max_line, para = $para ; $($ln)*
                    ) {
                        ::core::option::Option::Some(cs) => {
                            flush_para_inline!(pos);
                            close_para!(pos);
                            pos = cs;

                            if cs >= current_line_end {
                                pos = next_line_start;
                                loop_continue_signal = true;
                            }
                            line_consumed = true;
                            break;
                        }
                        ::core::option::Option::None => {}
                    }
                }

                if loop_continue_signal {
                    // Nothing of the line is inline content: a `cont` run ends.
                    flush_cont!();
                    continue;
                }

                // A line of `cont` frames alone — the content right after
                // their markers — goes on with the open `cont` run when it
                // opened none of them, and starts one otherwise. Content of
                // `sep` and `tab` bytes alone ends the run, as a blank line
                // ends a paragraph run.
                if let ::core::option::Option::Some((opened, cs)) = block_hit {
                    let mut _c = line_start;
                    let mut _k = 0usize;
                    while _k < _active_depth && _active_stack[_k].0 == 0 {
                        let _b = src[_active_stack[_k].1];
                        if _c < current_line_end && src[_c] == _b {
                            _c = if _c + 1 < current_line_end
                                && (src[_c + 1] == $sep || src[_c + 1] == $tab)
                            { _c + 2 } else { _c + 1 };
                        } else {
                            break;
                        }
                        _k += 1;
                    }
                    if _k == _active_depth && _active_depth > 0 && cs == _c {
                        if blank!(cs, current_line_end) {
                            flush_cont!();
                            pos = next_line_start;
                            continue;
                        }
                        match cont_run {
                            ::core::option::Option::Some((_s, _, _d)) if !opened && _d == _active_depth => {
                                cont_run = ::core::option::Option::Some((_s, current_line_end, _d));
                                pos = next_line_start;
                                continue;
                            }
                            _ => flush_cont!(),
                        }
                        // A next line without the outer marker closes the
                        // frames: the run is this line alone, and the line
                        // scan below reads it as the run scan would.
                        if next_line_start < len
                            && _active_stack
                                .first()
                                .is_some_and(|_f| src[next_line_start] == src[_f.1 as usize])
                        {
                            for _j in 0.._active_depth {
                                cont_bytes[_j] = src[_active_stack[_j].1 as usize];
                            }
                            cont_run = ::core::option::Option::Some((cs, current_line_end, _active_depth));
                            pos = next_line_start;
                            continue;
                        }
                    }
                }
                flush_cont!();

                if !line_consumed && _active_depth == 0 {
                    if para_start.is_none() {
                        para_start = ::core::option::Option::Some(pos);
                    }
                    pos = next_line_start;
                    continue;
                }

                let skip_inline = if $maxn == 1 {
                    _active_depth > 0 && _active_stack[0].0 != 0
                } else {
                    _active_depth > 0 && _active_stack.get(_active_depth - 1).map_or(false, |stack| stack.0 != 0)
                };

                if skip_inline {
                    pos = next_line_start;
                    continue;
                }

                if pos < current_line_end {
                    $crate::parse_text!(@choose $max_inline,
                        {
                            let _ = $crate::parse_inline!(@off $off,
                                state, src, pos, current_line_end,
                                $tx, $merge_il, $esc, $sep, $tab, $eol, $maxn, false,
                                max_inline = $max_inline, reparse = $reparse,
                                depth = _reparse_depth ; $($ilt)*
                            );
                        },
                        {
                            let state = &mut state;
                            let _ = $crate::parse_inline!(@off $off,
                                state, src, pos, current_line_end,
                                $tx, $merge_il, $esc, $sep, $tab, $eol, $maxn, false,
                                max_inline = $max_inline, reparse = $reparse,
                                depth = _reparse_depth ; $($ilt)*
                            );
                        }
                    );
                }
                pos = next_line_start;
            }

            flush_cont!();
            flush_para_inline!(len);
            close_para!(len);
            $crate::parse_text!(@close_stack _active_stack, _active_depth, _cont_prefix_bytes, state, src, len,
                max_block = $max_block, max_inline = $max_inline,
                para = $para, reparse = $reparse, eol = $eol, crlf = $crlf,
                sep = $sep, tab = $tab, maxn = $maxn ;
                block_simple { $($sr)* } block { $($br)* });

            state.into_content(source)
        }};


    (@hb_check $p:ident, $ts:expr, $src:ident ;
        [$hb_esc:literal, $sp:literal, $sp_min:literal => $hb_fld:ident]
    ) => {{
        let mut _le = $p;
        let mut _hb = false;
        if _le > $ts {
            if $src[_le - 1] == $hb_esc {
                _le -= 1;
                _hb = true;
            } else {
                let mut _n: u32 = 0;
                while _le > $ts && $src[_le - 1] == $sp { _n += 1; _le -= 1; }
                if _n >= $sp_min { _hb = true; }
            }
        }
        (_le, _hb)
    }};

    // Can a line beginning with the byte `$b` open a block or line rule?
    // Each rule reads its marker first; a `sep` or `tab` byte before a
    // marker is the caller's to rule out.
    (@starts $b:ident ; sr=[fence($pat:pat, min = $min:literal) => $f:ident $($rest:tt)*]
        br=$br:tt ln=$ln:tt) => {
        ::core::matches!($b, $pat) || $crate::parse_text!(@starts $b ; sr=[$($rest)*] br=$br ln=$ln)
    };
    (@starts $b:ident ; sr=[cont($byte:literal) => $f:ident $($rest:tt)*]
        br=$br:tt ln=$ln:tt) => {
        $b == $byte || $crate::parse_text!(@starts $b ; sr=[$($rest)*] br=$br ln=$ln)
    };
    (@starts $b:ident ; sr=[; $($rest:tt)*] br=$br:tt ln=$ln:tt) => {
        $crate::parse_text!(@starts $b ; sr=[$($rest)*] br=$br ln=$ln)
    };
    (@starts $b:ident ; sr=[, $($rest:tt)*] br=$br:tt ln=$ln:tt) => {
        $crate::parse_text!(@starts $b ; sr=[$($rest)*] br=$br ln=$ln)
    };
    (@starts $b:ident ; sr=[]
        br=[($pat:pat) |$v:ident|: $meta:expr => $f:ident $($rest:tt)*] ln=$ln:tt) => {
        ::core::matches!($b, $pat) || $crate::parse_text!(@starts $b ; sr=[] br=[$($rest)*] ln=$ln)
    };
    (@starts $b:ident ; sr=[]
        br=[num($dp:pat, end = $ep:pat) |$n:ident, $k:ident|: $meta:expr => $f:ident $($rest:tt)*]
        ln=$ln:tt) => {
        ::core::matches!($b, $dp) || $crate::parse_text!(@starts $b ; sr=[] br=[$($rest)*] ln=$ln)
    };
    (@starts $b:ident ; sr=[] br=[; $($rest:tt)*] ln=$ln:tt) => {
        $crate::parse_text!(@starts $b ; sr=[] br=[$($rest)*] ln=$ln)
    };
    (@starts $b:ident ; sr=[] br=[, $($rest:tt)*] ln=$ln:tt) => {
        $crate::parse_text!(@starts $b ; sr=[] br=[$($rest)*] ln=$ln)
    };
    (@starts $b:ident ; sr=[] br=[]
        ln=[line($byte:literal, max = $max:literal) |$n:ident|: $meta:expr => $f:ident $($rest:tt)*]) => {
        $b == $byte || $crate::parse_text!(@starts $b ; sr=[] br=[] ln=[$($rest)*])
    };
    (@starts $b:ident ; sr=[] br=[]
        ln=[line_simple($pat:pat, min = $min:literal) |$v:ident|: $meta:expr => $f:ident $($rest:tt)*]) => {
        ::core::matches!($b, $pat) || $crate::parse_text!(@starts $b ; sr=[] br=[] ln=[$($rest)*])
    };
    (@starts $b:ident ; sr=[] br=[] ln=[; $($rest:tt)*]) => {
        $crate::parse_text!(@starts $b ; sr=[] br=[] ln=[$($rest)*])
    };
    (@starts $b:ident ; sr=[] br=[] ln=[, $($rest:tt)*]) => {
        $crate::parse_text!(@starts $b ; sr=[] br=[] ln=[$($rest)*])
    };
    (@starts $b:ident ; sr=[] br=[] ln=[]) => {
        false
    };

    (@hb_check $p:ident, $ts:expr, $src:ident ; []) => {
        ($p, false)
    };

    (@hb_push $st:ident, $le:ident, $hb:ident ;
        [$hb_esc:literal, $sp:literal, $sp_min:literal => $hb_fld:ident]
    ) => {
        if $hb {
            $crate::pastey::paste! {
                $st.[<push_ $hb_fld>]($crate::span::Span::<$off>::from_usize($le, $le));
            }
        }
    };

    (@hb_push $st:ident, $le:ident, $hb:ident ; []) => {};

    // Emit only the branch the grammar's cap needs.
    (@choose [], $normal:block, $limited:block) => {
        $normal
    };
    (@choose [$n:literal], $normal:block, $limited:block) => {
        $limited
    };

    (@dispatch $st:ident, $field:ident, $span:expr, $floor:expr, true) => {
        $crate::pastey::paste! { $st.[<push_merge_ $field>]($span, $floor); }
    };
    (@dispatch $st:ident, $field:ident, $span:expr, $floor:expr, false) => {
        $crate::pastey::paste! { $st.[<push_ $field>]($span); }
    };

    (@push_paragraph [], $state:ident, $field:ident, $start:expr, $end:expr, $content_end:ident, $span:expr) => {
        $crate::pastey::paste! {
            $state.[<push_ $field>]($span);
        }
    };
    (@push_paragraph [$limit:literal], $state:ident, $field:ident, $start:expr, $end:expr, $content_end:ident, $span:expr) => {
        if ($content_end($start, $end) - $start) as u64 <= $limit {
            $crate::parse_text!(@push_paragraph [], $state, $field, $start, $end, $content_end, $span);
        }
    };

    // Close every still-open block frame at end of input (or, gated by the
    // caller, on a blank line), top → down. Each frame's span is dispatched to
    // the field of the rule that opened it by `parse_block!`'s `@close_frame`
    // arm.
    (@close_stack $stack:ident, $depth:ident, $prefixes:ident, $st:ident, $src:ident, $pos:expr,
        max_block = $max_block:tt, max_inline = $max_inline:tt,
        para = $para:ident, reparse = $reparse:tt, eol = $eol:literal, crlf = $crlf:ident,
        sep = $sep:literal, tab = $tab:literal, maxn = $maxn:literal ;
        block_simple { $($sr:tt)* } block { $($br:tt)* }
    ) => {
        while $depth > 0 {
            $depth -= 1;
            $crate::parse_block!(@close_frame
                $st, $src, $pos, $pos, $stack, $depth,
                ($max_block, $para, $reparse, $eol, $crlf, $sep, $tab, $maxn, [$prefixes]) ;
                $($sr)*);
        }
    };
}
