pub mod token;

#[cfg(test)]
mod tests;

use std::hint::cold_path;

use dust_source::Span;
use unicode_ident::{is_xid_continue, is_xid_start};

use crate::token::Token;

#[derive(Debug)]
pub struct Lexer<'src> {
    source: &'src [u8],

    index: usize,
    token_start: Option<usize>,
    previous_token: Token,

    identifier_started_non_ascii: bool,
    identifier_valid: bool,

    eof: bool,
    error: bool,
    unknown: bool,
    utf8_validated: bool,
}

impl<'src> Lexer<'src> {
    pub fn unvalidated(source: &'src [u8]) -> Self {
        Self {
            source,
            index: 0,
            token_start: None,
            previous_token: Token::Unknown,
            identifier_started_non_ascii: false,
            identifier_valid: false,
            unknown: false,
            eof: false,
            error: false,
            utf8_validated: false,
        }
    }

    pub fn validated(source: &'src str) -> Self {
        Self {
            source: source.as_bytes(),
            index: 0,
            token_start: None,
            previous_token: Token::Unknown,
            identifier_started_non_ascii: false,
            identifier_valid: false,
            unknown: false,
            eof: false,
            error: false,
            utf8_validated: true,
        }
    }

    pub fn source(&self) -> &'src [u8] {
        self.source
    }

    pub fn is_eof(&self) -> bool {
        self.eof
    }

    pub fn error_index(&self) -> Option<usize> {
        if self.error { Some(self.index) } else { None }
    }

    #[inline(always)]
    fn next_byte(&self) -> Option<u8> {
        self.source.get(self.index + 1).copied()
    }

    #[inline(always)]
    fn previous_was_expression(&self) -> bool {
        matches!(
            self.previous_token,
            Token::Identifier
                | Token::FloatLiteral
                | Token::IntegerLiteral
                | Token::HexIntegerLiteral
                | Token::True
                | Token::False
                | Token::RightCurlyBrace
                | Token::RightSquareBracket
                | Token::RightParenthesis
        )
    }

    #[inline(always)]
    fn scan_operator_or_punctuation(&mut self) -> Option<(Token, Span)> {
        let start = self.index;
        let current = self.source.get(self.index)?;
        let next = self.next_byte();
        let (token, width) = match (current, next) {
            (b'&', Some(b'&')) => (Token::DoubleAmpersand, 2),
            (b'&', _) => (Token::Ampersand, 1),
            (b'*', Some(b'=')) => (Token::AsteriskEqual, 2),
            (b'*', _) => (Token::Asterisk, 1),
            (b'!', Some(b'=')) => (Token::BangEqual, 2),
            (b'!', _) => (Token::Bang, 1),
            (b'^', Some(b'=')) => (Token::CaretEqual, 2),
            (b'^', _) => (Token::Caret, 1),
            (b':', Some(b':')) => (Token::DoubleColon, 2),
            (b':', _) => (Token::Colon, 1),
            (b',', _) => (Token::Comma, 1),
            (b'.', Some(b'.')) => {
                if self.source.get(self.index + 2) == Some(&b'=') {
                    (Token::DoubleDotEqual, 3)
                } else {
                    (Token::DoubleDot, 2)
                }
            }
            (b'.', _) => (Token::Dot, 1),
            (b'|', Some(b'|')) => (Token::DoublePipe, 2),
            (b'=', Some(b'=')) => (Token::DoubleEqual, 2),
            (b'=', _) => (Token::Equal, 1),
            (b'<', Some(b'=')) => (Token::LessEqual, 2),
            (b'<', _) => (Token::Less, 1),
            (b'>', Some(b'=')) => (Token::GreaterEqual, 2),
            (b'>', _) => (Token::Greater, 1),
            (b'{', _) => (Token::LeftCurlyBrace, 1),
            (b'[', _) => (Token::LeftSquareBracket, 1),
            (b'(', _) => (Token::LeftParenthesis, 1),
            (b'-', Some(b'=')) => (Token::MinusEqual, 2),
            (b'-', Some(b'>')) => (Token::ArrowThin, 2),
            (b'-', _) => (Token::Minus, 1),
            (b'%', Some(b'=')) => (Token::PercentEqual, 2),
            (b'%', _) => (Token::Percent, 1),
            (b'+', Some(b'=')) => (Token::PlusEqual, 2),
            (b'+', _) => (Token::Plus, 1),
            (b'}', _) => (Token::RightCurlyBrace, 1),
            (b']', _) => (Token::RightSquareBracket, 1),
            (b')', _) => (Token::RightParenthesis, 1),
            (b';', _) => (Token::Semicolon, 1),
            (b'/', Some(b'=')) => (Token::SlashEqual, 2),
            (b'/', _) => (Token::Slash, 1),
            _ => (Token::Unknown, 1),
        };

        self.index += width;

        Some((token, Span::new(start as u32, self.index as u32)))
    }

    #[inline(always)]
    fn finish_identifier(&mut self) -> Option<(Token, Span)> {
        macro_rules! finish {
            ($lexer: expr, $token: expr, $span: expr) => {{
                $lexer.token_start = None;
                $lexer.identifier_started_non_ascii = false;
                $lexer.identifier_valid = false;
                $lexer.unknown = false;

                Some(($token, $span))
            }};
        }

        let start = self.token_start?;
        let span = Span::new(start as u32, self.index as u32);
        let bytes = &self.source[span.as_usize_range()];

        if self.unknown || bytes.is_empty() {
            return finish!(self, Token::Unknown, span);
        }

        let class = bytes[0].class();

        if class.is_alphabetical() || class.is_underscore() {
            if let Some(keyword_kind) = keyword_kind(bytes) {
                return finish!(self, keyword_kind, span);
            }

            return finish!(self, Token::Identifier, span);
        }

        if self.identifier_started_non_ascii && self.identifier_valid {
            return finish!(self, Token::Identifier, span);
        }

        finish!(self, Token::Unknown, span)
    }

    #[inline(always)]
    fn handle_non_ascii(&mut self) -> Result<Option<(Token, Span)>, ()> {
        match self.scan_utf8_sequence(self.index) {
            Ok(width) => {
                let first_byte = self.source[self.index];
                let next_bytes = &self.source[self.index + 1..self.index + width];
                let code_point = decode_utf8_code_point(first_byte, next_bytes);

                if self.token_start.is_none() {
                    if is_xid_start(code_point) {
                        self.token_start = Some(self.index);
                        self.identifier_started_non_ascii = true;
                        self.identifier_valid = true;
                    } else {
                        self.token_start = Some(self.index);
                        self.unknown = true;
                    }
                } else {
                    let is_valid_continue = is_xid_continue(code_point);

                    if !is_valid_continue && !self.identifier_started_non_ascii {
                        return Ok(self.finish_identifier());
                    }

                    self.identifier_valid = self.identifier_valid && is_valid_continue;
                }

                self.index += width;

                if self.unknown && self.index < self.source.len() {
                    let next_class = self.source[self.index].class();

                    if next_class.is_alphabetical() || next_class.is_underscore() {
                        return Ok(self.finish_identifier());
                    }
                }

                Ok(None)
            }
            Err(()) => Err(()),
        }
    }

    #[inline(always)]
    fn scan_utf8_sequence(&mut self, start: usize) -> Result<usize, ()> {
        macro_rules! return_err {
            () => {{
                self.error = true;
                self.index = start;

                return Err(());
            }};
        }

        let first_byte = self.source[start];
        let width = first_byte.utf8_width();

        if self.utf8_validated {
            return Ok(width);
        }

        if width == 0 || start + width > self.source.len() {
            return_err!();
        }

        match width {
            2 => {
                let second = self.source[start + 1];

                if (second as i8) >= -64 {
                    return_err!();
                }
            }
            3 => {
                let second = self.source[start + 1];

                if !matches!(
                    (first_byte, second),
                    (0xE0, 0xA0..=0xBF)
                        | (0xE1..=0xEC, 0x80..=0xBF)
                        | (0xED, 0x80..=0x9F)
                        | (0xEE..=0xEF, 0x80..=0xBF)
                ) {
                    return_err!();
                }

                let third = self.source[start + 2];

                if (third as i8) >= -64 {
                    return_err!();
                }
            }
            4 => {
                let second = self.source[start + 1];

                if !matches!(
                    (first_byte, second),
                    (0xF0, 0x90..=0xBF) | (0xF1..=0xF3, 0x80..=0xBF) | (0xF4, 0x80..=0x8F)
                ) {
                    return_err!();
                }

                let third = self.source[start + 2];

                if (third as i8) >= -64 {
                    return_err!();
                }

                let fourth = self.source[start + 3];

                if (fourth as i8) >= -64 {
                    return_err!();
                }
            }
            _ => return_err!(),
        }

        Ok(width)
    }

    #[inline(always)]
    fn scan_string(&mut self) -> Result<Option<(Token, Span)>, ()> {
        let start = self.index;

        let mut escaped = false;
        let mut index = start + 1;

        while index < self.source.len() {
            let byte = self.source[index];

            match byte {
                b'\\' => {
                    escaped = !escaped;
                    index += 1;
                }
                b'"' => {
                    index += 1;

                    if escaped {
                        escaped = false;
                    } else {
                        self.index = index;

                        return Ok(Some((
                            Token::StringLiteral,
                            Span::new(start as u32, self.index as u32),
                        )));
                    }
                }
                byte if byte.is_ascii() => {
                    index += 1;
                    escaped = false;
                }
                _ => match self.scan_utf8_sequence(index) {
                    Ok(width) => {
                        index += width;
                        escaped = false;
                    }
                    Err(()) => return Err(()),
                },
            }
        }

        self.index = self.source.len();

        Ok(Some((
            Token::Unknown,
            Span::new(start as u32, self.index as u32),
        )))
    }

    #[inline(always)]
    fn scan_character(&mut self) -> Result<Option<(Token, Span)>, ()> {
        let start = self.index;

        if self.source[start] != b'\'' {
            return Ok(None);
        }

        let mut index = start + 1;

        while index < self.source.len() {
            let byte = self.source[index];

            if byte < 0x80 {
                if byte == b'\'' {
                    let end = index + 1;

                    self.index = end;

                    return Ok(Some((
                        Token::CharacterLiteral,
                        Span::new(start as u32, end as u32),
                    )));
                } else if byte == b'\\' {
                    index += 2;
                } else {
                    index += 1;
                }
            } else {
                match self.scan_utf8_sequence(index) {
                    Ok(width) => index += width,
                    Err(()) => return Err(()),
                }
            }
        }

        let end = self.source.len();
        self.index = end;

        Ok(Some((
            Token::CharacterLiteral,
            Span::new(start as u32, end as u32),
        )))
    }

    #[inline(always)]
    fn scan_number(&mut self) -> Option<(Token, Span)> {
        #[inline(always)]
        fn scan_type_suffix(lexer: &mut Lexer<'_>) {
            let byte = if let Some(byte) = lexer.source.get(lexer.index) {
                *byte
            } else {
                return;
            };

            match byte {
                b'f' => {
                    if let Some(b"32" | b"64") = lexer.source.get(lexer.index + 1..lexer.index + 3)
                    {
                        lexer.index += 3;
                    }
                }
                b'i' | b'u' => {
                    if let Some(b"size") = lexer.source.get(lexer.index + 1..lexer.index + 5) {
                        lexer.index += 5;
                    } else if let Some(b"128") = lexer.source.get(lexer.index + 1..lexer.index + 4)
                    {
                        lexer.index += 4;
                    } else if let Some(b"16" | b"32" | b"64") =
                        lexer.source.get(lexer.index + 1..lexer.index + 3)
                    {
                        lexer.index += 3;
                    } else if let Some(b'8') = lexer.next_byte() {
                        lexer.index += 2;
                    }
                }
                _ => {}
            }
        }

        let start = self.index;

        let mut byte = self.source.get(self.index).copied()?;

        if byte == b'-' {
            self.index += 1;
            byte = *self.source.get(self.index)?;
        }

        if !byte.is_ascii_digit() {
            return None;
        }

        if byte == b'0' && matches!(self.next_byte(), Some(b'x' | b'X')) {
            self.index += 2;
            let mut hex_digits = 0;

            while let Some(byte) = self.source.get(self.index).copied() {
                if byte.is_ascii_hexdigit() {
                    hex_digits += 1;
                    self.index += 1;
                } else if byte == b'_' {
                    self.index += 1;
                } else {
                    break;
                }
            }

            if hex_digits == 0 {
                return None;
            }

            if matches!(self.source.get(self.index), Some(b'_')) {
                self.index += 1;
            }

            scan_type_suffix(self);

            return Some((
                Token::HexIntegerLiteral,
                Span::new(start as u32, self.index as u32),
            ));
        }

        let mut token_kind = Token::IntegerLiteral;

        while self.index < self.source.len() {
            let byte = self.source[self.index];

            match byte {
                b'0'..=b'9' | b'_' => {
                    self.index += 1;
                }
                b'.' if self
                    .source
                    .get(self.index + 1)
                    .is_some_and(|next| next.is_ascii_digit()) =>
                {
                    token_kind = Token::FloatLiteral;
                    self.index += 1;
                }
                b'e' | b'E' => {
                    token_kind = Token::FloatLiteral;

                    if matches!(self.next_byte(), Some(b'+' | b'-')) {
                        self.index += 2;
                    } else {
                        self.index += 1;
                    }

                    while let Some(byte) = self.source.get(self.index)
                        && byte.is_ascii_digit()
                    {
                        self.index += 1;
                    }

                    let Some(byte) = self.source.get(self.index).copied() else {
                        break;
                    };

                    if byte == b'_' {
                        self.index += 1;
                    }

                    break;
                }
                _ => break,
            }
        }

        scan_type_suffix(self);

        Some((token_kind, Span::new(start as u32, self.index as u32)))
    }
}

