#![allow(clippy::disallowed_methods)]

use dust_source::Span;

use crate::{Lexer, token::Token};

#[test]
fn single_identifier() {
    let source = b"foo";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Identifier, Span::new(0, 3)),]);
}

#[test]
fn identifier_with_digits_and_underscores() {
    let source = b"a1_b2";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Identifier, Span::new(0, 5)),]);
}

#[test]
fn multiple_identifiers() {
    let source = b"foo bar_baz qux123";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::Identifier, Span::new(0, 3)),
            (Token::Identifier, Span::new(4, 11)),
            (Token::Identifier, Span::new(12, 18)),
        ]
    );
}

#[test]
fn booleans() {
    let source = b"true false";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::True, Span::new(0, 4)),
            (Token::False, Span::new(5, 10)),
        ]
    );
}

#[test]
fn hex_integers() {
    let source = b"0x42 0xFF";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::HexIntegerLiteral, Span::new(0, 4)),
            (Token::HexIntegerLiteral, Span::new(5, 9)),
        ]
    );
}

#[test]
fn characters() {
    let utf_8_range = 0..=0x10FFFF;
    let surrogate_range = 0xD800..=0xDFFF;

    for codepoint in utf_8_range {
        if surrogate_range.contains(&codepoint) || codepoint == '\'' as u32 {
            continue;
        }

        let character = char::from_u32(codepoint).unwrap();
        let source = format!("'{character}'");
        let tokens = Lexer::unvalidated(source.as_bytes()).collect::<Vec<_>>();

        assert_eq!(
            tokens,
            vec![(Token::CharacterLiteral, Span::new(0, source.len() as u32)),],
            "Failed to tokenize character literal {character} (U+{codepoint:04X})"
        );
    }

    let source = br"'\''";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::CharacterLiteral, Span::new(0, 4)),]);
}

#[test]
fn floats() {
    let source = b"3.14 0.001 42.0";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::FloatLiteral, Span::new(0, 4)),
            (Token::FloatLiteral, Span::new(5, 10)),
            (Token::FloatLiteral, Span::new(11, 15)),
        ]
    );
}

#[test]
fn integers() {
    let source = b"0 123 456789";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::IntegerLiteral, Span::new(0, 1)),
            (Token::IntegerLiteral, Span::new(2, 5)),
            (Token::IntegerLiteral, Span::new(6, 12)),
        ]
    );
}

#[test]
fn strings() {
    let source = b"\"hello\" \"world\"";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::StringLiteral, Span::new(0, 7)),
            (Token::StringLiteral, Span::new(8, 15)),
        ]
    );
}

#[test]
fn keywords() {
    let keywords = [
        ("async", Token::Async),
        ("bool", Token::Bool),
        ("break", Token::Break),
        ("cell", Token::Cell),
        ("char", Token::Char),
        ("const", Token::Const),
        ("else", Token::Else),
        ("enum", Token::Enum),
        ("f32", Token::F32),
        ("f64", Token::F64),
        ("false", Token::False),
        ("fn", Token::Fn),
        ("for", Token::For),
        ("Infinity", Token::Infinity),
        ("i8", Token::I8),
        ("i16", Token::I16),
        ("i32", Token::I32),
        ("i64", Token::I64),
        ("i128", Token::I128),
        ("if", Token::If),
        ("impl", Token::Impl),
        ("isize", Token::ISize),
        ("let", Token::Let),
        ("loop", Token::Loop),
        ("map", Token::Map),
        ("mod", Token::Mod),
        ("mut", Token::Mut),
        ("pub", Token::Pub),
        ("return", Token::Return),
        ("self", Token::SelfValue),
        ("Self", Token::SelfType),
        ("str", Token::Str),
        ("struct", Token::Struct),
        ("trait", Token::Trait),
        ("true", Token::True),
        ("type", Token::Type),
        ("u8", Token::U8),
        ("u16", Token::U16),
        ("u32", Token::U32),
        ("u64", Token::U64),
        ("u128", Token::U128),
        ("use", Token::Use),
        ("usize", Token::USize),
        ("where", Token::Where),
        ("while", Token::While),
    ];

    let source = keywords
        .iter()
        .map(|(str, _)| *str)
        .collect::<Vec<_>>()
        .join(" ");
    let expected = keywords.iter().map(|(_, kind)| *kind).collect::<Vec<_>>();
    let actual = Lexer::unvalidated(source.as_bytes())
        .map(|(token, _span)| token)
        .collect::<Vec<Token>>();

    assert_eq!(actual, expected);
}

