use std::rc::Rc;

use foldhash::HashMap;

use mago_allocator::Arena;

use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::union::TUnion;
use mago_names::ResolvedNames;
use mago_span::HasSpan;
use mago_syntax::cst::Access;
use mago_syntax::cst::ArrayAccess;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Call;
use mago_syntax::cst::ClassConstantAccess;
use mago_syntax::cst::ClassLikeConstantSelector;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Construct;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::IndirectVariable;
use mago_syntax::cst::Literal;
use mago_syntax::cst::LiteralString;
use mago_syntax::cst::MethodCall;
use mago_syntax::cst::NullSafeMethodCall;
use mago_syntax::cst::NullSafePropertyAccess;
use mago_syntax::cst::PropertyAccess;
use mago_syntax::cst::StaticMethodCall;
use mago_syntax::cst::UnaryPostfixOperator;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Variable;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::concat_word;
use mago_word::empty_word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::utils::misc::unwrap_expression;

pub mod array;
pub mod variable;

use variable::may_reassign_variable;

pub(crate) fn get_literal_array_key(expression: &Expression<'_>, artifacts: &AnalysisArtifacts) -> Option<ArrayKey> {
    get_array_key_from_type(artifacts.get_expression_type(expression)?)
}

fn get_array_key_from_type(key_type: &TUnion) -> Option<ArrayKey> {
    Some(if key_type.is_null() {
        ArrayKey::String(empty_word())
    } else if key_type.is_true() {
        ArrayKey::Integer(1)
    } else if key_type.is_false() {
        ArrayKey::Integer(0)
    } else if let Some(value) = key_type.get_single_literal_float_value() {
        ArrayKey::Integer(value.trunc() as i64)
    } else if let Some(value) = key_type.get_single_literal_int_value() {
        ArrayKey::Integer(value)
    } else if let Some(value) = key_type.get_single_literal_string_value() {
        ArrayKey::from_string(word(value))
    } else {
        return key_type.get_single_class_string_value().map(ArrayKey::String);
    })
}

/// Checks if an expression has observable side effects.
///
/// An expression is considered to have observable side effects if it performs operations that can modify state
/// or have effects beyond just computing a value.
pub(crate) const fn expression_has_observable_side_effect(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Parenthesized(p) => expression_has_observable_side_effect(p.expression),
        Expression::Assignment(_)
        | Expression::Throw(_)
        | Expression::Yield(_)
        | Expression::Clone(_)
        | Expression::Instantiation(_)
        | Expression::Construct(
            Construct::Exit(_)
            | Construct::Die(_)
            | Construct::Print(_)
            | Construct::Eval(_)
            | Construct::Include(_)
            | Construct::IncludeOnce(_)
            | Construct::Require(_)
            | Construct::RequireOnce(_),
        ) => true,
        Expression::UnaryPrefix(u) => {
            matches!(
                u.operator,
                UnaryPrefixOperator::PreIncrement(_)
                    | UnaryPrefixOperator::PreDecrement(_)
                    | UnaryPrefixOperator::Reference(_)
            ) || expression_has_observable_side_effect(u.operand)
        }
        Expression::UnaryPostfix(u) => {
            matches!(u.operator, UnaryPostfixOperator::PostIncrement(_) | UnaryPostfixOperator::PostDecrement(_))
        }
        Expression::Binary(b) => {
            expression_has_observable_side_effect(b.lhs) || expression_has_observable_side_effect(b.rhs)
        }
        Expression::ArrayAccess(a) => {
            expression_has_observable_side_effect(a.array) || expression_has_observable_side_effect(a.index)
        }
        Expression::Conditional(c) => {
            matches!(c.then, Some(then_expr) if expression_has_observable_side_effect(then_expr))
                || expression_has_observable_side_effect(c.r#else)
                || expression_has_observable_side_effect(c.condition)
        }
        _ => false,
    }
}

