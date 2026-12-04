use meon::define_parser;
use meon::span::Span;

mod u8_grammar {
    use super::*;

    pub struct Heading {
        pub level: u8,
    }

    define_parser!(U8 {
        sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
        limits {
            offset = u8;
            max_nest = 2;
        }
        inline {
            on_trigger(b'*', b'`') {
                symmetric b'*' {
                    parse_inside = true;
                    1 => italics [10];
                }
                symmetric b'`' {
                    parse_inside = false;
                    1 => codes [10];
                }
            }
            fallback => texts [10];
        }
        lines {
            line(b'#', max = 6) |n|: Heading { level: n } => headings [10];
        }
        blocks { fallback => paragraphs [10]; }
    });

    #[test]
    fn parse_truncates_at_u8_max() {
        let src = vec![b'a'; 256];
        let c = U8Parser::parse(&src).unwrap();
        assert_eq!(c.texts.len(), 1);
        assert_eq!(c.texts[0].end, 255u8);
    }

    #[test]
    fn find_returns_u8_spans() {
        let src = b"*a*";
        let spans: Vec<Span<u8>> = U8Parser::find_italics(src).unwrap().collect();
        assert_eq!(spans, vec![Span::<u8>::from_parts(1, 2)]);
    }

    #[test]
    fn context_finders_return_u8_spans() {
        let src = b"*a*";
        let ctx = U8Parser::context(src).unwrap();
        let spans: Vec<Span<u8>> = U8Parser::find_context_italics(src, &ctx).unwrap().collect();
        assert_eq!(spans, vec![Span::<u8>::from_parts(1, 2)]);
    }

    #[test]
    fn unchecked_parse_truncates_too() {
        let src = vec![b'a'; 256];
        let c = U8Parser::parse_unchecked(&src);
        assert_eq!(c.texts[0].end, 255u8);
    }

    #[test]
    fn line_end_search_stops_at_offset_boundary() {
        let mut src = vec![b'x'; 256];
        src[..2].copy_from_slice(b"# ");
        src.push(b'\n');

        let c = U8Parser::parse(&src).unwrap();
        let expected = Span::<u8>::from_parts(2, u8::MAX);
        assert_eq!(c.source, src.as_slice());
        assert_eq!(c.headings.len(), 1);
        assert_eq!(c.headings[0].0.level, 1);
        assert_eq!(c.headings[0].1, expected);

        let ctx = U8Parser::context(&src).unwrap();
        let headings: Vec<_> = U8Parser::find_context_headings(&src, &ctx)
            .unwrap()
            .map(|(_, span)| span)
            .collect();
        assert_eq!(headings, [expected]);
    }

    #[test]
    fn finders_and_context_ignore_delimiters_past_offset_boundary() {
        let mut src = b"*a*".to_vec();
        src.resize(250, b'x');
        src.extend_from_slice(b"`*x* ` *outside* `outside`");

        let c = U8Parser::parse(&src).unwrap();
        let expected = [
            Span::<u8>::from_parts(1, 2),
            Span::<u8>::from_parts(252, 253),
        ];
        assert_eq!(c.italics, expected);
        assert!(c.codes.is_empty());

        let ctx = U8Parser::context(&src).unwrap();
        assert!(ctx.spans().is_empty());
        assert_eq!(U8Parser::find_codes(&src).unwrap().next(), None);
        assert_eq!(
            U8Parser::find_italics(&src).unwrap().collect::<Vec<_>>(),
            expected
        );
        assert_eq!(
            U8Parser::find_context_italics(&src, &ctx)
                .unwrap()
                .collect::<Vec<_>>(),
            expected,
        );
    }
}

mod u8_limit {
    use super::*;

    define_parser!(U8Limit {
        sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
        limits {
            offset = u8;
            max_input_bytes = 10;
        }
        inline { fallback => texts [10]; }
        blocks { fallback => paragraphs [10]; }
    });