impl Iterator for Lexer<'_> {
    type Item = (Token, Span);

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        macro_rules! emit {
            ($tuple: expr) => {{
                self.previous_token = $tuple.0;

                return Some($tuple);
            }};
        }

        loop {
            if self.index >= self.source.len() {
                if let Some(token) = self.finish_identifier() {
                    emit!(token);
                }

                if let Some(token) = self.scan_operator_or_punctuation() {
                    emit!(token);
                }

                self.eof = true;

                return None;
            }

            if self.error {
                return None;
            }

            let current_byte = self.source[self.index];

            if current_byte.is_ascii_whitespace() {
                if let Some(token) = self.finish_identifier() {
                    emit!(token);
                }

                self.index += 1;

                while self.index < self.source.len() {
                    let current_byte = self.source[self.index];

                    if !current_byte.is_ascii_whitespace() {
                        break;
                    }

                    self.index += 1;
                }

                continue;
            }

            let current_byte = self.source[self.index];

            if current_byte == b'"' {
                if let Some(token) = self.finish_identifier() {
                    emit!(token);
                }

                match self.scan_string() {
                    Ok(Some(token)) => emit!(token),
                    Ok(None) => {
                        self.index += 1;

                        continue;
                    }
                    Err(()) => return None,
                }
            }

            if current_byte == b'\'' {
                if let Some(token) = self.finish_identifier() {
                    emit!(token);
                }

                match self.scan_character() {
                    Ok(Some(token)) => emit!(token),
                    Ok(None) => {
                        self.index += 1;

                        continue;
                    }
                    Err(()) => return None,
                }
            }

            if current_byte.is_ascii_digit()
                || (current_byte == b'-'
                    && !self.previous_was_expression()
                    && self
                        .source
                        .get(self.index + 1)
                        .is_some_and(|next_byte| next_byte.is_ascii_digit()))
            {
                if let Some(token) = self.finish_identifier() {
                    emit!(token);
                }

                match self.scan_number() {
                    Some(token) => emit!(token),
                    None => {
                        self.index += 1;

                        continue;
                    }
                }
            }

            let current_class = current_byte.class();

            if current_class.is_operator_or_punctuation() {
                if let Some(token) = self.finish_identifier() {
                    emit!(token);
                }

                if let Some(token) = self.scan_operator_or_punctuation() {
                    emit!(token);
                }
            }

            if self.token_start.is_none() && current_class.is_ascii() {
                self.token_start = Some(self.index);

                let mut next_index = self.index + 1;

                while next_index < self.source.len() {
                    let next_class = self.source[next_index].class();

                    if next_class.is_whitespace()
                        || next_class.is_operator_or_punctuation()
                        || !next_class.is_ascii()
                    {
                        break;
                    }

                    next_index += 1;
                }

                self.index = next_index;

                continue;
            }

            if !current_class.is_ascii() {
                cold_path();

                match self.handle_non_ascii() {
                    Ok(Some(token)) => emit!(token),
                    Ok(None) => continue,
                    Err(_) => return None,
                }
            }

            self.index += 1;
        }
    }
}