/// Checks if an expression is using nullsafe access anywhere in its chain.
///
/// Given an expression, this function recursively checks if any part of the expression
/// involves nullsafe access (i.e., `?->`). It handles various expression types including
/// array accesses, method calls, property accesses, and parenthesized expressions.
#[inline]
pub(crate) const fn expression_is_nullsafe(expr: &'_ Expression<'_>) -> bool {
    match expr {
        Expression::ArrayAccess(array_access) => expression_is_nullsafe(array_access.array),
        Expression::Call(Call::NullSafeMethod(_)) => true,
        Expression::Call(Call::Method(method_call)) => expression_is_nullsafe(method_call.object),
        Expression::Call(Call::StaticMethod(static_method_call)) => expression_is_nullsafe(static_method_call.class),
        Expression::Access(Access::NullSafeProperty(_)) => true,
        Expression::Access(Access::Property(property_access)) => expression_is_nullsafe(property_access.object),
        Expression::Access(Access::StaticProperty(static_property_access)) => {
            expression_is_nullsafe(static_property_access.class)
        }
        // PHP is weird..
        // - https://github.com/php/php-src/issues/20684
        // - https://github.com/php/php-src/pull/20685
        Expression::Parenthesized(parenthesized) => expression_is_nullsafe(parenthesized.expression),
        _ => false,
    }
}

pub(crate) fn get_access_base_expressions<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    artifacts: &AnalysisArtifacts,
) -> Vec<&'ast Expression<'arena>> {
    // A call argument that reassigns the chain's variable runs after the bases were read, so they say nothing after.
    let mut bases = vec![];
    let mut current = Some(unwrap_expression(expression));
    let mut can_narrow_ordinary_bases = true;

    while let Some(expression) = current {
        match expression {
            Expression::Access(Access::NullSafeProperty(NullSafePropertyAccess { object, property, .. }))
            | Expression::Access(Access::Property(PropertyAccess { object, property, .. })) => {
                can_narrow_ordinary_bases &= matches!(property, ClassLikeMemberSelector::Identifier(_));

                if matches!(expression, Expression::Access(Access::NullSafeProperty(_)))
                    || (can_narrow_ordinary_bases
                        && artifacts.get_expression_type(object).is_some_and(TUnion::can_be_null))
                {
                    bases.push(*object);
                }

                current = Some(unwrap_expression(object));
            }
            Expression::Call(Call::NullSafeMethod(NullSafeMethodCall { object, method, argument_list, .. }))
            | Expression::Call(Call::Method(MethodCall { object, method, argument_list, .. })) => {
                if may_reassign_access_chain(
                    expression,
                    argument_list.arguments.iter().map(|argument| argument.value()),
                ) {
                    return vec![];
                }

                can_narrow_ordinary_bases &= matches!(method, ClassLikeMemberSelector::Identifier(_))
                    && argument_list
                        .arguments
                        .iter()
                        .all(|argument| matches!(unwrap_expression(argument.value()), Expression::Literal(_)));

                if matches!(expression, Expression::Call(Call::NullSafeMethod(_)))
                    || (can_narrow_ordinary_bases
                        && artifacts.get_expression_type(object).is_some_and(TUnion::can_be_null))
                {
                    bases.push(*object);
                }

                current = Some(unwrap_expression(object));
            }
            Expression::ArrayAccess(access) => {
                current = Some(unwrap_expression(access.array));
            }
            _ => {
                current = None;
            }
        }
    }

    bases
}

/// Whether one of `values` may write a variable the access chain `expression` reads: its root or an offset key.
pub(crate) fn may_reassign_access_chain<'arena>(
    expression: &Expression<'arena>,
    mut values: impl Iterator<Item = &'arena Expression<'arena>>,
) -> bool {
    let root = get_access_chain_variable(expression);
    let keys = get_access_chain_key_variables(expression);

    values.any(|value| root.into_iter().chain(keys.iter().copied()).any(|name| may_reassign_variable(value, name)))
}