    #[test]
    fn limit_is_checked_before_truncation() {
        let err = U8LimitParser::parse(b"01234567890").err().unwrap();
        assert_eq!(err.len, 11);
        assert_eq!(err.max, 10u8);
    }

    #[test]
    fn at_the_limit_is_ok() {
        assert!(U8LimitParser::parse(b"0123456789").is_ok());
    }
}

mod u8_zero {
    use super::*;

    define_parser!(U8Zero {
        sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
        limits {
            offset = u8;
            max_input_bytes = 0;
        }
        inline { fallback => texts [10]; }
        blocks { fallback => paragraphs [10]; }
    });

    #[test]
    fn zero_is_the_type_maximum() {
        let err = U8ZeroParser::parse(&vec![b'a'; 256]).err().unwrap();
        assert_eq!(err.max, u8::MAX);
    }
}

mod u16_grammar {
    use super::*;

    pub struct Marker {
        pub byte: u8,
    }

    define_parser!(U16 {
        sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
        limits {
            offset = u16;
            max_inline_span = 2;
            max_line_span = 3;
            max_block_span = 4;
        }
        inline {
            on_trigger(b'*') {
                symmetric b'*' { parse_inside = true; 1 => italics [10]; }
            }
            fallback => texts [10];
        }
        lines {
            line_simple(b'_', min = 3) |b|: Marker { byte: b } => rules [10];
        }
        blocks {
            block_simple { cont(b'>') => quotes [10]; }
            fallback => paragraphs [10];
        }
    });

    #[test]
    fn parse_truncates_at_u16_max() {
        let src = vec![b'a'; 65_536];
        let c = U16Parser::parse(&src).unwrap();
        assert_eq!(c.texts[0].end, u16::MAX);
    }

    #[test]
    fn capped_finders_return_u16_spans() {
        let src = b"*ab* *abc*\n___\n____\n> x\n> long";
        let ctx = U16Parser::context(src).unwrap();
        let expected = [Span::<u16>::from_parts(1, 3)];
        assert_eq!(
            U16Parser::find_italics(src).unwrap().collect::<Vec<_>>(),
            expected,
        );
        assert_eq!(
            U16Parser::find_context_italics(src, &ctx)
                .unwrap()
                .collect::<Vec<_>>(),
            expected,
        );

        let rules: Vec<(Marker, Span<u16>)> = U16Parser::find_rules(src).unwrap().collect();
        assert_eq!(rules.len(), 2);
        assert!(rules.iter().all(|(m, _)| m.byte == b'_'));
        assert_eq!(rules[0].1, Span::<u16>::from_parts(11, 14));
        assert_eq!(rules[1].1, Span::<u16>::from_parts(15, 19));
        assert_eq!(U16Parser::find_context_rules(src, &ctx).unwrap().count(), 2);
        assert_eq!(U16Parser::parse(src).unwrap().rules.len(), 2);

        assert_eq!(
            U16Parser::find_quotes(b"> xxxx\n\n> xxxxx")
                .unwrap()
                .collect::<Vec<_>>(),
            [Span::<u16>::from_parts(0, 7)],
        );
    }
}

mod u64_grammar {
    use super::*;

    define_parser!(U64 {
        sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
        limits { offset = u64; }
        inline {
            on_trigger(b'`') {
                symmetric b'`' { parse_inside = false; 1 => codes [10]; }
            }
            fallback => texts [10];
        }
        blocks { fallback => paragraphs [10]; }
    });

    #[test]
    fn spans_use_u64() {
        let spans: Vec<Span<u64>> = U64Parser::find_codes(b"`a`").unwrap().collect();
        assert_eq!(spans, vec![Span::<u64>::from_parts(1, 2)]);
    }
}

mod u64_limits {
    use super::*;

    define_parser!(U64Limits {
        sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
        limits {
            offset = u64;
            max_inline_span = 5_000_000_000;
            max_input_bytes = 5_000_000_000;
        }
        inline { fallback => texts [10]; }
        blocks { fallback => paragraphs [10]; }
    });
}
