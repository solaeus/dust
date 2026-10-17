use crate::{
    parser::parse,
    sources::Span,
    syntax::{
        SyntaxId,
        node::{SyntaxChildren, SyntaxFlags, SyntaxKind::*},
    },
};

#[test]
fn empty() {
    let (syntax_tree, errors) = parse("impl Foo {}");

    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(
        syntax_tree.sort_nodes(),
        [
            Root.with_single_child(Span::new(0, 11), SyntaxId(4)),
            ImplItem.with_binary_children(Span::new(0, 11), SyntaxId(2), SyntaxId(3)),
            TypePath.with_single_child(Span::new(5, 8), SyntaxId(1)),
            PathSegment.empty(Span::new(5, 8)),
            ImplBody.empty(Span::new(9, 11)),
        ]
    );
}

#[test]
fn with_function() {
    let (syntax_tree, errors) = parse("impl Foo { fn bar(self) {} }");

    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(
        syntax_tree.sort_nodes(),
        [
            Root.with_single_child(Span::new(0, 28), SyntaxId(10)),
            ImplItem.with_binary_children(Span::new(0, 28), SyntaxId(2), SyntaxId(9)),
            TypePath.with_single_child(Span::new(5, 8), SyntaxId(1)),
            PathSegment.empty(Span::new(5, 8)),
            ImplBody.with_single_child(Span::new(9, 28), SyntaxId(8)),
            FunctionItem
                .with_children(Span::new(11, 26), SyntaxChildren::new(0, 3))
                .with_flags(SyntaxFlags::VALUE_PARAMETERS),
            SimplePath.empty(Span::new(14, 17)),
            ValueParameters.with_single_child(Span::new(17, 23), SyntaxId(5)),
            ValueParameter.with_single_child(Span::new(18, 22), SyntaxId(4)),
            SelfParameter.empty(Span::new(18, 22)),
            BlockExpression.empty(Span::new(24, 26)),
        ]
    );
}

#[test]
fn with_pub_function() {
    let (syntax_tree, errors) = parse("impl Foo { pub fn bar(self) {} }");

    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(
        syntax_tree.sort_nodes(),
        [
            Root.with_single_child(Span::new(0, 32), SyntaxId(10)),
            ImplItem.with_binary_children(Span::new(0, 32), SyntaxId(2), SyntaxId(9)),
            TypePath.with_single_child(Span::new(5, 8), SyntaxId(1)),
            PathSegment.empty(Span::new(5, 8)),
            ImplBody.with_single_child(Span::new(9, 32), SyntaxId(8)),
            FunctionItem
                .with_children(Span::new(15, 30), SyntaxChildren::new(0, 3))
                .with_flags(SyntaxFlags::PUBLIC.and(SyntaxFlags::VALUE_PARAMETERS)),
            SimplePath.empty(Span::new(18, 21)),
            ValueParameters.with_single_child(Span::new(21, 27), SyntaxId(5)),
            ValueParameter.with_single_child(Span::new(22, 26), SyntaxId(4)),
            SelfParameter.empty(Span::new(22, 26)),
            BlockExpression.empty(Span::new(28, 30)),
        ]
    );
}

#[test]
fn trait_impl() {
    let (syntax_tree, errors) = parse("impl Bar for Foo {}");

    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(
        syntax_tree.sort_nodes(),
        [
            Root.with_single_child(Span::new(0, 19), SyntaxId(6)),
            ImplItem
                .with_children(Span::new(0, 19), SyntaxChildren::new(0, 3))
                .with_flags(SyntaxFlags::TYPE_NAME),
            Path.with_single_child(Span::new(5, 8), SyntaxId(1)),
            PathSegment.empty(Span::new(5, 8)),
            TypePath.with_single_child(Span::new(13, 16), SyntaxId(3)),
            PathSegment.empty(Span::new(13, 16)),
            ImplBody.empty(Span::new(17, 19)),
        ]
    );
}

#[test]
fn with_where_clause() {
    let (syntax_tree, errors) = parse("impl Foo where Foo: Bar {}");

    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(
        syntax_tree.sort_nodes(),
        [
            Root.with_single_child(Span::new(0, 26), SyntaxId(11)),
            ImplItem
                .with_children(Span::new(0, 26), SyntaxChildren::new(0, 3))
                .with_flags(SyntaxFlags::WHERE_CLAUSE),
            TypePath.with_single_child(Span::new(5, 8), SyntaxId(1)),
            PathSegment.empty(Span::new(5, 8)),
            WhereClause.with_single_child(Span::new(9, 23), SyntaxId(8)),
            WherePredicate.with_binary_children(Span::new(15, 23), SyntaxId(4), SyntaxId(7)),
            TypePath.with_single_child(Span::new(15, 18), SyntaxId(3)),
            PathSegment.empty(Span::new(15, 18)),
            TraitBounds.with_single_child(Span::new(20, 23), SyntaxId(6)),
            Path.with_single_child(Span::new(20, 23), SyntaxId(5)),
            PathSegment.empty(Span::new(20, 23)),
            ImplBody.empty(Span::new(24, 26)),
        ]
    );
}
