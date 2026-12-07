use meon::span::Span;

fn txt(src: &[u8], span: Span) -> &str {
    std::str::from_utf8(&src[span.start as usize..span.end as usize]).unwrap()
}

mod limited {
    use super::txt;
    use meon::define_parser;
    use meon::span::Span;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Heading {
        pub level: u8,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Bullet {
        pub kind: u8,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Link {
        pub is_image: bool,
        pub text: Span,
        pub url: Span,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Pair {
        pub key: Span,
        pub value: Span,
    }

    define_parser!(Limited {
        sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\', crlf = true;
        limits {
            max_nest = 4;
            max_inline_span = 3;
            max_line_span = 2;
            max_block_span = 3;
        }
        inline {
            on_trigger(b'*', b'`', b'[', b'"', b':', b'{', b'}') {
                symmetric b'*' { parse_inside = true; 1 => italics [40], }
                symmetric b'`' { parse_inside = false; 1 => codes [40], }
                symmetric b'"' { parse_inside = false; 1 => strs [40], }
                chained: Link {
                    | b'[', b']' | { parse_inside = false; balanced = false; } => text,
                    | b'(', b')' | { parse_inside = false; balanced = false; } => url,
                    prefix | b'!' | => is_image,
                } => links [40]
                asymmetric b'{', b'}' { balanced = true; parse_inside = true; 1 => objects [40], }
                key_value: Pair {
                    eq = b':'; allow_sep = true; end = b',';
                    key => key, value => value,
                } => pairs [40]
            }
            fallback => texts [10];
        }
        lines {
            line(b'#', max = 6) |n|: Heading { level: n } => headings [10];
        }
        blocks {
            block_simple {
                fence(b'`', min = 3) => fenced_codes [10];
                cont(b'>') => blockquotes [10];
                cont(b'|') => pipes [10];
            }
            block {
                (b'-') |b|: Bullet { kind: b } => bullets [10];
            }
            fallback => paragraphs [10];
        }
    });

    #[test]
    fn inline_transparent_over_limit_keeps_text() {
        let src = b"*abcd*";
        let c = LimitedParser::parse_unchecked(src);
        assert!(c.italics.is_empty());
        assert_eq!(c.texts.len(), 1);
        assert_eq!(txt(src, c.texts[0]), "*abcd*");
    }

    #[test]
    fn inline_transparent_under_limit_is_kept() {
        let src = b"*ab*";
        let c = LimitedParser::parse_unchecked(src);
        assert_eq!(c.italics.len(), 1);
        assert_eq!(txt(src, c.italics[0]), "ab");
        assert!(c.texts.is_empty());
    }

    #[test]
    fn opaque_over_limit_reparses_inside() {
        let src = b"`*ab*`";
        let c = LimitedParser::parse_unchecked(src);
        assert!(c.codes.is_empty());
        assert_eq!(c.italics.len(), 1);
        assert_eq!(txt(src, c.italics[0]), "ab");
    }

    #[test]
    fn opaque_under_limit_is_opaque() {
        let src = b"`*a*`";
        let c = LimitedParser::parse_unchecked(src);
        assert_eq!(c.codes.len(), 1);
        assert!(c.italics.is_empty());
    }

    #[test]
    fn chained_over_limit_drops_link_and_keeps_text() {
        let src = b"[a](url)";
        let c = LimitedParser::parse_unchecked(src);
        assert!(c.links.is_empty());
        let all: String = c.texts.iter().map(|s| txt(src, *s)).collect();
        assert_eq!(all, "[a](url)");
    }

    #[test]
    fn key_value_over_limit_drops_pair() {
        let src = b"\"a\":1";
        let c = LimitedParser::parse_unchecked(src);
        assert!(c.pairs.is_empty());
        assert_eq!(c.strs.len(), 1);
        assert_eq!(txt(src, c.strs[0]), "a");
    }

    #[test]
    fn key_value_cap_excludes_the_pair_delimiters_and_trimmed_spaces() {
        for (src, count) in [
            (b"ab   :    c,".as_slice(), 1),
            (b"ab   :    c".as_slice(), 1),
            (b"ab   :    cd,".as_slice(), 0),
        ] {
            let parsed = LimitedParser::parse_unchecked(src);
            let found: Vec<_> = LimitedParser::find_pairs_unchecked(src).collect();
            assert_eq!(parsed.pairs.len(), count, "{src:?}");
            assert_eq!(found.len(), count, "{src:?}");
            for (parsed, found) in parsed.pairs.iter().zip(found) {
                assert_eq!((parsed.key, parsed.value), (found.key, found.value));
            }
        }
    }

    #[test]
    fn key_value_cap_applies_when_the_container_ends_the_pair() {
        let src = b"{ab  :   c}";
        let parsed = LimitedParser::parse_unchecked(src);
        assert_eq!(parsed.pairs.len(), 1);
        assert_eq!(txt(src, parsed.pairs[0].key), "ab");
        assert_eq!(txt(src, parsed.pairs[0].value), "c");
        assert!(
            LimitedParser::parse_unchecked(b"{ab  :   cd}")
                .pairs
                .is_empty()
        );
    }

    #[test]
    fn paragraph_cap_excludes_its_terminating_line_ending() {
        for (src, kept) in [
            (b"abc\n".as_slice(), true),
            (b"abc\r\n\r\n".as_slice(), true),
            (b"ab\nc\n".as_slice(), false),
            (b"abcd".as_slice(), false),
        ] {
            let parsed = LimitedParser::parse_unchecked(src);
            assert_eq!(!parsed.paragraphs.is_empty(), kept, "{src:?}");
            assert!(!parsed.texts.is_empty());
        }
    }

    #[test]
    fn line_over_limit_goes_to_block_fallback() {
        let src = b"# abc";
        let c = LimitedParser::parse_unchecked(src);
        assert!(c.headings.is_empty());
        assert_eq!(c.paragraphs.len(), 1);
        assert_eq!(txt(src, c.paragraphs[0]), "abc");
        assert_eq!(c.texts.len(), 1);
        assert_eq!(txt(src, c.texts[0]), "abc");
    }

    #[test]
    fn block_item_over_limit_goes_to_block_fallback() {
        let src = b"- item";
        let c = LimitedParser::parse_unchecked(src);
        assert!(c.bullets.is_empty());
        assert_eq!(c.paragraphs.len(), 1);
        assert_eq!(txt(src, c.paragraphs[0]), "item");
        assert_eq!(txt(src, c.texts[0]), "item");
    }

    #[test]
    fn cont_over_limit_goes_to_block_fallback() {
        let src = b"> quote\n";
        let c = LimitedParser::parse_unchecked(src);
        assert!(c.blockquotes.is_empty());
        assert_eq!(c.paragraphs.len(), 1);
        assert_eq!(txt(src, c.paragraphs[0]), "> quote\n");
        assert_eq!(txt(src, c.texts[0]), "quote");
    }

    #[test]
    fn continuation_cap_excludes_prefixes_and_terminating_crlf() {
        let src = b"> > a\r\n> > b\r\n\r\n> ccc\r\n\r\n> dddd";
        let parsed = LimitedParser::parse_unchecked(src);
        let ctx = LimitedParser::context_unchecked(src);
        let plain: Vec<_> = LimitedParser::find_blockquotes_unchecked(src).collect();
        let in_context: Vec<_> =
            LimitedParser::find_context_blockquotes_unchecked(src, &ctx).collect();
        assert_eq!(plain.as_slice(), parsed.blockquotes.as_slice());
        assert_eq!(in_context, plain);
        assert_eq!(
            plain.iter().map(|&s| txt(src, s)).collect::<Vec<_>>(),
            ["> ccc\r\n"],
        );

        let nested = b"> > a\n> > b\n";
        let parsed = LimitedParser::parse_unchecked(nested);
        assert_eq!(
            LimitedParser::find_blockquotes_unchecked(nested)
                .collect::<Vec<_>>()
                .as_slice(),
            parsed.blockquotes.as_slice(),
        );
        assert_eq!(parsed.blockquotes.len(), 1);
        assert_eq!(txt(nested, parsed.blockquotes[0]), "> a\n> > b\n");
    }

    #[test]
    fn continuation_cap_survives_depth_changes() {
        for (src, quotes, fallback) in [
            (b"> >\n>x".as_slice(), &[">\n", "> >\n>x"][..], &[][..]),
            (
                b"> >\n> ab\n> > z\n",
                &[">\n", "> z\n"],
                &["> >\n> ab\n> > z\n"],
            ),
        ] {
            let parsed = LimitedParser::parse_unchecked(src);
            let ctx = LimitedParser::context_unchecked(src);
            let found: Vec<_> = LimitedParser::find_blockquotes_unchecked(src).collect();
            let in_context: Vec<_> =
                LimitedParser::find_context_blockquotes_unchecked(src, &ctx).collect();
            assert_eq!(found.as_slice(), parsed.blockquotes.as_slice());
            assert_eq!(in_context, found);
            assert_eq!(
                found.iter().map(|&s| txt(src, s)).collect::<Vec<_>>(),
                quotes
            );
            assert_eq!(
                parsed
                    .paragraphs
                    .iter()
                    .map(|&s| txt(src, s))
                    .collect::<Vec<_>>(),
                fallback,
            );
        }

        let src = b"> |xy\r\n>\t|z\r\n> ccc";
        let parsed = LimitedParser::parse_unchecked(src);
        assert!(parsed.blockquotes.is_empty());
        assert!(parsed.pipes.is_empty());
        assert_eq!(
            parsed
                .paragraphs
                .iter()
                .map(|&s| txt(src, s))
                .collect::<Vec<_>>(),
            ["|xy\r\n>\t|z\r\n", "> |xy\r\n>\t|z\r\n> ccc"],
        );

        let src = b"> |a\r\n>\t|\r\n> ccc";
        let parsed = LimitedParser::parse_unchecked(src);
        assert!(parsed.blockquotes.is_empty());
        assert_eq!(
            parsed
                .pipes
                .iter()
                .map(|&s| txt(src, s))
                .collect::<Vec<_>>(),
            ["|a\r\n>\t|\r\n"],
        );
    }

    #[test]
    fn continuation_cap_skips_partial_prefix_on_blank_fence_lines() {
        define_parser!(SpaceCont {
            sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
            limits { max_nest = 3; max_block_span = 8; }
            inline { fallback => texts [10]; }
            blocks {
                block_simple {
                    cont(b' ') => spaces [10];
                    cont(b'|') => pipes [10];
                    fence(b'~', min = 3) => fences [10];
                }
                fallback => paragraphs [10];
            }
        });

        let src = b" | ~~~\n  \n  ";
        let parsed = SpaceContParser::parse_unchecked(src);
        assert_eq!(parsed.spaces, [Span::new(0, 12)]);
        assert_eq!(parsed.pipes, [Span::new(1, 12)]);
    }

    #[test]
    fn fence_cap_counts_only_body_bytes() {
        for (src, kept) in [
            (b"```` language\nab\n`````   \t\n".as_slice(), true),
            (b"``` language\r\na\r\n```\r\n".as_slice(), true),
            (b"```\nab\r\n```".as_slice(), false),
            (b"``` language\nabc".as_slice(), true),
            (b"``` language\n`ab`".as_slice(), false),
            (b"``` language".as_slice(), true),
        ] {
            let parsed = LimitedParser::parse_unchecked(src);
            let found: Vec<_> = LimitedParser::find_fenced_codes_unchecked(src).collect();
            let ctx = LimitedParser::context_unchecked(src);
            assert_eq!(parsed.fenced_codes.len(), usize::from(kept), "{src:?}");
            assert_eq!(found.as_slice(), parsed.fenced_codes.as_slice(), "{src:?}");
            if kept {
                assert_eq!(ctx.spans().len(), 1, "{src:?}");
            }
        }
        let src = b"```\n`ab`";
        let context = LimitedParser::context_unchecked(src);
        assert_eq!(context.spans(), &[Span::new(4, 8)]);
    }

    #[test]
    fn nested_fence_cap_skips_continuation_prefixes() {
        for src in [
            b"> ``` language\n> ab\n> ```".as_slice(),
            b"> ``` language\r\n> a\r\n> ```".as_slice(),
            b"> ``` language\n> ab\noutside".as_slice(),
            b"> ``` language\n> abc".as_slice(),
        ] {
            assert_eq!(
                LimitedParser::parse_unchecked(src).fenced_codes.len(),
                1,
                "{src:?}"
            );
            assert_eq!(
                LimitedParser::context_unchecked(src).spans().len(),
                1,
                "{src:?}"
            );
        }
        let src = b"> ```\n> `ab`\noutside";
        let parsed = LimitedParser::parse_unchecked(src);
        assert!(parsed.fenced_codes.is_empty());
        assert_eq!(txt(src, parsed.codes[0]), "ab");
        assert_eq!(
            LimitedParser::context_unchecked(src).spans(),
            &[Span::new(8, 12)],
        );
    }

    #[test]
    fn fence_over_limit_reparses_content() {
        let src = b"```\ncode\n```\n";
        let c = LimitedParser::parse_unchecked(src);
        assert!(c.fenced_codes.is_empty());
        assert_eq!(c.paragraphs.len(), 1);
        assert_eq!(c.texts.len(), 1);
        assert_eq!(txt(src, c.texts[0]), "code");
    }

    #[test]
    fn standalone_finders_honor_limits() {
        assert!(
            LimitedParser::find_italics_unchecked(b"*abcd*")
                .next()
                .is_none()
        );
        assert_eq!(LimitedParser::find_italics_unchecked(b"*ab*").count(), 1);
        assert!(
            LimitedParser::find_headings_unchecked(b"# abc")
                .next()
                .is_none()
        );
        assert!(
            LimitedParser::find_bullets_unchecked(b"- item")
                .next()
                .is_none()
        );
        assert!(
            LimitedParser::find_fenced_codes_unchecked(b"```\ncode\n```\n")
                .next()
                .is_none()
        );
    }

    #[test]
    fn fence_inside_cont_skips_markers() {
        let src = b"> ```\n> *ab*\n> ```\n";
        let c = LimitedParser::parse_unchecked(src);
        assert_eq!(c.italics.len(), 1);
        let all: String = c.texts.iter().map(|s| txt(src, *s)).collect();
        assert_eq!(all, "");
    }

    #[test]
    fn fence_content_splits_at_blank_lines() {
        let src = b"```\na\n\nb\n```\n";
        let c = LimitedParser::parse_unchecked(src);
        let all: Vec<&str> = c.texts.iter().map(|s| txt(src, *s)).collect();
        assert_eq!(all, vec!["a", "b"]);
    }

    #[test]
    fn inline_cap_skips_prefixes_in_a_continuation_run() {
        let src = b"> *a\n> b*";
        let parsed = LimitedParser::parse_unchecked(src);
        let ctx = LimitedParser::context_unchecked(src);
        assert_eq!(parsed.italics.as_slice(), &[Span::new(3, 8)]);
        assert_eq!(
            LimitedParser::find_context_italics_unchecked(src, &ctx).collect::<Vec<_>>(),
            [Span::new(3, 8)],
        );

        let src = b"> `a\n> b`";
        let parsed = LimitedParser::parse_unchecked(src);
        let ctx = LimitedParser::context_unchecked(src);
        assert_eq!(parsed.codes.as_slice(), &[Span::new(3, 8)]);
        assert_eq!(ctx.spans(), &[Span::new(2, 9)]);
    }

    #[test]
    fn context_removes_over_limit_opaque_region() {
        let src = b"`*ab*`";
        let ctx = LimitedParser::context_unchecked(src);
        assert_eq!(
            LimitedParser::find_context_italics_unchecked(src, &ctx).count(),
            1
        );
    }

    #[test]
    fn context_rescans_over_limit_region() {
        let src = b"\"a `*b*` c\"";
        let ctx = LimitedParser::context_unchecked(src);
        assert_eq!(
            LimitedParser::find_context_italics_unchecked(src, &ctx).count(),
            0
        );
    }
    #[test]
    fn context_reparses_over_limit_fence() {
        let src = b"```\n*a*\n```\n";
        let ctx = LimitedParser::context_unchecked(src);
        assert_eq!(
            LimitedParser::find_context_italics_unchecked(src, &ctx).count(),
            1
        );
    }

    #[test]
    fn context_keeps_under_limit_opaque_region() {
        let src = b"`*a*`";
        let ctx = LimitedParser::context_unchecked(src);
        assert_eq!(
            LimitedParser::find_context_italics_unchecked(src, &ctx).count(),
            0
        );
    }
}

mod zero {
    use meon::define_parser;

    define_parser!(Zero {
        sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
        limits { max_nest = 2; max_inline_span = 0; }
        inline {
            on_trigger(b'*') {
                symmetric b'*' {
                    parse_inside = true;
                    1 => italics [10], 2 => bolds [10],
                }
            }
            fallback => texts [10];
        }
        blocks { fallback => paragraphs [10]; }
    });

    #[test]
    fn zero_limit_is_absent() {
        let src = b"*abcd*";
        let c = ZeroParser::parse_unchecked(src);
        assert_eq!(c.italics.len(), 1);
    }

    #[test]
    fn max_nest_in_limits_is_used() {
        let src = b"*a **b** c*";
        let c = ZeroParser::parse_unchecked(src);
        assert_eq!(c.italics.len(), 1);
        assert_eq!(c.bolds.len(), 1);
    }
}

mod input {
    use meon::InputBytesTooLarge;
    use meon::define_parser;

    define_parser!(Input {
        sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
        limits { max_input_bytes = 8; }
        inline {
            on_trigger(b'*', b'`') {
                symmetric b'*' { parse_inside = true; 1 => italics [10]; }
                symmetric b'`' { parse_inside = false; 1 => codes [10]; }
            }
            fallback => texts [10];
        }
        blocks { fallback => paragraphs [10]; }
    });

    #[test]
    fn parse_accepts_at_the_limit() {
        assert!(InputParser::parse(b"12345678").is_ok());
    }

    #[test]
    fn parse_rejects_over_the_limit() {
        assert_eq!(
            InputParser::parse(b"123456789").err().unwrap(),
            InputBytesTooLarge { len: 9, max: 8 }
        );
    }

    #[test]
    fn unchecked_parse_ignores_the_limit() {
        assert_eq!(InputParser::parse_unchecked(b"123456789").texts.len(), 1);
    }

    #[test]
    fn finders_check_the_limit() {
        assert!(InputParser::find_codes(b"123456789").is_err());
        assert_eq!(InputParser::find_codes(b"`a`").unwrap().count(), 1);
        assert_eq!(InputParser::find_codes_unchecked(b"123456789").count(), 0);
    }

    #[test]
    fn context_checks_the_limit() {
        assert!(InputParser::context(b"123456789").is_err());
        let ctx = InputParser::context(b"`a`").unwrap();
        assert_eq!(ctx.spans().len(), 1);
        assert_eq!(
            InputParser::context_unchecked(b"123456789").spans().len(),
            0
        );
    }

    #[test]
    fn context_finders_check_the_limit() {
        assert!(
            InputParser::find_context_italics(
                b"123456789",
                &InputParser::context_unchecked(b"123456789")
            )
            .is_err()
        );
        let src = b"*a*";
        let ctx = InputParser::context_unchecked(src);
        assert_eq!(
            InputParser::find_context_italics(src, &ctx)
                .unwrap()
                .count(),
            1
        );
        assert_eq!(
            InputParser::find_context_italics_unchecked(b"123456789", &ctx).count(),
            0
        );
    }

    #[test]
    fn error_display_names_both_lengths() {
        let err = InputParser::parse(b"123456789").err().unwrap();
        assert_eq!(
            err.to_string(),
            "input is 9 bytes, exceeding the grammar limit of 8 bytes"
        );
    }
}

mod unlimited {
    use meon::define_parser;

    define_parser!(Unlimited {
        sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
        limits { max_input_bytes = _; }
        inline {
            on_trigger(b'`') {
                symmetric b'`' { parse_inside = false; 1 => codes [10]; }
            }
            fallback => texts [10];
        }
        blocks { fallback => paragraphs [10]; }
    });

    #[test]
    fn underscore_means_no_check() {
        assert_eq!(UnlimitedParser::parse(b"123456789").unwrap().texts.len(), 1);
        assert!(UnlimitedParser::find_codes(b"123456789").is_ok());
        assert!(UnlimitedParser::context(b"123456789").is_ok());
    }
}

mod chained_limit {
    use super::*;
    use meon::define_parser;

    #[derive(Debug, PartialEq, Eq)]
    pub struct Link {
        pub image: bool,
        pub text: Span,
        pub url: Span,
    }

    macro_rules! grammar {
        ($name:ident, $parse_inside:ident, $prefix:literal) => {
            define_parser!($name {
                sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
                limits { max_inline_span = 2; max_nest = 4; }
                inline {
                    on_trigger(b'[', b']', b'(', b')', b'*') {
                        symmetric b'*' { parse_inside = true; 1 => emphasis [16]; }
                        chained: Link {
                            | b'[', b']' | { parse_inside = $parse_inside; balanced = false; } => text,
                            | b'(', b')' | { parse_inside = false; balanced = false; } => url,
                            prefix | $prefix | => image,
                        } => links [16]
                    }
                    fallback => texts [16];
                }
                blocks {
                    block_simple { cont(b'!') => quotes [16]; }
                    fallback => paragraphs [16];
                }
            });
        };
    }

    mod opaque {
        use super::*;
        grammar!(OpaqueChain, false, b'!');

        #[test]
        fn full_parse_finder_and_context_use_the_content_length() {
            for (src, expected, region) in [
                (b"[a](b)".as_slice(), Some(false), Some(Span::new(0, 6))),
                (b"[aa](b)", None, None),
                (b"[]()", Some(false), Some(Span::new(0, 4))),
                (b"[ab]()", Some(false), Some(Span::new(0, 6))),
                (b"[](ab)", Some(false), Some(Span::new(0, 6))),
                (b"[](abc)", None, None),
                (b"x ![a](b)", Some(true), Some(Span::new(3, 9))),
                (b"x ![aa](b)", None, None),
                (br"\![a](b)", Some(false), Some(Span::new(2, 8))),
                (br"\\![a](b)", Some(true), Some(Span::new(3, 9))),
                (br"[\]]()", Some(false), Some(Span::new(0, 6))),
                (br"[a\]]()", None, None),
                (b"[[a](b)", Some(false), Some(Span::new(1, 7))),
            ] {
                let full = OpaqueChainParser::parse(src).unwrap();
                let found: Vec<_> = OpaqueChainParser::find_links(src).unwrap().collect();
                let ctx = OpaqueChainParser::context(src).unwrap();
                assert_eq!(full.links, found, "{src:?}");
                assert_eq!(
                    found.iter().map(|link| link.image).collect::<Vec<_>>(),
                    expected.as_slice(),
                    "{src:?}"
                );
                assert_eq!(ctx.spans(), region.as_slice(), "{src:?}");
            }
        }

        #[test]
        fn a_continuation_marker_stays_outside_the_link() {
            let src = b"! x\n![a](b)";
            let full = OpaqueChainParser::parse(src).unwrap();
            assert_eq!(full.links.len(), 1);
            assert!(!full.links[0].image);
            assert_eq!(
                OpaqueChainParser::context(src).unwrap().spans(),
                &[Span::new(5, 11)]
            );
        }

        #[test]
        fn an_over_limit_chain_exposes_its_emphasis() {
            let src = b"x ![*a*]()";
            let full = OpaqueChainParser::parse(src).unwrap();
            let ctx = OpaqueChainParser::context(src).unwrap();
            assert!(full.links.is_empty());
            assert_eq!(full.emphasis, [Span::new(5, 6)]);
            assert_eq!(
                OpaqueChainParser::find_context_emphasis(src, &ctx)
                    .unwrap()
                    .collect::<Vec<_>>(),
                full.emphasis,
            );
        }
    }

    mod transparent {
        use super::*;
        grammar!(TransparentChain, true, b'!');

        #[test]
        fn full_parse_and_finder_count_only_the_content_spans() {
            for (src, count) in [
                (b"[a](b)".as_slice(), 1),
                (b"x ![a]()", 1),
                (b"x ![a](b)", 1),
                (b"x ![aa](b)", 0),
                (b"[](ab)", 1),
                (b"[](abc)", 0),
                (br"\![a](b)", 1),
            ] {
                let full = TransparentChainParser::parse(src).unwrap();
                let found: Vec<_> = TransparentChainParser::find_links(src).unwrap().collect();
                assert_eq!(full.links, found, "{src:?}");
                assert_eq!(found.len(), count, "{src:?}");
            }
        }
    }

    mod line_end_prefix {
        use super::*;
        grammar!(LineEndChain, false, b'\n');

        #[test]
        fn a_line_end_prefix_does_not_use_the_content_budget() {
            let src = b"x\n[a](b)";
            let full = LineEndChainParser::parse(src).unwrap();
            assert_eq!(full.links.len(), 1);
            assert!(full.links[0].image);
            assert_eq!(
                LineEndChainParser::context(src).unwrap().spans(),
                &[Span::new(2, 8)]
            );

            let src = b"x\n\n[a](b)";
            let full = LineEndChainParser::parse(src).unwrap();
            assert_eq!(full.links.len(), 1);
            assert!(!full.links[0].image);
            assert_eq!(
                LineEndChainParser::context(src).unwrap().spans(),
                &[Span::new(3, 9)]
            );
        }
    }
}