/// The variables an access chain uses as offset keys, such as `$i` in `$boxes[$i]->ok()`.
fn get_access_chain_key_variables<'arena>(expression: &Expression<'arena>) -> Vec<&'arena [u8]> {
    let mut keys = vec![];
    let mut current = unwrap_expression(expression);
    loop {
        current = match current {
            Expression::Access(Access::Property(PropertyAccess { object, .. }))
            | Expression::Access(Access::NullSafeProperty(NullSafePropertyAccess { object, .. }))
            | Expression::Call(Call::Method(MethodCall { object, .. }))
            | Expression::Call(Call::NullSafeMethod(NullSafeMethodCall { object, .. })) => unwrap_expression(object),
            Expression::ArrayAccess(access) => {
                if let Expression::Variable(Variable::Direct(variable)) = unwrap_expression(access.index) {
                    keys.push(variable.name);
                }

                unwrap_expression(access.array)
            }
            _ => return keys,
        };
    }
}

/// The name of the variable an access chain of properties, method calls and offsets starts from.
fn get_access_chain_variable<'arena>(expression: &Expression<'arena>) -> Option<&'arena [u8]> {
    match unwrap_expression(expression) {
        Expression::Variable(Variable::Direct(variable)) => Some(variable.name),
        Expression::Access(Access::Property(PropertyAccess { object, .. }))
        | Expression::Access(Access::NullSafeProperty(NullSafePropertyAccess { object, .. }))
        | Expression::Call(Call::Method(MethodCall { object, .. }))
        | Expression::Call(Call::NullSafeMethod(NullSafeMethodCall { object, .. })) => {
            get_access_chain_variable(object)
        }
        Expression::ArrayAccess(access) => get_access_chain_variable(access.array),
        _ => None,
    }
}

pub(crate) fn get_non_nullsafe_expression_id(id: Word) -> Option<Word> {
    let bytes = id.as_bytes();
    if !bytes.windows(3).any(|window| window == b"?->") {
        return None;
    }

    let mut result = Vec::with_capacity(bytes.len());
    let mut offset = 0;
    while offset < bytes.len() {
        if bytes.get(offset..offset + 3) == Some(b"?->") {
            result.extend_from_slice(b"->");
            offset += 3;
        } else {
            result.push(bytes[offset]);
            offset += 1;
        }
    }

    Some(word(result))
}

pub const fn expression_has_logic(expression: &Expression<'_>) -> bool {
    match unwrap_expression(expression) {
        Expression::Binary(binary) => {
            binary.operator.is_instanceof()
                || binary.operator.is_equality()
                || binary.operator.is_logical()
                || binary.operator.is_null_coalesce()
        }
        _ => false,
    }
}

pub fn get_variable_id<'arena>(variable: &Variable<'arena>) -> Option<&'arena [u8]> {
    match variable {
        Variable::Direct(direct_variable) => Some(direct_variable.name),
        _ => None,
    }
}

pub fn get_member_selector_id<'ast, 'arena>(
    selector: &'ast ClassLikeMemberSelector<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    match selector {
        ClassLikeMemberSelector::Identifier(local_identifier) => Some(word(local_identifier.value)),
        ClassLikeMemberSelector::Variable(variable) => get_variable_id(variable).map(word),
        ClassLikeMemberSelector::Expression(class_like_member_expression_selector) => {
            if let Expression::Literal(Literal::String(LiteralString { value: Some(name), .. })) =
                class_like_member_expression_selector.expression.unparenthesized()
                && !name.is_empty()
                && name.iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_' || !byte.is_ascii())
            {
                return Some(word(name));
            }

            let expr_id = get_expression_id(
                class_like_member_expression_selector.expression,
                this_class_name,
                resolved_names,
                codebase,
            )?;
            Some(concat_word!(b"{", expr_id.as_bytes(), b"}"))
        }
        ClassLikeMemberSelector::Missing(_) => None,
    }
}

