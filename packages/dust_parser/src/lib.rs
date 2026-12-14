pub mod error;
mod parse_rule;

use std::mem::replace;

use dust_lexer::{Lexer, token::Token};
use dust_source::{Position, SourceId, Span};
use dust_syntax::{
    SyntaxId,
    node::{
        SyntaxChildren, SyntaxChildrenKind, SyntaxFlags,
        SyntaxKind::{self, ReferenceExpression},
        SyntaxNode,
    },
    tree::{SyntaxTree, SyntaxTreeBuilder},
};
use tracing::{debug, trace};

use crate::{
    error::ParseError,
    parse_rule::{Associativity, ParseRule, Precedence},
};

pub fn parse(source_code: &str) -> (SyntaxTree, Vec<ParseError>) {
    let lexer = Lexer::validated(source_code);
    let mut errors = Vec::new();
    let parser = Parser::new(SourceId::MAIN, lexer, &mut errors);
    let syntax_tree = parser.parse();

    (syntax_tree, errors)
}

pub struct Parser<'a, E = ParseError> {
    lexer: Lexer<'a>,

    current_token: Token,
    current_span: Span,
    previous_token: Token,
    previous_span: Span,

    tree: SyntaxTreeBuilder,
    child_buffer: Vec<SyntaxId>,

    errors: &'a mut Vec<E>,
}