#[test]
fn operators_and_punctuation() {
    let symbols = [
        ("->", Token::ArrowThin),
        ("*", Token::Asterisk),
        ("*=", Token::AsteriskEqual),
        ("!=", Token::BangEqual),
        ("!", Token::Bang),
        ("^", Token::Caret),
        ("^=", Token::CaretEqual),
        (":", Token::Colon),
        (",", Token::Comma),
        (".", Token::Dot),
        ("&&", Token::DoubleAmpersand),
        ("::", Token::DoubleColon),
        ("..", Token::DoubleDot),
        ("..=", Token::DoubleDotEqual),
        ("==", Token::DoubleEqual),
        ("||", Token::DoublePipe),
        ("=", Token::Equal),
        (">", Token::Greater),
        (">=", Token::GreaterEqual),
        ("{", Token::LeftCurlyBrace),
        ("[", Token::LeftSquareBracket),
        ("(", Token::LeftParenthesis),
        ("<", Token::Less),
        ("<=", Token::LessEqual),
        ("-", Token::Minus),
        ("-=", Token::MinusEqual),
        ("%", Token::Percent),
        ("%=", Token::PercentEqual),
        ("+", Token::Plus),
        ("+=", Token::PlusEqual),
        ("}", Token::RightCurlyBrace),
        ("]", Token::RightSquareBracket),
        (")", Token::RightParenthesis),
        (";", Token::Semicolon),
        ("/", Token::Slash),
        ("/=", Token::SlashEqual),
    ];

    let source = symbols
        .iter()
        .map(|(str, _)| *str)
        .collect::<Vec<_>>()
        .join(" ");
    let expected = symbols.iter().map(|(_, kind)| *kind).collect::<Vec<_>>();
    let actual = Lexer::unvalidated(source.as_bytes())
        .map(|(token, _span)| token)
        .collect::<Vec<Token>>();

    assert_eq!(actual, expected);
}

#[test]
fn adjacent_tokens() {
    let source = b"let x:i32=42;";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::Let, Span::new(0, 3)),
            (Token::Identifier, Span::new(4, 5)),
            (Token::Colon, Span::new(5, 6)),
            (Token::I32, Span::new(6, 9)),
            (Token::Equal, Span::new(9, 10)),
            (Token::IntegerLiteral, Span::new(10, 12)),
            (Token::Semicolon, Span::new(12, 13)),
        ]
    );
}

#[test]
fn example_source_code() {
    let source = br#"
        fn fib (n: i64) -> i64 {
            if n <= 0 {
                0
            } else if n == 1 {
                1
            } else {
                fib(n - 1) + fib(n - 2)
            }
        }

        let mut count = 1;

        while count <= 15 {
            if count % 15 == 0 {
           	    write_line("fizzbuzz");
            } else if count % 3 == 0 {
               	write_line("fizz");
            } else if count % 5 == 0 {
               	write_line("buzz");
            } else {
                write_line(count as str);
            }

            count += 1;
        }

        fn hello_world() {
            write_line("Hello, world!");
            write_line("Enter your name...");

            let name = read_line();

            write_line("Hello " + name + "!");
        }

        hello_world();
    "#;

    let mut lexer = Lexer::unvalidated(source);

    for _ in &mut lexer {}

    assert_eq!(lexer.error_index(), None);
}

#[test]
fn mixed_utf8_input() {
    let mut all_ascii = (0..128).cycle();
    let utf8_range = 0..=0x10FFFF;
    let surrogate_range = 0xD800..=0xDFFF;
    let mut byte_buffer = [0; 4];
    let mut mixed_bytes = Vec::new();

    for codepoint in utf8_range {
        if surrogate_range.contains(&codepoint) {
            continue;
        }

        let ascii = all_ascii.next().or_else(|| all_ascii.next()).unwrap();

        mixed_bytes.push(b' ');
        mixed_bytes.push(ascii);

        let utf8_character = std::char::from_u32(codepoint).unwrap();

        utf8_character.encode_utf8(&mut byte_buffer);
        mixed_bytes.push(b' ');
        mixed_bytes.extend_from_slice(&byte_buffer[..utf8_character.len_utf8()]);
    }

    let mut lexer = Lexer::unvalidated(&mixed_bytes);

    for _ in &mut lexer {}

    assert_eq!(lexer.error_index(), None);
}