pub fn get_constant_selector_id<'ast, 'arena>(
    selector: &'ast ClassLikeConstantSelector<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    match selector {
        ClassLikeConstantSelector::Identifier(local_identifier) => Some(word(local_identifier.value)),
        ClassLikeConstantSelector::Expression(class_like_member_expression_selector) => {
            let expr_id = get_expression_id(
                class_like_member_expression_selector.expression,
                this_class_name,
                resolved_names,
                codebase,
            )?;
            Some(concat_word!(b"{", expr_id.as_bytes(), b"}"))
        }
        ClassLikeConstantSelector::Missing(_) => None,
    }
}

pub fn get_block_expression_id<'arena, A>(
    expression: &Expression<'arena>,
    context: &Context<'_, 'arena, A>,
    block_context: &BlockContext<'_>,
) -> Option<Word>
where
    A: Arena,
{
    get_expression_id(
        expression,
        block_context.scope.get_class_like_name(),
        context.resolved_names,
        Some(context.codebase),
    )
}

/** Gets the identifier for a simple variable */
pub fn get_expression_id<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    get_extended_expression_id(expression, this_class_name, resolved_names, codebase, false)
}

fn get_extended_expression_id<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
    solve_identifiers: bool,
) -> Option<Word> {
    crate::utils::with_stack(|| {
        build_extended_expression_id(expression, this_class_name, resolved_names, codebase, solve_identifiers)
    })
}

fn build_extended_expression_id<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
    solve_identifiers: bool,
) -> Option<Word> {
    let expression = unwrap_expression(expression);

    if let Expression::Assignment(assignment) = expression {
        return get_expression_id(assignment.lhs, this_class_name, resolved_names, codebase);
    }

    Some(match expression {
        Expression::UnaryPrefix(UnaryPrefix {
            operator:
                UnaryPrefixOperator::Reference(_)
                | UnaryPrefixOperator::PreIncrement(_)
                | UnaryPrefixOperator::PreDecrement(_),
            operand,
        }) => {
            return get_expression_id(operand, this_class_name, resolved_names, codebase);
        }
        Expression::Variable(variable) => word(get_variable_id(variable)?),
        Expression::Access(access) => match access {
            Access::Property(property_access) => get_property_access_expression_id(
                property_access.object,
                &property_access.property,
                false,
                this_class_name,
                resolved_names,
                codebase,
            )?,
            Access::NullSafeProperty(null_safe_property_access) => get_property_access_expression_id(
                null_safe_property_access.object,
                &null_safe_property_access.property,
                true,
                this_class_name,
                resolved_names,
                codebase,
            )?,
            Access::StaticProperty(static_property_access) => get_static_property_access_expression_id(
                static_property_access.class,
                &static_property_access.property,
                this_class_name,
                resolved_names,
                codebase,
            )?,
            Access::ClassConstant(class_constant_access) => {
                let class = get_extended_expression_id(
                    class_constant_access.class,
                    this_class_name,
                    resolved_names,
                    codebase,
                    true,
                )?;

                let constant = get_constant_selector_id(
                    &class_constant_access.constant,
                    this_class_name,
                    resolved_names,
                    codebase,
                )?;

                concat_word!(class.as_bytes(), b"::", constant.as_bytes())
            }
        },
        Expression::ArrayAccess(array_access) => {
            get_array_access_id(array_access, this_class_name, resolved_names, codebase)?
        }
        Expression::Call(Call::Method(MethodCall {
            object,
            method: ClassLikeMemberSelector::Identifier(method),
            argument_list,
            ..
        })) if argument_list.arguments.is_empty() => {
            let object = get_expression_id(object, this_class_name, resolved_names, codebase)?;
            if object.as_bytes().ends_with(b"()") {
                return None;
            }

            concat_word!(object.as_bytes(), b"->", method.value, b"()")
        }
        Expression::Self_(_) => {
            if let Some(class_name) = this_class_name {
                class_name
            } else {
                word(b"self")
            }
        }
        Expression::Parent(_) if solve_identifiers => word(b"parent"),
        Expression::Static(_) if solve_identifiers => word(b"static"),
        Expression::Identifier(identifier) if solve_identifiers => {
            let identifier_id = resolved_names.get(&identifier);

            word(identifier_id)
        }
        _ => return None,
    })
}

