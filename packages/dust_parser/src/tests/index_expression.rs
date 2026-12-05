use crate::parse;
use dust_source::Span;

use crate::{
    function_wrapper,
    syntax::{SyntaxId, node::SyntaxKind::*},
};

#[test]
fn index_expression() {
    let (syntax_tree, errors) = parse(function_wrapper!("x[0]"));

    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(
        syntax_tree.sort_nodes(),
        [
            Root.with_single_child(Span::new(0, 22), SyntaxId(7)),
            FunctionItem.with_binary_children(Span::new(0, 22), SyntaxId(1), SyntaxId(6)),
            SimplePath.empty(Span::new(3, 7)),
            BlockExpression.with_single_child(Span::new(10, 22), SyntaxId(5)),
            IndexExpression.with_binary_children(Span::new(16, 20), SyntaxId(3), SyntaxId(4)),
            PathExpression.with_single_child(Span::new(16, 17), SyntaxId(2)),
            PathSegment.empty(Span::new(16, 17)),
            IntegerExpression.empty(Span::new(18, 19)),
        ]
    );
}