#[test]
fn invalid_utf8_in_bytes_errors() {
    let source = b"abc\xFFdef";
    let mut lexer = Lexer::unvalidated(source);

    lexer.next();

    assert_eq!(lexer.error_index(), Some(3));
}

#[test]
fn unisource_identifier() {
    let source = "α".as_bytes();
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Identifier, Span::new(0, 2)),]);
}

#[test]
fn multiple_unisource_identifier() {
    let source = "αβγ".as_bytes();
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Identifier, Span::new(0, 6)),]);
}

#[test]
fn ascii_followed_by_unisource_identifier() {
    let source = "fooα".as_bytes();
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Identifier, Span::new(0, 5)),]);
}

#[test]
fn unicode_followed_by_ascii_identifier() {
    let source = "αfoo".as_bytes();
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Identifier, Span::new(0, 5)),]);
}

#[test]
fn underscore_followed_by_unisource_identifier() {
    let source = "_α".as_bytes();
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Identifier, Span::new(0, 3)),]);
}

#[test]
fn chinese_identifier() {
    let source = "中文".as_bytes();
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Identifier, Span::new(0, 6)),]);
}

#[test]
fn emoji_is_not_identifier() {
    let source = "🍄".as_bytes();
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Unknown, Span::new(0, 4)),]);
}

#[test]
fn emoji_breaks_identifier() {
    let source = "foo🍄bar".as_bytes();
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::Identifier, Span::new(0, 3)),
            (Token::Unknown, Span::new(3, 7)),
            (Token::Identifier, Span::new(7, 10)),
        ]
    );
}

#[test]
fn emoji_character() {
    let source = "'🎉'".as_bytes();
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::CharacterLiteral, Span::new(0, 6)),]);
}

#[test]
fn emoji_string() {
    let source = "\"🎉\"".as_bytes();
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::StringLiteral, Span::new(0, 6)),]);
}

#[test]
fn float_with_exponent() {
    let source = b"1e5";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::FloatLiteral, Span::new(0, 3)),]);
}

#[test]
fn float_with_exponent_and_sign() {
    let source = b"1.5e-3 2.0E+10";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::FloatLiteral, Span::new(0, 6)),
            (Token::FloatLiteral, Span::new(7, 14)),
        ]
    );
}

#[test]
fn integer_with_suffix() {
    let source = b"42_u8 0_isize";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::IntegerLiteral, Span::new(0, 5)),
            (Token::IntegerLiteral, Span::new(6, 13)),
        ]
    );
}

#[test]
fn hex_with_suffix() {
    let source = b"0xff_u8 0xDEAD_usize";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::HexIntegerLiteral, Span::new(0, 7)),
            (Token::HexIntegerLiteral, Span::new(8, 20)),
        ]
    );
}

#[test]
fn float_with_suffix() {
    let source = b"3.14_f64";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::FloatLiteral, Span::new(0, 8)),]);
}

#[test]
fn exponent_float_with_suffix() {
    let source = b"1e5_f32";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::FloatLiteral, Span::new(0, 7)),]);
}

#[test]
fn numeric_separators_with_suffix() {
    let source = b"1_000_000_u64";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::IntegerLiteral, Span::new(0, 13)),]);
}

#[test]
fn hex_separators_with_suffix() {
    let source = b"0x_ff_u8";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::HexIntegerLiteral, Span::new(0, 8)),]);
}

#[test]
fn adjacent_suffixed_literals() {
    let source = b"42_u8+1_u8";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::IntegerLiteral, Span::new(0, 5)),
            (Token::Plus, Span::new(5, 6)),
            (Token::IntegerLiteral, Span::new(6, 10)),
        ]
    );
}

#[test]
fn negative_integer() {
    let source = b"-42";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::IntegerLiteral, Span::new(0, 3)),]);
}

#[test]
fn negative_float() {
    let source = b"-42.5";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::FloatLiteral, Span::new(0, 5)),]);
}