pub fn get_property_access_expression_id<'ast, 'arena>(
    object_expression: &'ast Expression<'arena>,
    selector: &ClassLikeMemberSelector,
    is_null_safe: bool,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    let object = get_expression_id(object_expression, this_class_name, resolved_names, codebase)?;
    if object.as_bytes().ends_with(b"()") {
        return None;
    }

    let property = get_member_selector_id(selector, this_class_name, resolved_names, codebase)?;

    Some(if is_null_safe {
        concat_word!(object.as_bytes(), b"?->", property.as_bytes())
    } else {
        concat_word!(object.as_bytes(), b"->", property.as_bytes())
    })
}

pub fn get_static_property_access_expression_id<'ast, 'arena>(
    class_expr: &'ast Expression<'arena>,
    property: &'ast Variable<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    let literal_name;
    let property = match property {
        Variable::Indirect(IndirectVariable {
            expression: Expression::Literal(Literal::String(LiteralString { value: Some(name), .. })),
            ..
        }) => {
            literal_name = concat_word!(b"$", name);
            literal_name.as_bytes()
        }
        _ => get_variable_id(property)?,
    };
    let parent_class = match (class_expr, this_class_name, codebase) {
        (Expression::Parent(_), Some(this_class_name), Some(codebase)) => codebase
            .get_class_like(this_class_name.as_bytes())
            .and_then(|metadata| metadata.direct_parent_class)
            .and_then(|parent| codebase.get_class_like(parent.as_bytes()))
            .map(|parent| parent.original_name),
        _ => None,
    };
    let written_class = match parent_class {
        Some(parent_class) => parent_class,
        None => get_extended_expression_id(class_expr, this_class_name, resolved_names, codebase, true)?,
    };
    let class = codebase
        .and_then(|codebase| {
            let declaring_class =
                codebase.get_class_like(written_class.as_bytes())?.declaring_property_ids.get(&word(property))?;
            if declaring_class.as_bytes().eq_ignore_ascii_case(written_class.as_bytes()) {
                return None;
            }

            Some(codebase.get_class_like(declaring_class.as_bytes())?.original_name)
        })
        .unwrap_or(written_class);

    Some(concat_word!(class.as_bytes(), b"::", property))
}

#[inline]
pub fn get_array_access_id<'ast, 'arena>(
    array_access: &'ast ArrayAccess<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    let array = get_expression_id(array_access.array, this_class_name, resolved_names, codebase)?;
    let index = get_index_id(array_access.index, this_class_name, resolved_names, codebase)?;

    Some(concat_word!(array.as_bytes(), b"[", index.as_bytes(), b"]"))
}

pub fn get_root_expression_id(expression: &Expression<'_>) -> Option<Word> {
    let expression = unwrap_expression(expression);

    match expression {
        Expression::Variable(Variable::Direct(variable)) => Some(word(variable.name)),
        Expression::ArrayAccess(array_access) => get_root_expression_id(array_access.array),
        Expression::Access(access) => match access {
            Access::Property(access) => get_root_expression_id(access.object),
            Access::NullSafeProperty(access) => get_root_expression_id(access.object),
            Access::ClassConstant(access) => get_root_expression_id(access.class),
            Access::StaticProperty(access) => get_root_expression_id(access.class),
        },
        _ => None,
    }
}

/// The id of a string key, written single-quoted from its value so `"a"`, `'a'` and `"\x61"` name the same key.
fn get_string_key_id(literal_string: &LiteralString<'_>) -> Word {
    let Some(value) = literal_string.value else {
        return word(literal_string.raw);
    };

    if literal_string.raw.first() == Some(&b'\'') && !literal_string.raw.contains(&b'\\') {
        return word(literal_string.raw);
    }

    quote_key(value)
}