#[inline(always)]
fn keyword_kind(token: &[u8]) -> Option<Token> {
    match token {
        b"as" => Some(Token::As),
        b"fn" => Some(Token::Fn),
        b"if" => Some(Token::If),
        b"i8" => Some(Token::I8),
        b"u8" => Some(Token::U8),

        b"f32" => Some(Token::F32),
        b"f64" => Some(Token::F64),
        b"for" => Some(Token::For),
        b"i16" => Some(Token::I16),
        b"i32" => Some(Token::I32),
        b"i64" => Some(Token::I64),
        b"let" => Some(Token::Let),
        b"map" => Some(Token::Map),
        b"mod" => Some(Token::Mod),
        b"mut" => Some(Token::Mut),
        b"pub" => Some(Token::Pub),
        b"str" => Some(Token::Str),
        b"u16" => Some(Token::U16),
        b"u32" => Some(Token::U32),
        b"u64" => Some(Token::U64),
        b"use" => Some(Token::Use),

        b"Self" => Some(Token::SelfType),
        b"bool" => Some(Token::Bool),
        b"cell" => Some(Token::Cell),
        b"char" => Some(Token::Char),
        b"else" => Some(Token::Else),
        b"enum" => Some(Token::Enum),
        b"impl" => Some(Token::Impl),
        b"i128" => Some(Token::I128),
        b"loop" => Some(Token::Loop),
        b"self" => Some(Token::SelfValue),
        b"true" => Some(Token::True),
        b"type" => Some(Token::Type),
        b"u128" => Some(Token::U128),

        b"async" => Some(Token::Async),
        b"break" => Some(Token::Break),
        b"const" => Some(Token::Const),
        b"false" => Some(Token::False),
        b"isize" => Some(Token::ISize),
        b"trait" => Some(Token::Trait),
        b"usize" => Some(Token::USize),
        b"where" => Some(Token::Where),
        b"while" => Some(Token::While),

        b"return" => Some(Token::Return),
        b"struct" => Some(Token::Struct),

        b"Infinity" => Some(Token::Infinity),

        _ => None,
    }
}