#[test]
fn negative_float_with_exponent() {
    let source = b"-42.5e-3";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::FloatLiteral, Span::new(0, 8)),]);
}

#[test]
fn negative_hex() {
    let source = b"-0x42";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::HexIntegerLiteral, Span::new(0, 5)),]);
}

#[test]
fn negative_with_type_suffix() {
    let source = b"-42u8";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::IntegerLiteral, Span::new(0, 5)),]);
}

#[test]
fn identifier_minus_integer() {
    let source = b"foo-42";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::Identifier, Span::new(0, 3)),
            (Token::Minus, Span::new(3, 4)),
            (Token::IntegerLiteral, Span::new(4, 6)),
        ]
    );
}

#[test]
fn integer_minus_integer() {
    let source = b"42-42";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::IntegerLiteral, Span::new(0, 2)),
            (Token::Minus, Span::new(2, 3)),
            (Token::IntegerLiteral, Span::new(3, 5)),
        ]
    );
}

#[test]
fn string_with_escaped_backslash() {
    let source = b"\"\\\\\"";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::StringLiteral, Span::new(0, 4),),]);
}

#[test]
fn string_with_escaped_quote() {
    let source = b"\"foo\\\"bar\"";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::StringLiteral, Span::new(0, 10),),]);
}

#[test]
fn empty_string() {
    let source = b"\"\"";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::StringLiteral, Span::new(0, 2),),]);
}

#[test]
fn integer_range() {
    let source = b"1..2";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::IntegerLiteral, Span::new(0, 1),),
            (Token::DoubleDot, Span::new(1, 3),),
            (Token::IntegerLiteral, Span::new(3, 4),),
        ]
    );
}

#[test]
fn integer_range_inclusive() {
    let source = b"1..=2";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::IntegerLiteral, Span::new(0, 1),),
            (Token::DoubleDotEqual, Span::new(1, 4),),
            (Token::IntegerLiteral, Span::new(4, 5),),
        ]
    );
}

#[test]
fn bare_minus_at_eof() {
    let source = b"-";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Minus, Span::new(0, 1),),]);
}

#[test]
fn identifier_plus_identifier() {
    let source = b"foo+bar";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::Identifier, Span::new(0, 3),),
            (Token::Plus, Span::new(3, 4),),
            (Token::Identifier, Span::new(4, 7),),
        ]
    );
}

#[test]
fn identifier_double_ampersand_identifier() {
    let source = b"foo&&bar";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(
        tokens,
        vec![
            (Token::Identifier, Span::new(0, 3),),
            (Token::DoubleAmpersand, Span::new(3, 5),),
            (Token::Identifier, Span::new(5, 8),),
        ]
    );
}

#[test]
fn truncated_utf8_2byte() {
    let source = b"\xC2";
    let mut lexer = Lexer::unvalidated(source);

    lexer.next();

    assert_eq!(lexer.error_index(), Some(0));
}

#[test]
fn truncated_utf8_3byte() {
    let source = b"\xE0\x80";
    let mut lexer = Lexer::unvalidated(source);

    lexer.next();

    assert_eq!(lexer.error_index(), Some(0));
}

#[test]
fn string_with_backslash_at_end_unterminated() {
    let source = b"\"hello\\";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Unknown, Span::new(0, 7),),]);
}

#[test]
fn string_with_multiple_consecutive_escapes() {
    let source = b"\"\\\\\\\\\\\"\"";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::StringLiteral, Span::new(0, 8),),]);
}

#[test]
fn invalid_utf8_inside_string() {
    let source = b"\"hello\xFFworld\"";
    let mut lexer = Lexer::unvalidated(source);

    lexer.next();

    assert_eq!(lexer.error_index(), Some(6));
}

#[test]
fn invalid_utf8_inside_character() {
    let source = b"'\xFF'";
    let mut lexer = Lexer::unvalidated(source);

    lexer.next();

    assert_eq!(lexer.error_index(), Some(1));
}

#[test]
fn unterminated_string() {
    let source = b"\"hello";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::Unknown, Span::new(0, 6),),]);
}

#[test]
fn unterminated_character() {
    let source = b"'a";
    let tokens = Lexer::unvalidated(source).collect::<Vec<_>>();

    assert_eq!(tokens, vec![(Token::CharacterLiteral, Span::new(0, 2),),]);
}
