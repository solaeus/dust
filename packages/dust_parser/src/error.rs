use dust_lexer::token::Token;
use dust_source::Position;
use dust_syntax::node::SyntaxKind;

#[derive(Debug)]
pub enum ParseError {
    ExpectedToken {
        found: Token,
        expected: Token,
        position: Position,
    },
    ExpectedMultipleTokens {
        found: Token,
        expected: &'static [Token],
        position: Position,
    },
    ExpectedItem {
        found: SyntaxKind,
        position: Position,
    },
    ExpectedExpression {
        found: Option<SyntaxKind>,
        position: Position,
    },
    InvalidUtf8 {
        position: Position,
    },
    UnexpectedToken {
        found: Token,
        position: Position,
    },
}
