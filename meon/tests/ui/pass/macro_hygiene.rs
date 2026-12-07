#![allow(dead_code)]
#![no_implicit_prelude]

extern crate core;
extern crate meon;
extern crate std;

use meon::define_parser;

mod parsers {
    use super::define_parser;

    mod meon {}

    pub struct ParseState {
        pub level: u8,
    }

    pub struct S {
        pub num: u32,
    }

    struct Vec;
    struct Option;
    struct Some;
    struct None;
    struct Ok;
    struct Err;

    #[allow(unused_macros)]
    macro_rules! matches {
        ($($tokens:tt)*) => {
            compile_error!("called the module's matches! macro")
        };
    }

    #[allow(non_snake_case)]
    fn __meon_reparse_Mini() -> u8 {
        1
    }

    const FENCE: u8 = b'~';

    define_parser! {
        Mini {
            sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
            limits { offset = u16; max_inline_span = 2; max_line_span = 8; max_block_span = 3; }
            inline {
                on_trigger(b'`', b'*') {
                    symmetric b'`' { parse_inside = false; 1 => codes [10], }
                    symmetric b'*' { parse_inside = true; 1 => emphasis [10], }
                }
                fallback => texts [10];
            }
            lines {
                line(b'#', max = 6) |n|: ParseState {
                    level: n + __meon_reparse_Mini(),
                } => headings [10];
            }
            blocks {
                block_simple { fence(FENCE, min = 3) => fences [10]; }
                block {
                    num(b'0'..=b'9', end = b'.') |n, _k|:
                        S { num: n } => items [10];
                }
                fallback => paragraphs [10];
            }
        }
    }

    define_parser! {
        Plain {
            sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
            inline { fallback => texts [10]; }
            blocks { fallback => paragraphs [10]; }
        }
    }
}

fn main() {
    use core::iter::Iterator;
    use core::option::Option::Some;
    use parsers::{MiniParser, PlainParser};
    use std::{assert, assert_eq};

    let src = b"# title\n~~~\n*x*\n~~~\n1. one\n";
    let parsed = MiniParser::parse(src).unwrap();
    assert_eq!(parsed.headings[0].0.level, 2);
    assert_eq!(parsed.headings_clean().next(), Some(&b"title"[..]));
    assert!(parsed.fences.is_empty());
    assert_eq!(parsed.emphasis_clean().next(), Some(&b"x"[..]));
    assert_eq!(parsed.items[0].0.num, 1);
    assert_eq!(parsed.items_raw().next(), Some(&b"1. one"[..]));
    assert_eq!(
        MiniParser::find_headings(src)
            .unwrap()
            .next()
            .unwrap()
            .0
            .level,
        2
    );

    let ctx = MiniParser::context(src).unwrap();
    assert_eq!(
        MiniParser::find_context_headings(src, &ctx)
            .unwrap()
            .count(),
        1
    );
    assert_eq!(
        MiniParser::find_context_emphasis(src, &ctx)
            .unwrap()
            .count(),
        1
    );
    assert_eq!(PlainParser::parse_unchecked(b"plain").texts.len(), 1);
}