impl<'a, E> Parser<'a, E>
where
    E: From<ParseError> + 'a,
{
    pub fn new(source_id: SourceId, lexer: Lexer<'a>, errors: &'a mut Vec<E>) -> Self {
        Self {
            lexer,
            current_token: Token::Unknown,
            current_span: Span::empty(),
            previous_token: Token::Unknown,
            previous_span: Span::empty(),
            tree: SyntaxTreeBuilder::new(source_id),
            child_buffer: Vec::with_capacity(16),
            errors,
        }
    }

    pub fn parse(mut self) -> SyntaxTree {
        self.advance();

        let _root_id = self.tree.add_node(SyntaxKind::Root.empty(Span::empty()));

        debug_assert_eq!(_root_id, SyntaxId::ROOT);

        match self.parse_root() {
            Ok(root_node) => {
                self.tree.replace_node(SyntaxId::ROOT, root_node);
            }
            Err(error) => self.errors.push(E::from(error)),
        }

        self.tree.build()
    }

    fn create_node(
        &mut self,
        kind: SyntaxKind,
        flags: SyntaxFlags,
        span: Span,
        children_start: usize,
    ) -> SyntaxNode {
        let mut child_ids = self.child_buffer.drain(children_start..);

        let (children, children_kind) = match child_ids.len() {
            0 => (SyntaxChildren::empty(), SyntaxChildrenKind::None),
            1 => {
                // SAFETY: Length is 1
                let child_id = unsafe { child_ids.next().unwrap_unchecked() };

                (
                    SyntaxChildren::from_id(child_id),
                    SyntaxChildrenKind::Single,
                )
            }
            2 => {
                // SAFETY: Length is 2
                let (left, right) = unsafe {
                    (
                        child_ids.next().unwrap_unchecked(),
                        child_ids.next().unwrap_unchecked(),
                    )
                };

                (
                    SyntaxChildren::from_ids(left, right),
                    SyntaxChildrenKind::Binary,
                )
            }
            _ => {
                let children = self.tree.add_children(child_ids);

                (children, SyntaxChildrenKind::Many)
            }
        };

        SyntaxNode {
            kind,
            children,
            children_kind,
            flags,
            span,
        }
    }

    fn current_position(&self) -> Position {
        Position::new(self.tree.source_id, self.current_span)
    }

    fn pratt(&mut self, minimum_precedence: Precedence) -> Result<SyntaxNode, ParseError> {
        let prefix_rule = ParseRule::from(self.current_token);
        let mut node = (prefix_rule.prefix)(self)?;
        let mut infix_rule = ParseRule::from(self.current_token);

        while let Some(infix_parser) = infix_rule.infix
            && minimum_precedence <= infix_rule.precedence
            && self.previous_token != Token::Semicolon
        {
            node = infix_parser(self, node)?;
            infix_rule = ParseRule::from(self.current_token);
        }

        Ok(node)
    }

    fn advance(&mut self) {
        if let Some(index) = self.lexer.error_index() {
            let position =
                Position::new(self.tree.source_id, Span::new(index as u32, index as u32));

            self.recover(ParseError::InvalidUtf8 { position }, 0);
        }

        if let Some((next_token, next_span)) = self.lexer.next() {
            trace!("Parsing {}", next_token);

            self.previous_token = replace(&mut self.current_token, next_token);
            self.previous_span = replace(&mut self.current_span, next_span);
        } else {
            self.previous_token = replace(&mut self.current_token, Token::Unknown);
            self.previous_span = replace(&mut self.current_span, Span::empty());
        }
    }

    fn recover(&mut self, error: ParseError, children_start: usize) {
        debug!(
            "Encountered an error, on {} at {}",
            self.current_token, self.current_span
        );

        self.errors.push(E::from(error));
        self.child_buffer.truncate(children_start);
        self.advance();

        while !self.is_eof() {
            match self.current_token {
                Token::Semicolon | Token::RightCurlyBrace => {
                    self.advance();

                    break;
                }
                Token::Pub
                | Token::Mod
                | Token::Use
                | Token::Fn
                | Token::Struct
                | Token::Enum
                | Token::Let
                | Token::Unknown => break,
                _ => self.advance(),
            }
        }

        debug!(
            "Recovered from an error, now on {} at {}",
            self.current_token, self.current_span
        );
    }

    fn is_eof(&self) -> bool {
        self.lexer.is_eof()
    }

    fn allow(&mut self, allowed: Token) -> bool {
        if self.is_eof() {
            return true;
        }

        let allowed = self.current_token == allowed;

        if allowed {
            self.advance();
        }

        allowed
    }

    fn expect(&mut self, expected: Token) -> Result<(), ParseError> {
        if self.current_token != expected {
            return Err(ParseError::ExpectedToken {
                expected,
                found: self.current_token,
                position: self.current_position(),
            });
        }

        self.advance();

        Ok(())
    }

    fn check(&self, expected: Token) -> Result<(), ParseError> {
        if self.current_token != expected {
            return Err(ParseError::ExpectedToken {
                expected,
                found: self.current_token,
                position: self.current_position(),
            });
        }

        Ok(())
    }

    fn parse_unexpected(&mut self) -> Result<SyntaxNode, ParseError> {
        Err(ParseError::UnexpectedToken {
            found: self.current_token,
            position: self.current_position(),
        })
    }

    fn parse_item(&mut self) -> Result<SyntaxNode, ParseError> {
        match self.pratt(Precedence::None) {
            Ok(node) if node.kind.is_item() => Ok(node),
            Ok(node) => Err(ParseError::ExpectedItem {
                found: node.kind,
                position: Position::new(self.tree.source_id, node.span),
            }),
            Err(error) => Err(error),
        }
    }

    fn parse_expression(&mut self) -> Result<SyntaxNode, ParseError> {
        match self.pratt(Precedence::None) {
            Ok(node) if node.kind.is_expression() => Ok(node),
            Ok(node) => Err(ParseError::ExpectedExpression {
                found: Some(node.kind),
                position: Position::new(self.tree.source_id, node.span),
            }),
            Err(error) => Err(error),
        }
    }

    fn parse_sub_expression(&mut self, precedence: Precedence) -> Result<SyntaxNode, ParseError> {
        match self.pratt(precedence) {
            Ok(node) if node.kind.is_expression() => Ok(node),
            Ok(node) => Err(ParseError::ExpectedExpression {
                found: Some(node.kind),
                position: Position::new(self.tree.source_id, node.span),
            }),
            Err(error) => Err(error),
        }
    }

    fn parse_root(&mut self) -> Result<SyntaxNode, ParseError> {
        while !self.is_eof() {
            match self.parse_item() {
                Ok(child) => {
                    let child_id = self.tree.add_node(child);

                    self.child_buffer.push(child_id);
                }
                Err(error) => self.recover(error, 0),
            }
        }

        let root_node = self.create_node(
            SyntaxKind::Root,
            SyntaxFlags::default(),
            Span::new(0, self.previous_span.end()),
            0,
        );

        Ok(root_node)
    }

    fn parse_prefix_pub_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        self.advance();

        match self.current_token {
            Token::Mod => {
                let mut mod_node = self.parse_prefix_mod_keyword()?;

                mod_node.flags.set_flag(SyntaxFlags::PUBLIC);

                Ok(mod_node)
            }
            Token::Use => {
                let mut use_node = self.parse_prefix_use_keyword()?;

                use_node.flags.set_flag(SyntaxFlags::PUBLIC);

                Ok(use_node)
            }
            Token::Fn => {
                let mut function_node = self.parse_prefix_fn_keyword()?;

                function_node.flags.set_flag(SyntaxFlags::PUBLIC);

                Ok(function_node)
            }
            Token::Struct => {
                let mut struct_node = self.parse_prefix_struct_keyword()?;

                struct_node.flags.set_flag(SyntaxFlags::PUBLIC);

                Ok(struct_node)
            }
            Token::Enum => {
                let mut enum_node = self.parse_prefix_enum_keyword()?;

                enum_node.flags.set_flag(SyntaxFlags::PUBLIC);

                Ok(enum_node)
            }
            Token::Const => {
                let mut const_node = self.parse_prefix_const_keyword()?;

                const_node.flags.set_flag(SyntaxFlags::PUBLIC);

                Ok(const_node)
            }
            Token::Trait => {
                let mut trait_node = self.parse_prefix_trait_keyword()?;

                trait_node.flags.set_flag(SyntaxFlags::PUBLIC);

                Ok(trait_node)
            }
            Token::Type => {
                let mut type_node = self.parse_prefix_type_keyword()?;

                type_node.flags.set_flag(SyntaxFlags::PUBLIC);

                Ok(type_node)
            }
            Token::Impl => {
                let mut impl_node = self.parse_prefix_impl_keyword()?;

                impl_node.flags.set_flag(SyntaxFlags::PUBLIC);

                Ok(impl_node)
            }
            _ => Err(ParseError::ExpectedMultipleTokens {
                expected: &[
                    Token::Mod,
                    Token::Use,
                    Token::Fn,
                    Token::Struct,
                    Token::Enum,
                    Token::Const,
                    Token::Trait,
                    Token::Type,
                    Token::Impl,
                ],
                found: self.current_token,
                position: self.current_position(),
            }),
        }
    }

    fn parse_prefix_mod_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let module_name_node = self.expect_simple_path()?;
        let module_name_id = self.tree.add_node(module_name_node);

        match self.current_token {
            Token::Semicolon => {
                self.advance();

                Ok(SyntaxKind::ModItem
                    .with_single_child(Span::new(start, self.previous_span.end()), module_name_id))
            }
            Token::LeftCurlyBrace => {
                self.advance();

                let body_start = self.previous_span.start();
                let body_children_start = self.child_buffer.len();

                while !self.allow(Token::RightCurlyBrace) {
                    match self.parse_item() {
                        Ok(child) => {
                            let child_id = self.tree.add_node(child);

                            self.child_buffer.push(child_id);
                        }
                        Err(error) => self.recover(error, body_children_start),
                    }
                }

                let span = Span::new(body_start, self.previous_span.end());
                let module_body = self.create_node(
                    SyntaxKind::ModuleBody,
                    SyntaxFlags::default(),
                    span,
                    body_children_start,
                );
                let module_body_id = self.tree.add_node(module_body);

                Ok(SyntaxKind::ModItem.with_binary_children(
                    Span::new(start, self.previous_span.end()),
                    module_name_id,
                    module_body_id,
                ))
            }
            _ => Err(ParseError::ExpectedMultipleTokens {
                expected: &[Token::Semicolon, Token::LeftCurlyBrace],
                found: self.current_token,
                position: self.current_position(),
            }),
        }
    }

    fn parse_prefix_use_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let path_node = self.expect_path()?;
        let path_id = self.tree.add_node(path_node);

        self.expect(Token::Semicolon)?;

        Ok(SyntaxKind::UseItem
            .with_single_child(Span::new(start, self.previous_span.end()), path_id))
    }

    fn parse_prefix_struct_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let children_start = self.child_buffer.len();
        let mut struct_flags = SyntaxFlags::default();

        let path_node = self.expect_simple_path()?;
        let path_id = self.tree.add_node(path_node);

        self.child_buffer.push(path_id);

        if let Some(type_parameters_node) = self.allow_type_parameters()? {
            let type_parameters_id = self.tree.add_node(type_parameters_node);

            self.child_buffer.push(type_parameters_id);
            struct_flags.set_flag(SyntaxFlags::TYPE_PARAMETERS);
        }

        if let Some(where_clause_node) = self.allow_where_clause(false)? {
            let where_clause_id = self.tree.add_node(where_clause_node);

            self.child_buffer.push(where_clause_id);
            struct_flags.set_flag(SyntaxFlags::WHERE_CLAUSE);
        }

        match self.current_token {
            Token::LeftCurlyBrace => {
                let fields_node = self.parse_named_fields_declaration()?;
                let fields_id = self.tree.add_node(fields_node);

                self.child_buffer.push(fields_id);
                struct_flags.set_flag(SyntaxFlags::FIELDS);
            }
            Token::LeftParenthesis => {
                let fields_node = self.parse_tuple_fields()?;
                let fields_id = self.tree.add_node(fields_node);

                self.child_buffer.push(fields_id);
                struct_flags.set_flag(SyntaxFlags::FIELDS);

                self.expect(Token::Semicolon)?;
            }
            Token::Semicolon => {
                self.advance();
            }
            _ => {
                return Err(ParseError::ExpectedMultipleTokens {
                    expected: &[
                        Token::LeftCurlyBrace,
                        Token::LeftParenthesis,
                        Token::Semicolon,
                    ],
                    found: self.current_token,
                    position: self.current_position(),
                });
            }
        }

        Ok(self.create_node(
            SyntaxKind::StructItem,
            struct_flags,
            Span::new(start, self.previous_span.end()),
            children_start,
        ))
    }

    fn parse_named_fields_declaration(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let children_start = self.child_buffer.len();

        while !self.allow(Token::RightCurlyBrace) {
            let is_public = self.allow(Token::Pub);

            let mut field_name_node = self.expect_simple_path()?;
            if is_public {
                field_name_node.flags.set_flag(SyntaxFlags::PUBLIC);
            }
            let field_name_id = self.tree.add_node(field_name_node);

            self.expect(Token::Colon)?;

            let field_type_node = self.parse_type()?;
            let field_type_id = self.tree.add_node(field_type_node);

            self.child_buffer.push(field_name_id);
            self.child_buffer.push(field_type_id);

            match self.current_token {
                Token::Comma => self.advance(),
                Token::RightCurlyBrace => {}
                _ => {
                    return Err(ParseError::ExpectedMultipleTokens {
                        expected: &[Token::Comma, Token::RightCurlyBrace],
                        found: self.current_token,
                        position: self.current_position(),
                    });
                }
            }
        }

        Ok(self.create_node(
            SyntaxKind::NamedFields,
            SyntaxFlags::default(),
            Span::new(start, self.previous_span.end()),
            children_start,
        ))
    }

    fn parse_tuple_fields(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let children_start = self.child_buffer.len();

        while !self.allow(Token::RightParenthesis) {
            let is_public = self.allow(Token::Pub);
            let mut field_type_node = self.parse_type()?;
            if is_public {
                field_type_node.flags.set_flag(SyntaxFlags::PUBLIC);
            }
            let field_type_id = self.tree.add_node(field_type_node);

            self.child_buffer.push(field_type_id);

            match self.current_token {
                Token::Comma => self.advance(),
                Token::RightParenthesis => {}
                _ => {
                    return Err(ParseError::ExpectedMultipleTokens {
                        expected: &[Token::Comma, Token::RightParenthesis],
                        found: self.current_token,
                        position: self.current_position(),
                    });
                }
            }
        }

        Ok(self.create_node(
            SyntaxKind::TupleFields,
            SyntaxFlags::default(),
            Span::new(start, self.previous_span.end()),
            children_start,
        ))
    }

    fn parse_prefix_enum_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let enum_children_start = self.child_buffer.len();
        let mut enum_flags = SyntaxFlags::default();

        let name_node = self.expect_simple_path()?;
        let name_id = self.tree.add_node(name_node);

        self.child_buffer.push(name_id);

        if let Some(type_parameters_node) = self.allow_type_parameters()? {
            let type_parameters_id = self.tree.add_node(type_parameters_node);

            self.child_buffer.push(type_parameters_id);
            enum_flags.set_flag(SyntaxFlags::TYPE_PARAMETERS);
        }

        self.expect(Token::LeftCurlyBrace)?;

        let variants_start = self.previous_span.start();
        let variants_children_start = self.child_buffer.len();

        while !self.allow(Token::RightCurlyBrace) {
            let start = self.current_span.start();

            let path_node = self.expect_simple_path()?;

            match self.current_token {
                Token::Comma => {
                    self.advance();

                    let variant_node = SyntaxKind::EnumUnitVariant.empty(path_node.span);
                    let variant_id = self.tree.add_node(variant_node);

                    self.child_buffer.push(variant_id);
                }
                Token::RightCurlyBrace => {
                    self.advance();

                    let variant_node = SyntaxKind::EnumUnitVariant.empty(path_node.span);
                    let variant_id = self.tree.add_node(variant_node);

                    self.child_buffer.push(variant_id);

                    break;
                }
                Token::LeftParenthesis => {
                    let path_id = self.tree.add_node(path_node);

                    let fields_node = self.parse_tuple_fields()?;
                    let fields_id = self.tree.add_node(fields_node);

                    let variant_node = SyntaxKind::EnumTupleFieldsVariant.with_binary_children(
                        Span::new(start, self.previous_span.end()),
                        path_id,
                        fields_id,
                    );
                    let variant_id = self.tree.add_node(variant_node);

                    self.child_buffer.push(variant_id);
                    self.allow(Token::Comma);
                }
                Token::LeftCurlyBrace => {
                    let path_id = self.tree.add_node(path_node);

                    let fields_node = self.parse_named_fields_declaration()?;
                    let fields_id = self.tree.add_node(fields_node);

                    let variant_node = SyntaxKind::EnumNamedFieldsVariant.with_binary_children(
                        Span::new(start, self.previous_span.end()),
                        path_id,
                        fields_id,
                    );
                    let variant_id = self.tree.add_node(variant_node);

                    self.child_buffer.push(variant_id);
                    self.allow(Token::Comma);
                }
                _ => {
                    return Err(ParseError::ExpectedMultipleTokens {
                        expected: &[
                            Token::Comma,
                            Token::LeftParenthesis,
                            Token::LeftCurlyBrace,
                            Token::RightCurlyBrace,
                        ],
                        found: self.current_token,
                        position: self.current_position(),
                    });
                }
            };
        }

        let variants_node = self.create_node(
            SyntaxKind::EnumVariants,
            SyntaxFlags::default(),
            Span::new(variants_start, self.previous_span.end()),
            variants_children_start,
        );
        let variants_id = self.tree.add_node(variants_node);

        self.child_buffer.push(variants_id);

        Ok(self.create_node(
            SyntaxKind::EnumItem,
            enum_flags,
            Span::new(start, self.previous_span.end()),
            enum_children_start,
        ))
    }

    fn parse_prefix_fn_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let children_start = self.child_buffer.len();

        let name_node = self.expect_simple_path()?;
        let name_id = self.tree.add_node(name_node);

        self.child_buffer.push(name_id);

        let function_flags = self.parse_function_signature(false)?;
        let body_node = self.parse_block_expression()?;
        let body_id = self.tree.add_node(body_node);

        self.child_buffer.push(body_id);

        Ok(self.create_node(
            SyntaxKind::FunctionItem,
            function_flags,
            Span::new(start, self.previous_span.end()),
            children_start,
        ))
    }

    fn parse_function_signature(
        &mut self,
        trait_declaration: bool,
    ) -> Result<SyntaxFlags, ParseError> {
        let mut flags = SyntaxFlags::default();

        if let Some(type_parameters_node) = self.allow_type_parameters()? {
            let type_parameters_id = self.tree.add_node(type_parameters_node);

            self.child_buffer.push(type_parameters_id);
            flags.set_flag(SyntaxFlags::TYPE_PARAMETERS);
        }

        if let Some(value_parameters_node) = self.parse_value_parameters()? {
            let value_parameters_id = self.tree.add_node(value_parameters_node);

            self.child_buffer.push(value_parameters_id);
            flags.set_flag(SyntaxFlags::VALUE_PARAMETERS);
        }

        if self.allow(Token::ArrowThin) {
            let return_type_node = self.parse_type()?;
            let return_type_id = self.tree.add_node(return_type_node);

            self.child_buffer.push(return_type_id);
            flags.set_flag(SyntaxFlags::RETURN_TYPE);
        }

        if let Some(where_clause_node) = self.allow_where_clause(trait_declaration)? {
            let where_clause_id = self.tree.add_node(where_clause_node);

            self.child_buffer.push(where_clause_id);
            flags.set_flag(SyntaxFlags::WHERE_CLAUSE);
        }

        Ok(flags)
    }

    fn parse_block_expression(&mut self) -> Result<SyntaxNode, ParseError> {
        self.check(Token::LeftCurlyBrace)?;
        self.parse_prefix_left_brace()
    }

    fn parse_value_parameters(&mut self) -> Result<Option<SyntaxNode>, ParseError> {
        self.expect(Token::LeftParenthesis)?;

        let start = self.previous_span.start();

        let children_start = self.child_buffer.len();

        let reference = self.allow(Token::Ampersand);
        let self_value = if reference {
            self.expect(Token::SelfValue)?;

            true
        } else {
            self.allow(Token::SelfValue)
        };

        if self_value {
            let self_parameter_node = if reference {
                SyntaxKind::SelfReferenceParameter.empty(Span::new(start, self.previous_span.end()))
            } else {
                SyntaxKind::SelfParameter.empty(self.previous_span)
            };
            let self_parameter_id = self.tree.add_node(self_parameter_node);

            self.child_buffer.push(self_parameter_id);

            let value_parameter_node = self.create_node(
                SyntaxKind::ValueParameter,
                SyntaxFlags::default(),
                self_parameter_node.span,
                children_start,
            );
            let value_parameter_id = self.tree.add_node(value_parameter_node);

            self.child_buffer.push(value_parameter_id);

            if self.current_token != Token::RightParenthesis {
                self.expect(Token::Comma)?;
            }
        }

        while !self.allow(Token::RightParenthesis) {
            let parameter_children_start = self.child_buffer.len();

            let parameter_path_node = self.expect_simple_path()?;
            let parameter_path_id = self.tree.add_node(parameter_path_node);

            self.expect(Token::Colon)?;

            let parameter_type_node_id = self.parse_type()?;
            let parameter_type_id = self.tree.add_node(parameter_type_node_id);

            self.child_buffer.push(parameter_path_id);
            self.child_buffer.push(parameter_type_id);

            let value_parameter_node = self.create_node(
                SyntaxKind::ValueParameter,
                SyntaxFlags::default(),
                Span::new(
                    parameter_path_node.span.start(),
                    parameter_type_node_id.span.end(),
                ),
                parameter_children_start,
            );
            let value_parameter_id = self.tree.add_node(value_parameter_node);

            self.child_buffer.push(value_parameter_id);

            match self.current_token {
                Token::Comma => self.advance(),
                Token::RightParenthesis => {}
                _ => {
                    return Err(ParseError::ExpectedMultipleTokens {
                        expected: &[Token::Comma, Token::RightParenthesis],
                        found: self.current_token,
                        position: self.current_position(),
                    });
                }
            }
        }

        if self.child_buffer.len() > children_start {
            Ok(Some(self.create_node(
                SyntaxKind::ValueParameters,
                SyntaxFlags::default(),
                Span::new(start, self.previous_span.end()),
                children_start,
            )))
        } else {
            Ok(None)
        }
    }

    fn parse_prefix_impl_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        let impl_children_start = self.child_buffer.len();
        let mut impl_flags = SyntaxFlags::default();

        self.advance();

        if let Some(type_parameters_node) = self.allow_type_parameters()? {
            let type_parameters_id = self.tree.add_node(type_parameters_node);

            self.child_buffer.push(type_parameters_id);
            impl_flags.set_flag(SyntaxFlags::TYPE_PARAMETERS);
        }

        let mut first_path_node = self.expect_path()?;

        if let Some(trait_type_arguments_node) = self.allow_type_arguments()? {
            let trait_type_arguments_id = self.tree.add_node(trait_type_arguments_node);

            self.child_buffer.push(trait_type_arguments_id);
            impl_flags.set_flag(SyntaxFlags::TRAIT_TYPE_ARGUMENTS);
        }

        if self.allow(Token::For) {
            let trait_path_id = self.tree.add_node(first_path_node);
            let mut self_type_node = self.expect_path()?;
            self_type_node.kind = SyntaxKind::TypePath;
            let self_type_id = self.tree.add_node(self_type_node);

            self.child_buffer.push(trait_path_id);
            self.child_buffer.push(self_type_id);
            impl_flags.set_flag(SyntaxFlags::TYPE_NAME);
        } else {
            first_path_node.kind = SyntaxKind::TypePath;
            let self_type_id = self.tree.add_node(first_path_node);

            self.child_buffer.push(self_type_id);
        }

        if let Some(type_arguments_node) = self.allow_type_arguments()? {
            let type_arguments_id = self.tree.add_node(type_arguments_node);

            self.child_buffer.push(type_arguments_id);
            impl_flags.set_flag(SyntaxFlags::TYPE_ARGUMENTS);
        }

        if let Some(where_clause_node) = self.allow_where_clause(false)? {
            let where_clause_id = self.tree.add_node(where_clause_node);

            self.child_buffer.push(where_clause_id);
            impl_flags.set_flag(SyntaxFlags::WHERE_CLAUSE);
        }

        self.expect(Token::LeftCurlyBrace)?;

        let body_start = self.previous_span.start();
        let body_children_start = self.child_buffer.len();

        while !self.allow(Token::RightCurlyBrace) {
            match self.expect_impl_item() {
                Ok(item) => {
                    let item_id = self.tree.add_node(item);

                    self.child_buffer.push(item_id);
                }
                Err(error) => self.recover(error, body_children_start),
            }
        }

        let body_node = self.create_node(
            SyntaxKind::ImplBody,
            SyntaxFlags::default(),
            Span::new(body_start, self.previous_span.end()),
            body_children_start,
        );
        let body_id = self.tree.add_node(body_node);

        self.child_buffer.push(body_id);

        Ok(self.create_node(
            SyntaxKind::ImplItem,
            impl_flags,
            Span::new(start, self.previous_span.end()),
            impl_children_start,
        ))
    }

    fn parse_prefix_trait_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let trait_children_start = self.child_buffer.len();
        let mut trait_flags = SyntaxFlags::default();

        let name_node = self.expect_simple_path()?;
        let name_id = self.tree.add_node(name_node);

        let type_parameters_id = if let Some(type_parameters_node) = self.allow_type_parameters()? {
            trait_flags.set_flag(SyntaxFlags::TYPE_PARAMETERS);

            Some(self.tree.add_node(type_parameters_node))
        } else {
            None
        };

        let supertraits_id = if self.allow(Token::Colon) {
            let supertraits_node = self.parse_trait_bounds()?;
            trait_flags.set_flag(SyntaxFlags::SUPERTRAITS);

            Some(self.tree.add_node(supertraits_node))
        } else {
            None
        };

        let where_clause_id = if let Some(where_clause_node) = self.allow_where_clause(false)? {
            trait_flags.set_flag(SyntaxFlags::WHERE_CLAUSE);

            Some(self.tree.add_node(where_clause_node))
        } else {
            None
        };

        self.expect(Token::LeftCurlyBrace)?;

        let body_children_start = self.child_buffer.len();
        let body_start = self.previous_span.start();

        while !self.allow(Token::RightCurlyBrace) {
            match self.current_token {
                Token::Fn => {
                    let method_node = self.parse_trait_function_item()?;
                    let method_id = self.tree.add_node(method_node);

                    self.child_buffer.push(method_id);
                }
                Token::Const => {
                    let const_node = self.parse_trait_const_item()?;
                    let const_id = self.tree.add_node(const_node);

                    self.child_buffer.push(const_id);
                }
                Token::Type => {
                    let type_node = self.parse_trait_type()?;
                    let type_id = self.tree.add_node(type_node);

                    self.child_buffer.push(type_id);
                }
                _ => {
                    return Err(ParseError::ExpectedMultipleTokens {
                        expected: &[Token::Fn, Token::Const, Token::Type],
                        found: self.current_token,
                        position: self.current_position(),
                    });
                }
            }
        }

        let body_node = self.create_node(
            SyntaxKind::TraitBody,
            SyntaxFlags::default(),
            Span::new(body_start, self.previous_span.end()),
            body_children_start,
        );
        let body_id = self.tree.add_node(body_node);

        self.child_buffer.push(name_id);
        self.child_buffer.push(body_id);

        if let Some(type_parameters_id) = type_parameters_id {
            self.child_buffer.push(type_parameters_id);
        }

        if let Some(supertraits_id) = supertraits_id {
            self.child_buffer.push(supertraits_id);
        }

        if let Some(where_clause_id) = where_clause_id {
            self.child_buffer.push(where_clause_id);
        }

        Ok(self.create_node(
            SyntaxKind::TraitItem,
            trait_flags,
            Span::new(start, self.previous_span.end()),
            trait_children_start,
        ))
    }

    fn parse_prefix_type_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let children_start = self.child_buffer.len();
        let mut flags = SyntaxFlags::default();

        let name_node = self.expect_simple_path()?;
        let name_id = self.tree.add_node(name_node);

        self.child_buffer.push(name_id);

        if let Some(type_parameters_node) = self.allow_type_parameters()? {
            let type_parameters_id = self.tree.add_node(type_parameters_node);

            self.child_buffer.push(type_parameters_id);
            flags.set_flag(SyntaxFlags::TYPE_PARAMETERS);
        }

        self.expect(Token::Equal)?;

        let type_node = self.parse_type()?;
        let type_id = self.tree.add_node(type_node);

        self.child_buffer.push(type_id);

        self.expect(Token::Semicolon)?;

        Ok(self.create_node(
            SyntaxKind::TypeItem,
            flags,
            Span::new(start, self.previous_span.end()),
            children_start,
        ))
    }

    fn parse_prefix_const_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let name_node = self.expect_simple_path()?;
        let name_id = self.tree.add_node(name_node);

        self.expect(Token::Colon)?;

        let type_node = self.parse_type()?;
        let type_id = self.tree.add_node(type_node);

        self.expect(Token::Equal)?;

        let expression_statement_node = self.pratt(Precedence::None)?;

        if expression_statement_node.kind != SyntaxKind::ExpressionStatement {
            return Err(ParseError::ExpectedToken {
                expected: Token::Semicolon,
                found: self.current_token,
                position: self.current_position(),
            });
        }

        let expression_id = expression_statement_node.children.left_id();
        let children = self.tree.add_children([name_id, type_id, expression_id]);

        Ok(SyntaxNode {
            kind: SyntaxKind::ConstItem,
            children,
            children_kind: SyntaxChildrenKind::Many,
            flags: SyntaxFlags::default(),
            span: Span::new(start, self.previous_span.end()),
        })
    }

    fn parse_type(&mut self) -> Result<SyntaxNode, ParseError> {
        match self.current_token {
            Token::Bang => {
                self.advance();

                Ok(SyntaxKind::NeverType.empty(self.previous_span))
            }
            Token::Bool => {
                self.advance();

                Ok(SyntaxKind::BooleanType.empty(self.previous_span))
            }
            Token::Char => {
                self.advance();

                Ok(SyntaxKind::CharacterType.empty(self.previous_span))
            }
            Token::SelfType => {
                self.advance();

                Ok(SyntaxKind::SelfType.empty(self.previous_span))
            }
            Token::Str => {
                self.advance();

                Ok(SyntaxKind::StringType.empty(self.previous_span))
            }
            Token::U8 => {
                self.advance();

                Ok(SyntaxKind::U8Type.empty(self.previous_span))
            }
            Token::I8 => {
                self.advance();

                Ok(SyntaxKind::I8Type.empty(self.previous_span))
            }
            Token::U16 => {
                self.advance();

                Ok(SyntaxKind::U16Type.empty(self.previous_span))
            }
            Token::I16 => {
                self.advance();

                Ok(SyntaxKind::I16Type.empty(self.previous_span))
            }
            Token::U32 => {
                self.advance();

                Ok(SyntaxKind::U32Type.empty(self.previous_span))
            }
            Token::I32 => {
                self.advance();

                Ok(SyntaxKind::I32Type.empty(self.previous_span))
            }
            Token::U64 => {
                self.advance();

                Ok(SyntaxKind::U64Type.empty(self.previous_span))
            }
            Token::I64 => {
                self.advance();

                Ok(SyntaxKind::I64Type.empty(self.previous_span))
            }
            Token::U128 => {
                self.advance();

                Ok(SyntaxKind::U128Type.empty(self.previous_span))
            }
            Token::I128 => {
                self.advance();

                Ok(SyntaxKind::I128Type.empty(self.previous_span))
            }
            Token::USize => {
                self.advance();

                Ok(SyntaxKind::USizeType.empty(self.previous_span))
            }
            Token::ISize => {
                self.advance();

                Ok(SyntaxKind::ISizeType.empty(self.previous_span))
            }
            Token::F32 => {
                self.advance();

                Ok(SyntaxKind::F32Type.empty(self.previous_span))
            }
            Token::F64 => {
                self.advance();

                Ok(SyntaxKind::F64Type.empty(self.previous_span))
            }
            Token::Identifier => {
                let start = self.current_span.start();

                self.expect(Token::Identifier)?;

                let children_start = self.child_buffer.len();
                let mut last_segment_span = self.previous_span;

                loop {
                    if !self.allow(Token::DoubleColon) {
                        if let Some(type_arguments) = self.allow_type_arguments()? {
                            let type_arguments_id = self.tree.add_node(type_arguments);
                            let segment = SyntaxKind::PathSegment
                                .with_single_child(last_segment_span, type_arguments_id);

                            self.child_buffer.push(self.tree.add_node(segment));

                            break;
                        }

                        let segment = SyntaxKind::PathSegment.empty(last_segment_span);

                        self.child_buffer.push(self.tree.add_node(segment));

                        break;
                    }

                    if !self.allow(Token::Less) {
                        let segment = SyntaxKind::PathSegment.empty(last_segment_span);

                        self.child_buffer.push(self.tree.add_node(segment));
                        self.expect(Token::Identifier)?;

                        last_segment_span = self.previous_span;

                        continue;
                    }

                    let Some(type_arguments) = self.allow_type_arguments()? else {
                        let segment = SyntaxKind::PathSegment.empty(last_segment_span);

                        self.child_buffer.push(self.tree.add_node(segment));

                        break;
                    };

                    let type_arguments_id = self.tree.add_node(type_arguments);
                    let segment = SyntaxKind::PathSegment
                        .with_single_child(last_segment_span, type_arguments_id);

                    self.child_buffer.push(self.tree.add_node(segment));

                    if !self.allow(Token::DoubleColon) {
                        break;
                    }

                    self.expect(Token::Identifier)?;

                    last_segment_span = self.previous_span;

                    continue;
                }

                let end = self.previous_span.end();

                Ok(self.create_node(
                    SyntaxKind::TypePath,
                    SyntaxFlags::default(),
                    Span::new(start, end),
                    children_start,
                ))
            }
            Token::LeftParenthesis => {
                let start = self.current_span.start();

                self.advance();

                let children_start = self.child_buffer.len();

                while !self.allow(Token::RightParenthesis) {
                    let type_node = self.parse_type()?;
                    let type_id = self.tree.add_node(type_node);

                    self.child_buffer.push(type_id);

                    self.allow(Token::Comma);
                }

                Ok(self.create_node(
                    SyntaxKind::TupleType,
                    SyntaxFlags::default(),
                    Span::new(start, self.previous_span.end()),
                    children_start,
                ))
            }
            Token::LeftSquareBracket => {
                let start = self.current_span.start();

                self.advance();

                let element_type_node = self.parse_type()?;
                let element_type_id = self.tree.add_node(element_type_node);

                self.expect(Token::Semicolon)?;
                self.expect(Token::IntegerLiteral)?;

                let length_node = SyntaxKind::IntegerExpression.empty(self.previous_span);
                let length_id = self.tree.add_node(length_node);

                self.expect(Token::RightSquareBracket)?;

                Ok(SyntaxKind::ArrayType.with_binary_children(
                    Span::new(start, self.previous_span.end()),
                    element_type_id,
                    length_id,
                ))
            }
            Token::Fn => {
                let start = self.current_span.start();

                self.advance();
                self.expect(Token::LeftParenthesis)?;

                let children_start = self.child_buffer.len();

                while !self.allow(Token::RightParenthesis) {
                    let parameter_type_node = self.parse_type()?;
                    let parameter_type_id = self.tree.add_node(parameter_type_node);

                    self.child_buffer.push(parameter_type_id);

                    self.allow(Token::Comma);
                }

                let value_parameter_types_node = self.create_node(
                    SyntaxKind::FunctionTypeValueParameterTypes,
                    SyntaxFlags::default(),
                    Span::new(start, self.previous_span.end()),
                    children_start,
                );
                let value_parameter_types_node_id = self.tree.add_node(value_parameter_types_node);

                if self.allow(Token::ArrowThin) {
                    let return_type_node = self.parse_type()?;
                    let return_type_id = self.tree.add_node(return_type_node);

                    Ok(SyntaxKind::FunctionType.with_binary_children(
                        Span::new(start, self.previous_span.end()),
                        value_parameter_types_node_id,
                        return_type_id,
                    ))
                } else {
                    Ok(SyntaxKind::FunctionType.with_single_child(
                        Span::new(start, self.previous_span.end()),
                        value_parameter_types_node_id,
                    ))
                }
            }
            Token::Ampersand => {
                let start = self.current_span.start();

                self.advance();

                let type_node = self.parse_type()?;
                let type_id = self.tree.add_node(type_node);

                Ok(SyntaxKind::ReferenceType
                    .with_single_child(Span::new(start, self.previous_span.end()), type_id))
            }
            _ => Err(ParseError::ExpectedMultipleTokens {
                expected: &[
                    Token::Ampersand,
                    Token::Identifier,
                    Token::Bool,
                    Token::I8,
                    Token::I16,
                    Token::I32,
                    Token::I64,
                    Token::I128,
                    Token::ISize,
                    Token::U8,
                    Token::U16,
                    Token::U32,
                    Token::U64,
                    Token::U128,
                    Token::USize,
                    Token::F32,
                    Token::F64,
                    Token::Char,
                    Token::Str,
                    Token::Fn,
                    Token::SelfType,
                    Token::LeftParenthesis,
                    Token::LeftSquareBracket,
                ],
                found: self.current_token,
                position: self.current_position(),
            }),
        }
    }

    fn parse_prefix_let_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let is_mutable = self.allow(Token::Mut);
        let path_node = self.expect_simple_path()?;
        let path_id = self.tree.add_node(path_node);
        let type_notation_id = if self.allow(Token::Colon) {
            let type_node = self.parse_type()?;
            let type_id = self.tree.add_node(type_node);

            Some(type_id)
        } else {
            None
        };

        self.expect(Token::Equal)?;

        let expression_id = {
            let expression_statement_node = self.pratt(Precedence::None)?;

            if expression_statement_node.kind != SyntaxKind::ExpressionStatement {
                return Err(ParseError::ExpectedToken {
                    found: self.current_token,
                    expected: Token::Semicolon,
                    position: self.current_position(),
                });
            }

            expression_statement_node.children.left_id()
        };

        let span = Span::new(start, self.previous_span.end());

        let mut let_statement_node = if let Some(type_notation_id) = type_notation_id {
            let children = self
                .tree
                .add_children([path_id, expression_id, type_notation_id]);

            SyntaxNode {
                kind: SyntaxKind::LetStatement,
                children,
                children_kind: SyntaxChildrenKind::Many,
                flags: SyntaxFlags::default(),
                span,
            }
        } else {
            SyntaxNode {
                kind: SyntaxKind::LetStatement,
                children: SyntaxChildren::from_ids(path_id, expression_id),
                children_kind: SyntaxChildrenKind::Binary,
                flags: SyntaxFlags::default(),
                span,
            }
        };
        if is_mutable {
            let_statement_node.flags.set_flag(SyntaxFlags::PUBLIC);
        }

        Ok(let_statement_node)
    }

    fn parse_infix_assignment_operator(
        &mut self,
        left: SyntaxNode,
    ) -> Result<SyntaxNode, ParseError> {
        let left_id = self.tree.add_node(left);

        self.advance();

        let expression_node = self.parse_sub_expression(Precedence::Assignment)?;
        let expression_id = self.tree.add_node(expression_node);

        Ok(SyntaxKind::AssignmentExpression.with_binary_children(
            Span::new(left.span.start(), self.previous_span.end()),
            left_id,
            expression_id,
        ))
    }

    fn parse_prefix_boolean(&mut self) -> Result<SyntaxNode, ParseError> {
        self.advance();

        let mut node = SyntaxKind::BooleanExpression.empty(self.previous_span);

        if self.previous_token == Token::True {
            node.flags.set_flag(SyntaxFlags::TRUE);
        }

        Ok(node)
    }

    fn parse_prefix_character(&mut self) -> Result<SyntaxNode, ParseError> {
        self.advance();

        Ok(SyntaxKind::CharacterExpression.empty(self.previous_span))
    }

    fn parse_prefix_float(&mut self) -> Result<SyntaxNode, ParseError> {
        self.advance();

        Ok(SyntaxKind::FloatExpression.empty(self.previous_span))
    }

    fn parse_prefix_hexadecimal_integer(&mut self) -> Result<SyntaxNode, ParseError> {
        self.advance();

        Ok(SyntaxKind::HexadecimalExpression.empty(self.previous_span))
    }

    fn parse_prefix_integer(&mut self) -> Result<SyntaxNode, ParseError> {
        self.advance();

        Ok(SyntaxKind::IntegerExpression.empty(self.previous_span))
    }

    fn parse_prefix_string(&mut self) -> Result<SyntaxNode, ParseError> {
        self.advance();

        Ok(SyntaxKind::StringExpression.empty(self.previous_span))
    }

    fn parse_prefix_unary_operator(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();
        let kind = match self.current_token {
            Token::Minus => SyntaxKind::NegationExpression,
            Token::Bang => SyntaxKind::NotExpression,
            _ => {
                return Err(ParseError::ExpectedMultipleTokens {
                    expected: &[Token::Minus, Token::Bang],
                    found: self.current_token,
                    position: self.current_position(),
                });
            }
        };
        let operator_precedence = ParseRule::<E>::from(self.current_token).precedence;

        self.advance();

        let expression_node = self.parse_sub_expression(operator_precedence)?;
        let expression_id = self.tree.add_node(expression_node);
        let end = self.previous_span.end();

        Ok(kind.with_single_child(Span::new(start, end), expression_id))
    }

    fn parse_prefix_reference_operator(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();
        let operator_precedence = ParseRule::<E>::from(self.current_token).precedence;

        self.advance();

        let expression_node = self.parse_sub_expression(operator_precedence)?;
        let expression_id = self.tree.add_node(expression_node);
        let end = self.previous_span.end();

        Ok(ReferenceExpression.with_single_child(Span::new(start, end), expression_id))
    }

    fn parse_infix_binary_operator(&mut self, left: SyntaxNode) -> Result<SyntaxNode, ParseError> {
        let start = left.span.start();

        let operator = self.current_token;
        let node_kind = match operator {
            Token::Plus => SyntaxKind::AdditionExpression,
            Token::PlusEqual => SyntaxKind::AdditionAssignmentExpression,
            Token::Minus => SyntaxKind::SubtractionExpression,
            Token::MinusEqual => SyntaxKind::SubtractionAssignmentExpression,
            Token::Asterisk => SyntaxKind::MultiplicationExpression,
            Token::AsteriskEqual => SyntaxKind::MultiplicationAssignmentExpression,
            Token::Slash => SyntaxKind::DivisionExpression,
            Token::SlashEqual => SyntaxKind::DivisionAssignmentExpression,
            Token::Percent => SyntaxKind::ModuloExpression,
            Token::PercentEqual => SyntaxKind::ModuloAssignmentExpression,
            Token::Caret => SyntaxKind::ExponentExpression,
            Token::CaretEqual => SyntaxKind::ExponentAssignmentExpression,
            Token::DoubleEqual => SyntaxKind::EqualExpression,
            Token::BangEqual => SyntaxKind::NotEqualExpression,
            Token::Greater => SyntaxKind::GreaterThanExpression,
            Token::GreaterEqual => SyntaxKind::GreaterThanOrEqualExpression,
            Token::Less => SyntaxKind::LessThanExpression,
            Token::LessEqual => SyntaxKind::LessThanOrEqualExpression,
            Token::DoubleAmpersand => SyntaxKind::AndExpression,
            Token::DoublePipe => SyntaxKind::OrExpression,
            Token::DoubleDot => SyntaxKind::RangeExpression,
            Token::DoubleDotEqual => SyntaxKind::RangeInclusiveExpression,
            _ => {
                return Err(ParseError::ExpectedMultipleTokens {
                    expected: &[
                        Token::Plus,
                        Token::PlusEqual,
                        Token::Minus,
                        Token::MinusEqual,
                        Token::Asterisk,
                        Token::AsteriskEqual,
                        Token::Slash,
                        Token::SlashEqual,
                        Token::Percent,
                        Token::PercentEqual,
                        Token::Caret,
                        Token::Greater,
                        Token::GreaterEqual,
                        Token::Less,
                        Token::LessEqual,
                        Token::DoubleEqual,
                        Token::BangEqual,
                        Token::DoubleAmpersand,
                        Token::DoublePipe,
                        Token::DoubleDot,
                        Token::DoubleDotEqual,
                    ],
                    found: operator,
                    position: self.current_position(),
                });
            }
        };

        let left_id = self.tree.add_node(left);

        let parse_rule = ParseRule::<E>::from(operator);
        let operator_precedence = parse_rule.precedence;
        let right_precedence = match parse_rule.associativity {
            Associativity::Left => operator_precedence.increment(),
            Associativity::Right => operator_precedence,
        };

        self.advance();

        let right = self.parse_sub_expression(right_precedence)?;
        let right_id = self.tree.add_node(right);

        Ok(node_kind.with_binary_children(
            Span::new(start, self.previous_span.end()),
            left_id,
            right_id,
        ))
    }

    fn parse_infix_as_keyword(&mut self, left: SyntaxNode) -> Result<SyntaxNode, ParseError> {
        let start = left.span.start();
        let left_id = self.tree.add_node(left);

        self.advance();

        let type_node = self.parse_type()?;
        let type_id = self.tree.add_node(type_node);
        let end = self.previous_span.end();

        Ok(SyntaxKind::AsExpression.with_binary_children(Span::new(start, end), left_id, type_id))
    }

    fn parse_prefix_left_parenthesis(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        if self.allow(Token::RightParenthesis) {
            return Ok(
                SyntaxKind::GroupedExpression.empty(Span::new(start, self.previous_span.end()))
            );
        }

        let expression_node = self.parse_expression()?;
        let expression_id = self.tree.add_node(expression_node);

        self.expect(Token::RightParenthesis)?;

        let end = self.previous_span.end();

        Ok(SyntaxKind::GroupedExpression.with_single_child(Span::new(start, end), expression_id))
    }

    fn parse_prefix_left_brace(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let children_start = self.child_buffer.len();

        while !self.allow(Token::RightCurlyBrace) {
            match self.pratt(Precedence::None) {
                Ok(node) => {
                    let child_id = self.tree.add_node(node);

                    self.child_buffer.push(child_id);
                }
                Err(error) => self.recover(error, children_start),
            }
        }

        Ok(self.create_node(
            SyntaxKind::BlockExpression,
            SyntaxFlags::default(),
            Span::new(start, self.previous_span.end()),
            children_start,
        ))
    }

    fn parse_prefix_if_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let condition_node = self.parse_expression()?;
        let condition_id = self.tree.add_node(condition_node);

        let then_node = self.parse_prefix_left_brace()?;
        let then_id = self.tree.add_node(then_node);

        if self.current_token == Token::Else {
            let else_node = self.parse_else_expression()?;
            let else_id = self.tree.add_node(else_node);
            let children = self.tree.add_children([condition_id, then_id, else_id]);

            Ok(SyntaxNode {
                kind: SyntaxKind::IfExpression,
                children,
                children_kind: SyntaxChildrenKind::Many,
                flags: SyntaxFlags::default(),
                span: Span::new(start, self.previous_span.end()),
            })
        } else {
            Ok(SyntaxNode {
                kind: SyntaxKind::IfExpression,
                children: SyntaxChildren::from_ids(condition_id, then_id),
                children_kind: SyntaxChildrenKind::Binary,
                flags: SyntaxFlags::default(),
                span: Span::new(start, self.previous_span.end()),
            })
        }
    }

    fn parse_else_expression(&mut self) -> Result<SyntaxNode, ParseError> {
        self.advance();

        match self.current_token {
            Token::If => self.parse_prefix_if_keyword(),
            Token::LeftCurlyBrace => self.parse_prefix_left_brace(),
            _ => Err(ParseError::ExpectedMultipleTokens {
                expected: &[Token::If, Token::LeftCurlyBrace],
                found: self.current_token,
                position: self.current_position(),
            }),
        }
    }

    fn parse_prefix_while_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let condition_node = self.parse_expression()?;
        let condition_id = self.tree.add_node(condition_node);

        let body_node = self.parse_prefix_left_brace()?;
        let body_id = self.tree.add_node(body_node);

        Ok(SyntaxKind::WhileExpression.with_binary_children(
            Span::new(start, self.previous_span.end()),
            condition_id,
            body_id,
        ))
    }

    fn parse_prefix_break_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        if self.allow(Token::Semicolon) {
            let end = self.previous_span.end();

            Ok(SyntaxKind::BreakExpression.empty(Span::new(start, end)))
        } else {
            let expression_statement_node = self.pratt(Precedence::None)?;

            if expression_statement_node.kind != SyntaxKind::ExpressionStatement {
                return Err(ParseError::ExpectedToken {
                    expected: Token::Semicolon,
                    found: self.current_token,
                    position: self.current_position(),
                });
            }

            let expression_id = expression_statement_node.children.left_id();

            Ok(SyntaxKind::BreakExpression
                .with_single_child(Span::new(start, self.previous_span.end()), expression_id))
        }
    }

    fn parse_prefix_return_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        self.advance();

        if self.allow(Token::Semicolon) {
            Ok(SyntaxKind::ReturnExpression.empty(self.previous_span))
        } else {
            let expression_statement_node = self.parse_expression()?;

            if expression_statement_node.kind != SyntaxKind::ExpressionStatement {
                return Err(ParseError::ExpectedToken {
                    expected: Token::Semicolon,
                    found: self.current_token,
                    position: self.current_position(),
                });
            }

            let expression_id = expression_statement_node.children.left_id();

            Ok(SyntaxKind::ReturnExpression.with_single_child(self.previous_span, expression_id))
        }
    }

    fn parse_prefix_self_keyword(&mut self) -> Result<SyntaxNode, ParseError> {
        self.advance();

        Ok(SyntaxKind::SelfExpression.empty(self.previous_span))
    }

    fn parse_prefix_identifier(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();
        let may_be_struct = !matches!(
            self.previous_token,
            Token::If
                | Token::While
                | Token::For
                | Token::DoubleEqual
                | Token::Less
                | Token::LessEqual
                | Token::Greater
                | Token::GreaterEqual
        );

        let mut path_node = self.expect_path()?;

        if may_be_struct && let Some(struct_fields_node) = self.allow_named_field_expressions()? {
            let path_id = self.tree.add_node(path_node);
            let struct_fields_id = self.tree.add_node(struct_fields_node);

            return Ok(SyntaxNode {
                kind: SyntaxKind::StructExpression,
                children: SyntaxChildren::from_ids(path_id, struct_fields_id),
                children_kind: SyntaxChildrenKind::Binary,
                flags: SyntaxFlags::FIELDS,
                span: Span::new(start, self.previous_span.end()),
            });
        }

        path_node.kind = SyntaxKind::PathExpression;

        Ok(path_node)
    }

    fn parse_prefix_left_bracket(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let children_start = self.child_buffer.len();

        let first_expression_node = self.parse_sub_expression(Precedence::Assignment)?;
        let first_expression_id = self.tree.add_node(first_expression_node);

        if self.allow(Token::Semicolon) {
            self.expect(Token::IntegerLiteral)?;

            let integer_expression_node = SyntaxKind::IntegerExpression.empty(self.previous_span);
            let length_expression_id = self.tree.add_node(integer_expression_node);

            self.expect(Token::RightSquareBracket)?;

            return Ok(SyntaxNode {
                kind: SyntaxKind::ArrayRepeatExpression,
                children: SyntaxChildren::from_ids(first_expression_id, length_expression_id),
                children_kind: SyntaxChildrenKind::Binary,
                flags: SyntaxFlags::default(),
                span: Span::new(start, self.previous_span.end()),
            });
        }

        self.child_buffer.push(first_expression_id);

        if self.current_token != Token::RightSquareBracket {
            self.expect(Token::Comma)?;
        }

        while !self.allow(Token::RightSquareBracket) {
            let child_node = self.parse_expression()?;
            let child_id = self.tree.add_node(child_node);

            self.child_buffer.push(child_id);

            match self.current_token {
                Token::Comma => self.advance(),
                Token::RightSquareBracket => {}
                _ => {
                    return Err(ParseError::ExpectedMultipleTokens {
                        expected: &[Token::Comma, Token::RightSquareBracket],
                        found: self.current_token,
                        position: self.current_position(),
                    });
                }
            };
        }

        Ok(self.create_node(
            SyntaxKind::ArrayExpression,
            SyntaxFlags::default(),
            Span::new(start, self.previous_span.end()),
            children_start,
        ))
    }

    fn parse_infix_dot_operator(&mut self, left: SyntaxNode) -> Result<SyntaxNode, ParseError> {
        let start = left.span.start();
        let left_id = self.tree.add_node(left);

        self.advance();
        self.expect(Token::Identifier)?;

        let children_start = self.child_buffer.len();

        let field_name_node = SyntaxKind::SimplePath.empty(self.previous_span);
        let field_name_id = self.tree.add_node(field_name_node);

        if !matches!(self.current_token, Token::Less | Token::LeftParenthesis) {
            return Ok(SyntaxNode {
                kind: SyntaxKind::FieldAccessExpression,
                children: SyntaxChildren::from_ids(left_id, field_name_id),
                children_kind: SyntaxChildrenKind::Binary,
                flags: SyntaxFlags::default(),
                span: Span::new(start, self.previous_span.end()),
            });
        }

        let mut flags = SyntaxFlags::default();

        self.child_buffer.push(left_id);
        self.child_buffer.push(field_name_id);

        if let Some(type_arguments_node) = self.allow_type_arguments()? {
            let type_arguments_id = self.tree.add_node(type_arguments_node);

            self.child_buffer.push(type_arguments_id);
            flags.set_flag(SyntaxFlags::TYPE_ARGUMENTS);
        }

        if let Some(value_arguments_node) = self.allow_value_arguments()? {
            let value_arguments_id = self.tree.add_node(value_arguments_node);

            self.child_buffer.push(value_arguments_id);
            flags.set_flag(SyntaxFlags::VALUE_ARGUMENTS);
        }

        let end = self.previous_span.end();

        Ok(self.create_node(
            SyntaxKind::MethodCallExpression,
            flags,
            Span::new(start, end),
            children_start,
        ))
    }

    fn parse_infix_left_bracket(&mut self, left: SyntaxNode) -> Result<SyntaxNode, ParseError> {
        let start = left.span.start();
        let left_id = self.tree.add_node(left);

        self.advance();

        let index_node = self.parse_expression()?;
        let index_id = self.tree.add_node(index_node);

        self.expect(Token::RightSquareBracket)?;

        let end = self.previous_span.end();

        Ok(SyntaxKind::IndexExpression.with_binary_children(
            Span::new(start, end),
            left_id,
            index_id,
        ))
    }

    fn parse_infix_left_parenthesis(&mut self, left: SyntaxNode) -> Result<SyntaxNode, ParseError> {
        let start = left.span.start();
        let left_id = self.tree.add_node(left);

        if let Some(value_arguments_node) = self.allow_value_arguments()? {
            let value_arguments_id = self.tree.add_node(value_arguments_node);
            let end = self.previous_span.end();

            Ok(SyntaxKind::CallExpression.with_binary_children(
                Span::new(start, end),
                left_id,
                value_arguments_id,
            ))
        } else {
            Ok(SyntaxKind::CallExpression
                .with_single_child(Span::new(start, self.previous_span.end()), left_id))
        }
    }

    fn allow_value_arguments(&mut self) -> Result<Option<SyntaxNode>, ParseError> {
        if !self.allow(Token::LeftParenthesis) {
            return Ok(None);
        }

        let start = self.previous_span.start();
        let children_start = self.child_buffer.len();

        while !self.allow(Token::RightParenthesis) {
            let argument_node = self.parse_expression()?;
            let argument_id = self.tree.add_node(argument_node);

            self.child_buffer.push(argument_id);

            match self.current_token {
                Token::Comma => self.advance(),
                Token::RightParenthesis => {}
                _ => {
                    return Err(ParseError::ExpectedMultipleTokens {
                        expected: &[Token::Comma, Token::RightParenthesis],
                        found: self.current_token,
                        position: self.current_position(),
                    });
                }
            };
        }

        let end = self.previous_span.end();

        if self.child_buffer.len() > children_start {
            Ok(Some(self.create_node(
                SyntaxKind::ValueArguments,
                SyntaxFlags::default(),
                Span::new(start, end),
                children_start,
            )))
        } else {
            Ok(None)
        }
    }

    fn expect_simple_path(&mut self) -> Result<SyntaxNode, ParseError> {
        self.expect(Token::Identifier)?;

        Ok(SyntaxKind::SimplePath.empty(self.previous_span))
    }

    fn expect_path(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.expect(Token::Identifier)?;

        let children_start = self.child_buffer.len();
        let mut last_segment_span = self.previous_span;

        loop {
            if !self.allow(Token::DoubleColon) {
                let segment = SyntaxKind::PathSegment.empty(last_segment_span);

                self.child_buffer.push(self.tree.add_node(segment));

                break;
            }

            if self.current_token == Token::Less {
                let Some(type_arguments) = self.allow_type_arguments()? else {
                    let segment = SyntaxKind::PathSegment.empty(last_segment_span);

                    self.child_buffer.push(self.tree.add_node(segment));

                    break;
                };
                let type_arguments_id = self.tree.add_node(type_arguments);
                let segment =
                    SyntaxKind::PathSegment.with_single_child(last_segment_span, type_arguments_id);

                self.child_buffer.push(self.tree.add_node(segment));

                if !self.allow(Token::DoubleColon) {
                    break;
                }

                self.expect(Token::Identifier)?;

                last_segment_span = self.previous_span;

                continue;
            }

            let segment = SyntaxKind::PathSegment.empty(last_segment_span);

            self.child_buffer.push(self.tree.add_node(segment));
            self.expect(Token::Identifier)?;

            last_segment_span = self.previous_span;
        }

        let end = self.previous_span.end();

        Ok(self.create_node(
            SyntaxKind::Path,
            SyntaxFlags::default(),
            Span::new(start, end),
            children_start,
        ))
    }

    fn parse_infix_semicolon(&mut self, left: SyntaxNode) -> Result<SyntaxNode, ParseError> {
        let start = left.span.start();
        let left_id = self.tree.add_node(left);

        self.advance();

        Ok(SyntaxKind::ExpressionStatement
            .with_single_child(Span::new(start, self.previous_span.end()), left_id))
    }

    fn allow_type_parameters(&mut self) -> Result<Option<SyntaxNode>, ParseError> {
        if !self.allow(Token::Less) {
            return Ok(None);
        }

        let start = self.previous_span.start();
        let children_start = self.child_buffer.len();

        while !self.allow(Token::Greater) {
            let parameter_start = self.current_span.start();

            let type_parameter_path_node = self.expect_simple_path()?;
            let type_parameter_path_id = self.tree.add_node(type_parameter_path_node);

            let type_parameter_node = if self.allow(Token::Colon) {
                let bounds_node = self.parse_trait_bounds()?;
                let bounds_id = self.tree.add_node(bounds_node);

                SyntaxKind::TypeParameter.with_binary_children(
                    Span::new(parameter_start, self.previous_span.end()),
                    type_parameter_path_id,
                    bounds_id,
                )
            } else {
                SyntaxKind::TypeParameter.with_single_child(
                    Span::new(parameter_start, self.previous_span.end()),
                    type_parameter_path_id,
                )
            };
            let type_parameter_id = self.tree.add_node(type_parameter_node);

            self.child_buffer.push(type_parameter_id);

            match self.current_token {
                Token::Comma => self.advance(),
                Token::Greater => {}
                _ => {
                    return Err(ParseError::ExpectedMultipleTokens {
                        expected: &[Token::Comma, Token::Greater],
                        found: self.current_token,
                        position: self.current_position(),
                    });
                }
            };
        }

        Ok(Some(self.create_node(
            SyntaxKind::TypeParameters,
            SyntaxFlags::default(),
            Span::new(start, self.previous_span.end()),
            children_start,
        )))
    }

    fn parse_trait_bounds(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();
        let children_start = self.child_buffer.len();

        let first_bound = self.expect_path()?;
        let first_bound_id = self.tree.add_node(first_bound);

        self.child_buffer.push(first_bound_id);

        while self.allow(Token::Plus) {
            let bound = self.expect_path()?;
            let bound_id = self.tree.add_node(bound);

            self.child_buffer.push(bound_id);
        }

        Ok(self.create_node(
            SyntaxKind::TraitBounds,
            SyntaxFlags::default(),
            Span::new(start, self.previous_span.end()),
            children_start,
        ))
    }

    fn allow_where_clause(
        &mut self,
        semicolon_terminator: bool,
    ) -> Result<Option<SyntaxNode>, ParseError> {
        if !self.allow(Token::Where) {
            return Ok(None);
        }

        let start = self.previous_span.start();
        let children_start = self.child_buffer.len();

        while !self.allow(Token::LeftCurlyBrace)
            || !semicolon_terminator
            || !self.allow(Token::RightCurlyBrace)
        {
            let predicate_start = self.current_span.start();

            let mut type_node = self.expect_path()?;
            type_node.kind = SyntaxKind::TypePath;
            let type_id = self.tree.add_node(type_node);

            self.expect(Token::Colon)?;

            let bounds_node = self.parse_trait_bounds()?;
            let bounds_id = self.tree.add_node(bounds_node);

            let predicate_node = SyntaxKind::WherePredicate.with_binary_children(
                Span::new(predicate_start, self.previous_span.end()),
                type_id,
                bounds_id,
            );
            let predicate_id = self.tree.add_node(predicate_node);

            self.child_buffer.push(predicate_id);

            if !self.allow(Token::Comma) {
                break;
            }
        }

        Ok(Some(self.create_node(
            SyntaxKind::WhereClause,
            SyntaxFlags::default(),
            Span::new(start, self.previous_span.end()),
            children_start,
        )))
    }

    fn expect_impl_item(&mut self) -> Result<SyntaxNode, ParseError> {
        match self.current_token {
            Token::Fn => Ok(self.parse_prefix_fn_keyword()?),
            Token::Const => Ok(self.parse_prefix_const_keyword()?),
            Token::Type => Ok(self.parse_prefix_type_keyword()?),
            Token::Pub => {
                self.advance();

                match self.current_token {
                    Token::Fn => {
                        let mut node = self.parse_prefix_fn_keyword()?;

                        node.flags.set_flag(SyntaxFlags::PUBLIC);

                        Ok(node)
                    }
                    Token::Const => {
                        let mut node = self.parse_prefix_const_keyword()?;

                        node.flags.set_flag(SyntaxFlags::PUBLIC);

                        Ok(node)
                    }
                    Token::Type => {
                        let mut node = self.parse_prefix_type_keyword()?;

                        node.flags.set_flag(SyntaxFlags::PUBLIC);

                        Ok(node)
                    }
                    _ => Err(ParseError::ExpectedMultipleTokens {
                        expected: &[Token::Fn, Token::Const, Token::Type],
                        found: self.current_token,
                        position: self.current_position(),
                    }),
                }
            }
            _ => Err(ParseError::ExpectedMultipleTokens {
                expected: &[Token::Fn, Token::Const, Token::Type, Token::Pub],
                found: self.current_token,
                position: self.current_position(),
            }),
        }
    }

    fn allow_type_arguments(&mut self) -> Result<Option<SyntaxNode>, ParseError> {
        if !self.allow(Token::Less) {
            return Ok(None);
        }

        let start = self.previous_span.start();
        let children_start = self.child_buffer.len();

        while !self.allow(Token::Greater) {
            let type_argument_node = self.parse_type()?;
            let type_argument_id = self.tree.add_node(type_argument_node);

            self.child_buffer.push(type_argument_id);

            match self.current_token {
                Token::Comma => self.advance(),
                Token::Greater => {}
                _ => {
                    return Err(ParseError::ExpectedMultipleTokens {
                        expected: &[Token::Comma, Token::Greater],
                        found: self.current_token,
                        position: self.current_position(),
                    });
                }
            };
        }

        Ok(Some(self.create_node(
            SyntaxKind::TypeArguments,
            SyntaxFlags::default(),
            Span::new(start, self.previous_span.end()),
            children_start,
        )))
    }

    fn allow_named_field_expressions(&mut self) -> Result<Option<SyntaxNode>, ParseError> {
        if !self.allow(Token::LeftCurlyBrace) {
            return Ok(None);
        }

        let start = self.previous_span.start();
        let children_start = self.child_buffer.len();

        while !self.allow(Token::RightCurlyBrace) {
            let field_path_node = self.expect_simple_path()?;
            let field_path_id = self.tree.add_node(field_path_node);

            self.expect(Token::Colon)?;

            let field_expression_node = self.parse_expression()?;
            let field_expression_id = self.tree.add_node(field_expression_node);

            self.child_buffer.push(field_path_id);
            self.child_buffer.push(field_expression_id);

            self.allow(Token::Comma);
        }

        Ok(Some(self.create_node(
            SyntaxKind::StructExpressionNamedFields,
            SyntaxFlags::default(),
            Span::new(start, self.previous_span.end()),
            children_start,
        )))
    }

    fn parse_trait_const_item(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let name_node = self.expect_simple_path()?;
        let name_id = self.tree.add_node(name_node);

        self.expect(Token::Colon)?;

        let type_node = self.parse_type()?;
        let type_id = self.tree.add_node(type_node);

        if self.allow(Token::Equal) {
            let expression_statement_node = self.pratt(Precedence::None)?;

            if expression_statement_node.kind != SyntaxKind::ExpressionStatement {
                return Err(ParseError::ExpectedToken {
                    expected: Token::Semicolon,
                    found: self.current_token,
                    position: self.current_position(),
                });
            }

            let expression_id = expression_statement_node.children.left_id();
            let children = self.tree.add_children([name_id, type_id, expression_id]);

            Ok(SyntaxNode {
                kind: SyntaxKind::ConstItem,
                children,
                children_kind: SyntaxChildrenKind::Many,
                flags: SyntaxFlags::default(),
                span: Span::new(start, self.previous_span.end()),
            })
        } else {
            self.expect(Token::Semicolon)?;

            Ok(SyntaxNode {
                kind: SyntaxKind::ConstItem,
                children: SyntaxChildren::from_ids(name_id, type_id),
                children_kind: SyntaxChildrenKind::Binary,
                flags: SyntaxFlags::default(),
                span: Span::new(start, self.previous_span.end()),
            })
        }
    }

    fn parse_trait_type(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let name_node = self.expect_simple_path()?;
        let name_id = self.tree.add_node(name_node);

        if self.allow(Token::Equal) {
            let aliased_type_node = self.parse_type()?;
            let aliased_type_id = self.tree.add_node(aliased_type_node);

            self.expect(Token::Semicolon)?;

            Ok(SyntaxKind::TypeItem.with_binary_children(
                Span::new(start, self.previous_span.end()),
                name_id,
                aliased_type_id,
            ))
        } else {
            self.expect(Token::Semicolon)?;

            Ok(SyntaxKind::TypeItem
                .with_single_child(Span::new(start, self.previous_span.end()), name_id))
        }
    }

    fn parse_trait_function_item(&mut self) -> Result<SyntaxNode, ParseError> {
        let start = self.current_span.start();

        self.advance();

        let children_start = self.child_buffer.len();

        let name_node = self.expect_simple_path()?;
        let name_id = self.tree.add_node(name_node);

        self.child_buffer.push(name_id);

        let flags = self.parse_function_signature(true)?;

        if self.current_token == Token::LeftCurlyBrace {
            let body_node = self.parse_prefix_left_brace()?;
            let body_id = self.tree.add_node(body_node);

            self.child_buffer.push(body_id);
        } else {
            self.expect(Token::Semicolon)?;
        }

        Ok(self.create_node(
            SyntaxKind::FunctionItem,
            flags,
            Span::new(start, self.previous_span.end()),
            children_start,
        ))
    }
}
