use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_syntax::cst::ArgumentList;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Call;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::Parenthesized;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_word::Word;
use mago_word::ascii_lowercase_constant_name_word;
use mago_word::ascii_lowercase_word;
use mago_word::concat_word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::context::block::BlockContext;

/// The key a `method_exists()` check stores in `known_functions` for a method name; no function name starts with `::`.
pub fn method_exists_key(method_name: Word) -> Word {
    concat_word!(b"::", ascii_lowercase_word(method_name.as_bytes()).as_bytes())
}

pub fn is_static_method_proven(block_context: &BlockContext<'_>, method_name: Word) -> bool {
    !block_context.known_functions.is_empty()
        && block_context.known_functions.contains(&static_method_exists_key(method_name))
}

fn static_method_exists_key(method_name: Word) -> Word {
    concat_word!(b"static::", ascii_lowercase_word(method_name.as_bytes()).as_bytes())
}

pub fn is_static_property_proven(block_context: &BlockContext<'_>, property_name: Word) -> bool {
    !block_context.known_functions.is_empty()
        && block_context.known_functions.contains(&static_property_exists_key(property_name))
}

fn static_property_exists_key(property_name: Word) -> Word {
    concat_word!(b"static->", property_name.as_bytes())
}

pub fn is_late_static(atomic: &TAtomic) -> bool {
    match atomic {
        TAtomic::Object(TObject::Named(named)) => named.is_static,
        TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. })) => {
            is_late_static(constraint)
        }
        _ => false,
    }
}

/// Extracts `function_exists`, `method_exists` and `defined` calls from a condition expression.
pub fn extract_function_constant_existence(
    expression: &Expression<'_>,
    artifacts: &AnalysisArtifacts,
    block_context: &mut BlockContext<'_>,
    negated: bool,
) {
    match expression {
        Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::Not(_), operand }) => {
            extract_function_constant_existence(operand, artifacts, block_context, !negated);
        }
        Expression::Binary(Binary { lhs, operator: BinaryOperator::And(_) | BinaryOperator::LowAnd(_), rhs })
            if !negated =>
        {
            extract_function_constant_existence(lhs, artifacts, block_context, negated);
            extract_function_constant_existence(rhs, artifacts, block_context, negated);
        }
        Expression::Binary(Binary { lhs, operator: BinaryOperator::Or(_) | BinaryOperator::LowOr(_), rhs })
            if negated =>
        {
            extract_function_constant_existence(lhs, artifacts, block_context, negated);
            extract_function_constant_existence(rhs, artifacts, block_context, negated);
        }
        Expression::Call(Call::Function(FunctionCall { function: Expression::Identifier(ident), argument_list }))
            if !negated =>
        {
            let func_name = ident.value().trim_prefix(b"\\").to_ascii_lowercase();
            match func_name.as_slice() {
                b"function_exists" | b"is_callable" => {
                    if let Some(name) = get_first_literal_string_arg(argument_list, artifacts, false) {
                        block_context.known_functions.insert(name);
                    }
                }
                b"defined" => {
                    if let Some(name) = get_first_literal_string_arg(argument_list, artifacts, true) {
                        block_context.known_constants.insert(name);
                    }

                    if let Some(constant) = get_defined_class_constant_name(argument_list, artifacts) {
                        block_context.known_constants.insert(concat_word!(b"::", constant));
                    }
                }
                b"property_exists" => {
                    let argument_type = |index: usize| {
                        argument_list
                            .arguments
                            .get(index)
                            .and_then(|argument| artifacts.get_expression_type(argument.value()))
                    };

                    if let Some(name) =
                        argument_type(1).and_then(|property_type| property_type.get_single_literal_string_value())
                        && argument_type(0).is_some_and(|object_type| {
                            object_type.is_single() && is_late_static(object_type.get_single())
                        })
                    {
                        block_context.known_functions.insert(static_property_exists_key(word(name)));
                    }
                }
                b"method_exists" => {
                    let argument_type = |index: usize| {
                        argument_list
                            .arguments
                            .get(index)
                            .and_then(|argument| artifacts.get_expression_type(argument.value()))
                    };

                    if let Some(name) =
                        argument_type(1).and_then(|method_type| method_type.get_single_literal_string_value())
                    {
                        let name = word(name);
                        block_context.known_functions.insert(method_exists_key(name));

                        if argument_type(0).is_some_and(|object_type| {
                            object_type.is_single() && is_late_static(object_type.get_single())
                        }) {
                            block_context.known_functions.insert(static_method_exists_key(name));
                        }
                    }
                }
                _ => {}
            }
        }
        Expression::Parenthesized(Parenthesized { expression, .. }) => {
            extract_function_constant_existence(expression, artifacts, block_context, negated);
        }
        _ => {}
    }
}

/// The constant `defined()` checks when its argument names a class constant: `'Foo::NAME'` or `$class . '::NAME'`.
fn get_defined_class_constant_name<'artifacts>(
    argument_list: &ArgumentList,
    artifacts: &'artifacts AnalysisArtifacts,
) -> Option<&'artifacts [u8]> {
    let argument = argument_list.arguments.first()?.value();
    let literal = match argument {
        Expression::Binary(Binary { operator: BinaryOperator::StringConcat(_), rhs, .. }) => {
            artifacts.get_expression_type(rhs)?.get_single_literal_string_value()?.strip_prefix(b"::")?
        }
        _ => {
            let value = artifacts.get_expression_type(argument)?.get_single_literal_string_value()?;
            let position = value.windows(2).position(|window| window == b"::")?;
            &value[position + 2..]
        }
    };

    (!literal.is_empty()).then_some(literal)
}

fn get_first_literal_string_arg(
    argument_list: &ArgumentList,
    artifacts: &AnalysisArtifacts,
    constant: bool,
) -> Option<Word> {
    argument_list
        .arguments
        .first()
        .map(mago_syntax::cst::Argument::value)
        .and_then(|expr| artifacts.get_expression_type(expr))
        .and_then(|ty| ty.get_single_literal_string_value())
        .map(|s| s.trim_prefix(b"\\"))
        .map(|s| if constant { ascii_lowercase_constant_name_word(s) } else { ascii_lowercase_word(s) })
}