/// The id of a literal array key, spelled as `get_index_id` spells the same key written in code.
pub(crate) fn get_array_key_id(key: ArrayKey) -> Word {
    match key {
        ArrayKey::String(value) => quote_key(value.as_bytes()),
        key => key.id_word(),
    }
}

pub(crate) fn quote_key(value: &[u8]) -> Word {
    let mut id = Vec::with_capacity(value.len() + 2);
    id.push(b'\'');
    for &byte in value {
        if matches!(byte, b'\'' | b'\\') {
            id.push(b'\\');
        }

        id.push(byte);
    }
    id.push(b'\'');

    word(&id)
}

/// The members (properties, elements, static members) of `before` that `after` lost while their root variable kept
/// the same type: something that ran in between, such as a call, cleared their narrowing.
pub fn get_cleared_members<V>(before: &WordMap<V>, after: &WordMap<V>) -> Vec<Word>
where
    V: PartialEq,
{
    before
        .keys()
        .filter(|id| {
            if !id.may_be_access_path() {
                return false;
            }

            let bytes = id.as_bytes();
            let Some(root_end) =
                [memchr::memmem::find(bytes, b"->"), memchr::memmem::find(bytes, b"::"), memchr::memchr(b'[', bytes)]
                    .into_iter()
                    .flatten()
                    .min()
            else {
                return false;
            };

            let root = word(&bytes[..root_end]);

            !after.contains_key(*id) && before.get(&root) == after.get(&root)
        })
        .copied()
        .collect()
}

/// Whether an id such as `$a[$i]` or `$a[1 + $i]` reads `variable` (`$i`) inside an offset, so it names another
/// element once `variable` changes.
pub fn uses_variable_as_offset(id: &[u8], variable: &[u8]) -> bool {
    variable.first() == Some(&b'$')
        && memchr::memchr3_iter(b'[', b' ', b'(', id).any(|bracket| {
            id[bracket + 1..]
                .strip_prefix(variable)
                .is_some_and(|rest| rest.first().is_none_or(|next| !(next.is_ascii_alphanumeric() || *next == b'_')))
        })
}

/// Whether an id such as `$a[$h->pos]` reads a property of `variable` (`$h`) inside an offset, so it names another
/// element once that property changes.
pub fn uses_property_as_offset(id: &[u8], variable: &[u8]) -> bool {
    memchr::memchr_iter(b'[', id).any(|bracket| {
        id[bracket + 1..].strip_prefix(variable).is_some_and(|rest| rest.starts_with(b"->") || rest.starts_with(b"?->"))
    })
}