#[inline(always)]
fn decode_utf8_code_point(first: u8, tail: &[u8]) -> char {
    if first < 128 {
        return first as char;
    }

    if first & 0xE0 == 0xC0 {
        let bytes = ((first as u32 & 0x1F) << 6) | (tail[0] as u32 & 0x3F);

        return char::from_u32(bytes).unwrap_or_default();
    }

    if first & 0xF0 == 0xE0 {
        let bytes = ((first as u32 & 0x0F) << 12)
            | ((tail[0] as u32 & 0x3F) << 6)
            | (tail[1] as u32 & 0x3F);

        return char::from_u32(bytes).unwrap_or_default();
    }

    let bytes = ((first as u32 & 0x07) << 18)
        | ((tail[0] as u32 & 0x3F) << 12)
        | ((tail[1] as u32 & 0x3F) << 6)
        | (tail[2] as u32 & 0x3F);

    char::from_u32(bytes).unwrap_or_default()
}

#[derive(Clone, Copy)]
struct Utf8Class(u8);

impl Utf8Class {
    const CONTROL: Self = Self(0);
    const WHITESPACE: Self = Self(1);
    const OPERATOR_OR_PUNCTUATION: Self = Self(2);
    const DIGIT: Self = Self(4);
    const ALPHABETICAL: Self = Self(8);
    const UNDERSCORE: Self = Self(16);
    const NON_ASCII: Self = Self(32);

