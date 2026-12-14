use dust_lexer::token::Token;
use dust_syntax::node::SyntaxNode;

use crate::{Parser, error::ParseError};

pub type PrefixParser<'a, E> = fn(&mut Parser<'a, E>) -> Result<SyntaxNode, ParseError>;
pub type InfixParser<'a, E> = fn(&mut Parser<'a, E>, SyntaxNode) -> Result<SyntaxNode, ParseError>;

/// Pratt parsing rule for a single token.
///
/// Each token has a prefix parsing function and an optional infix parsing function associated with
/// it. The [`Precedence`][] determines the order of operations when parsing infix operators and the
/// [`Associativity`][] determines how operators of the same precedence are grouped.
#[derive(Debug)]
pub struct ParseRule<'a, E> {
    pub prefix: PrefixParser<'a, E>,
    pub infix: Option<InfixParser<'a, E>>,
    pub precedence: Precedence,
    pub associativity: Associativity,
}

impl<'a, E> From<Token> for ParseRule<'a, E>
where
    E: From<ParseError> + 'a,
{
    fn from(token: Token) -> Self {
        match token {
            Token::Ampersand => ParseRule {
                prefix: Parser::parse_prefix_reference_operator,
                infix: None,
                precedence: Precedence::Reference,
                associativity: Associativity::Left,
            },
            Token::ArrowThin => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::As => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_as_keyword),
                precedence: Precedence::PrimaryMath,
                associativity: Associativity::Left,
            },
            Token::Asterisk => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::PrimaryMath,
                associativity: Associativity::Left,
            },
            Token::AsteriskEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Assignment,
                associativity: Associativity::Right,
            },
            Token::Async => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Bang => ParseRule {
                prefix: Parser::parse_prefix_unary_operator,
                infix: None,
                precedence: Precedence::Unary,
                associativity: Associativity::Left,
            },
            Token::BangEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Comparison,
                associativity: Associativity::Left,
            },
            Token::BlockComment => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Bool => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Break => ParseRule {
                prefix: Parser::parse_prefix_break_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Caret => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Exponent,
                associativity: Associativity::Right,
            },
            Token::CaretEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Assignment,
                associativity: Associativity::Right,
            },
            Token::Cell => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Char => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::CharacterLiteral => ParseRule {
                prefix: Parser::parse_prefix_character,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Colon => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Comma => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Const => ParseRule {
                prefix: Parser::parse_prefix_const_keyword,
                infix: None,
                precedence: Precedence::Assignment,
                associativity: Associativity::Left,
            },
            Token::Dot => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_dot_operator),
                precedence: Precedence::CallOrIndex,
                associativity: Associativity::Left,
            },
            Token::DoubleAmpersand => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Logic,
                associativity: Associativity::Left,
            },
            Token::DoubleColon => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::DoubleDot => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Range,
                associativity: Associativity::Left,
            },
            Token::DoubleDotEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Range,
                associativity: Associativity::Left,
            },
            Token::DoubleEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Comparison,
                associativity: Associativity::Left,
            },
            Token::DoublePipe => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Logic,
                associativity: Associativity::Left,
            },
            Token::Else => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Enum => ParseRule {
                prefix: Parser::parse_prefix_enum_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Equal => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_assignment_operator),
                precedence: Precedence::Assignment,
                associativity: Associativity::Right,
            },
            Token::F32 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::F64 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::False => ParseRule {
                prefix: Parser::parse_prefix_boolean,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::FloatLiteral => ParseRule {
                prefix: Parser::parse_prefix_float,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Fn => ParseRule {
                prefix: Parser::parse_prefix_fn_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::For => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Greater => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Comparison,
                associativity: Associativity::Left,
            },
            Token::GreaterEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Comparison,
                associativity: Associativity::Left,
            },
            Token::HexIntegerLiteral => ParseRule {
                prefix: Parser::parse_prefix_hexadecimal_integer,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::I128 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::I16 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::I32 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::I64 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::I8 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::ISize => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Identifier => ParseRule {
                prefix: Parser::parse_prefix_identifier,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::If => ParseRule {
                prefix: Parser::parse_prefix_if_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Impl => ParseRule {
                prefix: Parser::parse_prefix_impl_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Infinity => ParseRule {
                prefix: Parser::parse_prefix_float,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::InnerBlockDocComment => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::InnerLineDocComment => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::IntegerLiteral => ParseRule {
                prefix: Parser::parse_prefix_integer,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::LeftCurlyBrace => ParseRule {
                prefix: Parser::parse_prefix_left_brace,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::LeftParenthesis => ParseRule {
                prefix: Parser::parse_prefix_left_parenthesis,
                infix: Some(Parser::parse_infix_left_parenthesis),
                precedence: Precedence::CallOrIndex,
                associativity: Associativity::Left,
            },
            Token::LeftSquareBracket => ParseRule {
                prefix: Parser::parse_prefix_left_bracket,
                infix: Some(Parser::parse_infix_left_bracket),
                precedence: Precedence::CallOrIndex,
                associativity: Associativity::Left,
            },
            Token::Less => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Comparison,
                associativity: Associativity::Left,
            },
            Token::LessEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Comparison,
                associativity: Associativity::Left,
            },
            Token::Let => ParseRule {
                prefix: Parser::parse_prefix_let_keyword,
                infix: None,
                precedence: Precedence::Assignment,
                associativity: Associativity::Left,
            },
            Token::LineComment => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Loop => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Map => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Minus => ParseRule {
                prefix: Parser::parse_prefix_unary_operator,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::SecondaryMath,
                associativity: Associativity::Left,
            },
            Token::MinusEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Assignment,
                associativity: Associativity::Right,
            },
            Token::Mod => ParseRule {
                prefix: Parser::parse_prefix_mod_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Mut => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::OuterBlockDocComment => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::OuterLineDocComment => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Percent => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::PrimaryMath,
                associativity: Associativity::Left,
            },
            Token::PercentEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Assignment,
                associativity: Associativity::Right,
            },
            Token::Plus => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::SecondaryMath,
                associativity: Associativity::Left,
            },
            Token::PlusEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Assignment,
                associativity: Associativity::Right,
            },
            Token::Pub => ParseRule {
                prefix: Parser::parse_prefix_pub_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Return => ParseRule {
                prefix: Parser::parse_prefix_return_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::RightCurlyBrace => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::RightParenthesis => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::RightSquareBracket => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::SelfType => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::SelfValue => ParseRule {
                prefix: Parser::parse_prefix_self_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Semicolon => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_semicolon),
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Slash => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::PrimaryMath,
                associativity: Associativity::Left,
            },
            Token::SlashEqual => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: Some(Parser::parse_infix_binary_operator),
                precedence: Precedence::Assignment,
                associativity: Associativity::Right,
            },
            Token::Str => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::StringLiteral => ParseRule {
                prefix: Parser::parse_prefix_string,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Struct => ParseRule {
                prefix: Parser::parse_prefix_struct_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Trait => ParseRule {
                prefix: Parser::parse_prefix_trait_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::True => ParseRule {
                prefix: Parser::parse_prefix_boolean,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Type => ParseRule {
                prefix: Parser::parse_prefix_type_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::U128 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::U16 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::U32 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::U64 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::U8 => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::USize => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Unknown => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Use => ParseRule {
                prefix: Parser::parse_prefix_use_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::Where => ParseRule {
                prefix: Parser::parse_unexpected,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
            Token::While => ParseRule {
                prefix: Parser::parse_prefix_while_keyword,
                infix: None,
                precedence: Precedence::None,
                associativity: Associativity::Left,
            },
        }
    }
}

#[derive(Debug)]
pub enum Associativity {
    Left,
    Right,
}

#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Precedence {
    Primary = 13,
    Path = 12,
    CallOrIndex = 11,
    Unary = 10,
    AsKeyword = 9,
    PrimaryMath = 8,
    SecondaryMath = 7,
    Reference = 6,
    Exponent = 5,
    Comparison = 4,
    Logic = 3,
    Range = 2,
    Assignment = 1,
    None = 0,
}

impl Precedence {
    pub fn increment(&self) -> Self {
        match self {
            Precedence::None => Precedence::Assignment,
            Precedence::Assignment => Precedence::Range,
            Precedence::Range => Precedence::Logic,
            Precedence::Logic => Precedence::Comparison,
            Precedence::Comparison => Precedence::Exponent,
            Precedence::Exponent => Precedence::Reference,
            Precedence::Reference => Precedence::SecondaryMath,
            Precedence::SecondaryMath => Precedence::PrimaryMath,
            Precedence::PrimaryMath => Precedence::AsKeyword,
            Precedence::AsKeyword => Precedence::Unary,
            Precedence::Unary => Precedence::CallOrIndex,
            Precedence::CallOrIndex => Precedence::Path,
            Precedence::Path => Precedence::Primary,
            Precedence::Primary => Precedence::Primary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_increment() {
        let mut precedence = Precedence::None;

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::Assignment);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::Range);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::Logic);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::Comparison);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::Exponent);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::Reference);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::SecondaryMath);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::PrimaryMath);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::AsKeyword);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::Unary);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::CallOrIndex);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::Path);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::Primary);

        precedence = precedence.increment();
        assert_eq!(precedence, Precedence::Primary);
    }
}
