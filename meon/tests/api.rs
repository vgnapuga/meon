use meon::{InputBytesTooLarge, ParseContext, define_parser, span::Span};

macro_rules! grammar {
    ($name:ident, $($api:tt)*) => {
        define_parser!($name {
            sep = b' ', eol = b'\n', tab = b'\t', escape = b'\\';
            limits { offset = u16; max_input_bytes = 16; max_inline_span = 3; }
            api { $($api)* }
            inline {
                on_trigger(b'*', b'`') {
                    symmetric b'*' { parse_inside = true; 1 => italics [20], }
                    symmetric b'`' { parse_inside = false; 1 => codes [20], }
                }
                fallback => texts [20];
            }
            blocks {
                fallback => paragraphs [20];
            }
        });
    };
}

grammar!(DefaultApi,);
grammar!(CheckedOnly, generate_unchecked = false,);
grammar!(WithoutContext, generate_context_finds = false;);
grammar!(WithoutFinds, generate_finds = false,);
grammar!(
    OnlyParse,
    generate_finds = false,
    generate_unchecked = false,
);

// A duplicate associated function would fail to compile even if the generated
// version were private.
#[allow(dead_code)]
impl CheckedOnlyParser {
    fn parse_unchecked() {}
    fn context_unchecked() {}
    fn find_italics_unchecked() {}
    fn find_context_italics_unchecked() {}
}

#[allow(dead_code)]
impl WithoutContextParser {
    fn context() {}
    fn context_unchecked() {}
    fn find_context_italics() {}
    fn find_context_italics_unchecked() {}
}

#[allow(dead_code)]
impl WithoutFindsParser {
    fn find_italics() {}
    fn find_italics_unchecked() {}
    fn context() {}
    fn context_unchecked() {}
    fn find_context_italics() {}
    fn find_context_italics_unchecked() {}
}

#[allow(dead_code)]
impl OnlyParseParser {
    fn parse_unchecked() {}
    fn context() {}
    fn find_italics() {}
}

#[test]
fn empty_api_enables_all_methods() {
    let source = b"*yes*";
    let content = DefaultApiParser::parse_unchecked(source);
    let context = DefaultApiParser::context_unchecked(source);
    assert_eq!(
        DefaultApiParser::find_italics_unchecked(source).collect::<Vec<_>>(),
        content.italics,
    );
    assert_eq!(
        DefaultApiParser::find_context_italics_unchecked(source, &context).collect::<Vec<_>>(),
        content.italics,
    );
}

#[test]
fn checked_only_keeps_limits_and_typed_context() {
    let source = b"`*a*` *b* *long*";
    let context: ParseContext<u16> = CheckedOnlyParser::context(source).unwrap();
    let raw: Vec<Span<u16>> = CheckedOnlyParser::find_italics(source).unwrap().collect();
    let scoped: Vec<Span<u16>> = CheckedOnlyParser::find_context_italics(source, &context)
        .unwrap()
        .collect();
    let parsed = CheckedOnlyParser::parse(source).unwrap();
    assert_eq!(raw.len(), 2);
    assert_eq!(scoped.len(), 1);
    assert_eq!(scoped, parsed.italics);

    let too_long = b"seventeen bytes!!";
    let error: InputBytesTooLarge<u16> = CheckedOnlyParser::parse(too_long).err().unwrap();
    assert_eq!(error.max, 16);
    assert!(CheckedOnlyParser::context(too_long).is_err());
    assert!(CheckedOnlyParser::find_italics(too_long).is_err());
    assert!(CheckedOnlyParser::find_context_italics(too_long, &context).is_err());
}

#[test]
fn disabling_context_keeps_standalone_finders() {
    let source = b"`*a*`";
    assert_eq!(
        WithoutContextParser::find_italics(source).unwrap().count(),
        1
    );
    assert_eq!(
        WithoutContextParser::find_italics_unchecked(source).count(),
        1
    );
}

#[test]
fn disabling_finders_keeps_content_accessors() {
    let source = b"*yes*";
    let content = WithoutFindsParser::parse_unchecked(source);
    assert_eq!(content.italics_clean().next(), Some(b"yes".as_slice()));
    assert_eq!(content.italics_raw().next(), Some(source.as_slice()));

    let content = OnlyParseParser::parse(source).unwrap();
    assert_eq!(content.italics_clean().next(), Some(b"yes".as_slice()));
}
