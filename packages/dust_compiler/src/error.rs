use std::path::PathBuf;

use dust_source::{Position, SourceError, SourceId, Span};
use dust_syntax::{SyntaxId, error::SyntaxError, node::SyntaxKind};

use crate::{
    constants::{ConstantsError, value::ConstantValue},
    context::{declarations::DeclarationId, symbols::SymbolId, types::TypeId},
    prototype_emitter::JumpId,
};

#[derive(Clone, Debug)]
pub enum CompileError {
    // User errors
    CannotApplyOperator {
        operator: SyntaxKind,
        type_id: TypeId,
        operand_position: Position,
    },
    CannotInferType {
        type_id: TypeId,
    },
    CannotIndex {
        type_id: TypeId,
        position: Position,
    },
    CannotMutate {
        position: Position,
    },
    ConstantValueOverflow {
        position: Position,
    },
    ConstantBinaryOverflow {
        left_value: ConstantValue,
        left_span: Span,
        right_value: ConstantValue,
        right_span: Span,
        operator: SyntaxKind,
        source_id: SourceId,
    },
    ConstantUnaryOverflow {
        value: ConstantValue,
        operand_span: Span,
        operator: SyntaxKind,
        source_id: SourceId,
    },
    InvalidConstantExponent {
        base_value: ConstantValue,
        base_span: Span,
        exponent_value: ConstantValue,
        exponent_span: Span,
        operator: SyntaxKind,
        source_id: SourceId,
    },
    ExpectedIntegerIndex {
        found: TypeId,
        position: Position,
    },
    ExpectedBooleanExpression {
        found: TypeId,
        node_kind: SyntaxKind,
        position: Position,
    },
    TypeConflict {
        expected_type: TypeId,
        expected_position: Option<Position>,
        found_type: TypeId,
        found_position: Position,
    },
    DeclarationOutOfScope {
        declaration_id: DeclarationId,
        usage_position: Position,
    },
    Undeclared {
        symbol_id: SymbolId,
        usage_position: Position,
    },
    UnresolvedModule {
        symbol_id: SymbolId,
    },
    ExpectedFunctionType {
        found: TypeId,
        position: Position,
    },
    ExpectedValue {
        source_id: SourceId,
        syntax_id: SyntaxId,
    },
    IndexOutOfBounds {
        index: usize,
        length: usize,
        position: Position,
    },
    ExpectedNativeFunctionCall {
        position: Position,
    },
    ExpectedMainFunction,
    ExpectedFileModule {
        path: PathBuf,
        position: Position,
    },
    ExpectedIndexableType {
        type_id: TypeId,
    },
    SelfTypeOutsideOfImpl {
        position: Position,
    },
    UnexpectedSyntax {
        found: SyntaxKind,
    },

    // Internal errors
    CannotPlaceEncodedValue {
        source_id: SourceId,
        syntax_id: SyntaxId,
    },
    ConstantList(ConstantsError),
    ExpectedAlgebraicType(TypeId),
    ExpectedAlgebraicTypeDefinition(DeclarationId),
    ExpectedAllocation,
    ExpectedArrayType(TypeId),
    ExpectedConcreteType,
    ExpectedConstantDefinition(DeclarationId),
    ExpectedEncodedValue {
        found: ConstantValue,
    },
    ExpectedFieldDefinition(DeclarationId),
    ExpectedFunctionDefinition(DeclarationId),
    ExpectedFunctionDefinitionType(TypeId),
    ExpectedImplementationDefinition(DeclarationId),
    ExpectedInferredType(TypeId),
    ExpectedInstruction,
    ExpectedJumpPlacement(JumpId),
    ExpectedLocalDefinition(DeclarationId),
    ExpectedReferenceType(TypeId),
    ExpectedScopeId(DeclarationId),
    ExpectedStructDefinition(DeclarationId),
    ExpectedSyntax {
        expected: &'static [SyntaxKind],
    },
    ExpectedTypeDeclaration(DeclarationId),
    ExpectedVariantDefinition(DeclarationId),
    InvalidContext,
    InvalidEmission,
    InvalidRegisterAllocation,
    InvalidTypeBinding(TypeId),
    MissingDeclarationBinding {
        source_id: SourceId,
        syntax_id: SyntaxId,
    },
    MissingSyntax(DeclarationId),
    MissingTypeArgument(DeclarationId),
    MissingTypeBinding {
        source_id: SourceId,
        syntax_id: SyntaxId,
    },
    MissingTypeMember(u32),
    ScopeStackUnderflow,
    Source(SourceError),
    Syntax(SyntaxError),
    UnexpectedType(TypeId),
}

impl From<SyntaxError> for CompileError {
    fn from(error: SyntaxError) -> Self {
        CompileError::Syntax(error)
    }
}

impl From<ConstantsError> for CompileError {
    fn from(error: ConstantsError) -> Self {
        CompileError::ConstantList(error)
    }
}

impl From<SourceError> for CompileError {
    fn from(error: SourceError) -> Self {
        CompileError::Source(error)
    }
}