    #[inline(always)]
    fn is_ascii(&self) -> bool {
        (self.0 & Self::NON_ASCII.0) == 0
    }

    #[inline(always)]
    fn is_whitespace(&self) -> bool {
        (self.0 & Self::WHITESPACE.0) != 0
    }

    #[inline(always)]
    fn is_operator_or_punctuation(&self) -> bool {
        (self.0 & Self::OPERATOR_OR_PUNCTUATION.0) != 0
    }

    #[inline(always)]
    fn _is_digit(&self) -> bool {
        (self.0 & Self::DIGIT.0) != 0
    }

    #[inline(always)]
    fn is_alphabetical(&self) -> bool {
        (self.0 & Self::ALPHABETICAL.0) != 0
    }

    #[inline(always)]
    fn is_underscore(&self) -> bool {
        (self.0 & Self::UNDERSCORE.0) != 0
    }
}

const ASCII_CLASSES: [Utf8Class; 128] = {
    let mut classes = [Utf8Class(0); 128];
    let mut index = 0;

    while index < 128 {
        let character = index as u8 as char;

        match character {
            '0'..='9' => classes[index] = Utf8Class::DIGIT,
            'A'..='Z' | 'a'..='z' => classes[index] = Utf8Class::ALPHABETICAL,
            ' ' | '\t' | '\n' | '\r' => classes[index] = Utf8Class::WHITESPACE,
            '!' | '"' | '#' | '$' | '%' | '&' | '\'' | '(' | ')' | '*' | '+' | ',' | '-' | '.'
            | '/' | ':' | ';' | '<' | '=' | '>' | '?' | '@' | '[' | '\\' | ']' | '^' | '`'
            | '{' | '|' | '}' | '~' => classes[index] = Utf8Class::OPERATOR_OR_PUNCTUATION,
            '_' => classes[index] = Utf8Class::UNDERSCORE,
            '\0'..='\u{8}'
            | '\u{b}'
            | '\u{c}'
            | '\u{e}'..='\u{1f}'
            | '\u{7f}'..='\u{d7ff}'
            | '\u{e000}'..='\u{10ffff}' => classes[index] = Utf8Class::CONTROL,
        }

        index += 1;
    }

    classes
};

trait Utf8Byte {
    fn utf8_width(self) -> usize;
    fn class(self) -> Utf8Class;
}

impl Utf8Byte for u8 {
    #[inline(always)]
    fn utf8_width(self) -> usize {
        UTF8_CHAR_WIDTHS[self as usize] as usize
    }

    #[inline(always)]
    fn class(self) -> Utf8Class {
        if self < 128 {
            ASCII_CLASSES[self as usize]
        } else {
            Utf8Class::NON_ASCII
        }
    }
}

// https://tools.ietf.org/html/rfc3629
const UTF8_CHAR_WIDTHS: &[u8; 256] = &[
    // 1  2  3  4  5  6  7  8  9  A  B  C  D  E  F
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 0
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 1
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 2
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 3
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 4
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 5
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 6
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, // 7
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 8
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 9
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // A
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // B
    0, 0, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // C
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, // D
    3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, // E
    4, 4, 4, 4, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // F
];