pub fn get_index_id<'ast, 'arena>(
    expression: &'ast Expression<'arena>,
    this_class_name: Option<Word>,
    resolved_names: &'ast ResolvedNames<'arena>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<Word> {
    Some(match expression {
        Expression::Literal(Literal::String(literal_string)) => get_string_key_id(literal_string),
        Expression::Literal(Literal::Integer(literal_integer)) => word(literal_integer.raw),
        Expression::UnaryPostfix(unary_postfix) => {
            return get_index_id(unary_postfix.operand, this_class_name, resolved_names, codebase);
        }
        Expression::Access(Access::ClassConstant(access)) => {
            match get_class_constant_type(access, this_class_name, resolved_names, codebase)
                .as_ref()
                .and_then(get_array_key_from_type)
            {
                Some(key) => get_array_key_id(key),
                None => return get_expression_id(expression, this_class_name, resolved_names, codebase),
            }
        }
        Expression::Parenthesized(parenthesized) if is_arithmetic_offset(parenthesized.expression) => {
            return get_index_id(parenthesized.expression, this_class_name, resolved_names, codebase);
        }
        Expression::UnaryPrefix(UnaryPrefix {
            operator: UnaryPrefixOperator::IntCast(..) | UnaryPrefixOperator::IntegerCast(..),
            operand,
        }) if is_arithmetic_offset(operand) => {
            let operand = operand.unparenthesized();
            let operand_id = get_index_id(operand, this_class_name, resolved_names, codebase)?;

            if matches!(operand, Expression::Binary(_)) {
                concat_word!(b"(int) (", operand_id.as_bytes(), b")")
            } else {
                concat_word!(b"(int) ", operand_id.as_bytes())
            }
        }
        Expression::Binary(binary) if is_arithmetic_offset(expression) => {
            let operand_id = |operand: &'ast Expression<'arena>| {
                let operand = operand.unparenthesized();
                let id = get_index_id(operand, this_class_name, resolved_names, codebase)?;

                Some(if matches!(operand, Expression::Binary(_)) {
                    concat_word!(b"(", id.as_bytes(), b")")
                } else {
                    id
                })
            };

            let lhs = operand_id(binary.lhs)?;
            let rhs = operand_id(binary.rhs)?;
            let operator: &[u8] = match binary.operator {
                BinaryOperator::Addition(_) => b" + ",
                BinaryOperator::Subtraction(_) => b" - ",
                BinaryOperator::Multiplication(_) => b" * ",
                BinaryOperator::Division(_) => b" / ",
                BinaryOperator::Modulo(_) => b" % ",
                _ => b" ** ",
            };

            concat_word!(lhs.as_bytes(), operator, rhs.as_bytes())
        }
        _ => return get_expression_id(expression, this_class_name, resolved_names, codebase),
    })
}

/// Whether an offset is arithmetic over plain variables and int literals (`$i + 1`, `($i + 1) * 2`).
fn is_arithmetic_offset(expression: &Expression<'_>) -> bool {
    match expression.unparenthesized() {
        Expression::Variable(Variable::Direct(_)) | Expression::Literal(Literal::Integer(_)) => true,
        Expression::Binary(binary) => {
            matches!(
                binary.operator,
                BinaryOperator::Addition(_)
                    | BinaryOperator::Subtraction(_)
                    | BinaryOperator::Multiplication(_)
                    | BinaryOperator::Division(_)
                    | BinaryOperator::Modulo(_)
                    | BinaryOperator::Exponentiation(_)
            ) && is_arithmetic_offset(binary.lhs)
                && is_arithmetic_offset(binary.rhs)
        }
        _ => false,
    }
}

fn get_class_constant_type(
    access: &ClassConstantAccess<'_>,
    this_class_name: Option<Word>,
    resolved_names: &ResolvedNames<'_>,
    codebase: Option<&CodebaseMetadata>,
) -> Option<TUnion> {
    let ClassLikeConstantSelector::Identifier(constant) = &access.constant else {
        return None;
    };

    let class = match unwrap_expression(access.class) {
        Expression::Self_(_) => this_class_name?,
        Expression::Identifier(identifier) => word(resolved_names.get(&identifier)),
        _ => return None,
    };

    codebase?.get_class_constant_type(class.as_bytes(), constant.value).map(std::borrow::Cow::into_owned)
}

pub fn get_function_like_id_from_call<'ast, 'arena>(
    call: &'ast Call<'arena>,
    resolved_names: &'ast ResolvedNames<'arena>,
    expression_types: &HashMap<(u32, u32), Rc<TUnion>>,
) -> Option<FunctionLikeIdentifier> {
    get_static_functionlike_id_from_call(call, resolved_names)
        .or_else(|| get_method_id_from_call(call, expression_types))
}

pub fn get_static_functionlike_id_from_call<'ast, 'arena>(
    call: &'ast Call<'arena>,
    resolved_names: &'ast ResolvedNames<'arena>,
) -> Option<FunctionLikeIdentifier> {
    match call {
        Call::Function(FunctionCall { function: Expression::Identifier(identifier), .. }) => {
            let function_name = resolved_names.get(&identifier);

            Some(FunctionLikeIdentifier::Function(word(function_name)))
        }
        Call::StaticMethod(StaticMethodCall {
            class: Expression::Identifier(class_identifier),
            method: ClassLikeMemberSelector::Identifier(method),
            ..
        }) => {
            let class_name = resolved_names.get(&class_identifier);

            let class_id = word(class_name);
            let method_id = word(method.value);

            Some(FunctionLikeIdentifier::Method(class_id, method_id))
        }
        _ => None,
    }
}

pub fn get_method_id_from_call(
    call: &Call<'_>,
    expression_types: &HashMap<(u32, u32), Rc<TUnion>>,
) -> Option<FunctionLikeIdentifier> {
    match call {
        Call::Method(MethodCall { object, method: ClassLikeMemberSelector::Identifier(method), .. })
        | Call::NullSafeMethod(NullSafeMethodCall {
            object,
            method: ClassLikeMemberSelector::Identifier(method),
            ..
        }) => {
            let TAtomic::Object(TObject::Named(named_object)) =
                expression_types.get(&(object.span().start.offset, object.span().end.offset))?.types.first()?
            else {
                return None;
            };

            let method_id = word(method.value);

            Some(FunctionLikeIdentifier::Method(named_object.get_name(), method_id))
        }
        _ => None,
    }
}

/// Checks if a given string (`derived_path`) represents a property access (`->`, `::`)
/// or array element access (`[]`) that originates from a `base_path` string.
///
/// Note: This function only checks the *first character* of the access operator.
/// For `::`, it checks for the first colon. For `->`, it checks for the hyphen.
///
///
/// * `true` if `derived_path` is an access path derived from `base_path`.
/// * `false` otherwise (e.g., if `derived_path` doesn't start with `base_path`,
///   or if it does but is not followed by a recognized access operator character,
///   or if `derived_path` is identical to `base_path`).
#[inline]
pub fn is_derived_access_path(derived_path: Word, base_path: Word) -> bool {
    if !derived_path.may_be_access_path() {
        return false;
    }

    let derived = derived_path.as_bytes();
    let base = base_path.as_bytes();
    derived.starts_with(base) && derived.get(base.len()).is_some_and(|&b| b == b':' || b == b'-' || b == b'[')
}

/// Returns `true` when `node` contains an assignment.
pub(crate) fn has_assignment(node: mago_syntax::cst::Node<'_, '_>) -> bool {
    if matches!(node, mago_syntax::cst::Node::Assignment(_)) {
        return true;
    }

    let mut found = false;
    node.visit_children(|child| found = found || has_assignment(child));
    found
}

/// Merges the locals of code that may not have run into `block_context`: a changed variable
/// combines its old and new types, and a new variable becomes possibly undefined.
pub(crate) fn merge_conditional_locals<A>(
    context: &crate::context::Context<'_, '_, A>,
    block_context: &mut crate::context::block::BlockContext<'_>,
    previous_locals: &mago_word::WordMap<std::rc::Rc<TUnion>>,
) where
    A: mago_allocator::Arena,
{
    let mut conditional_paths = vec![];
    for (variable_id, current_type) in &mut block_context.locals {
        match previous_locals.get(variable_id) {
            Some(previous_type) if previous_type != current_type => {
                *current_type = std::rc::Rc::new(mago_codex::ttype::combine_union_types(
                    previous_type,
                    current_type,
                    context.codebase,
                    context.settings.combiner_options(),
                ));
            }
            Some(_) => {}
            None if variable_id.is_access_path() => {
                conditional_paths.push(*variable_id);
            }
            None => {
                let mut possibly_undefined = (**current_type).clone();
                possibly_undefined.set_possibly_undefined(true, None);
                *current_type = std::rc::Rc::new(possibly_undefined);
                block_context.possibly_undefined_variable_ids.insert(*variable_id);
            }
        }
    }

    for variable_id in conditional_paths {
        block_context.locals.remove(&variable_id);
    }
}
