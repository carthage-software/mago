use mago_allocator::Arena;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

use crate::expression::access::property_access::is_isset_from_loop_mixed;
use crate::expression::binary::concat::php_float_string;
use crate::utils::php_emulation::str_is_numeric_bytes;
use mago_bytes::BytesDisplay;
use mago_codex::assertion::Assertion;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::operator_overloading::OperandAcceptance;
use mago_codex::operator_overloading::OperandSide;
use mago_codex::operator_overloading::get_operation_handler;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::mixed::TMixed;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::float::php_float_to_int;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combiner;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_int;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_mixed_maybe_from_loop;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_non_negative_int;
use mago_codex::ttype::get_positive_int;
use mago_codex::ttype::shared::INT_ATOMIC;
use mago_codex::ttype::shared::ONE_INT_ATOMIC;
use mago_codex::ttype::shared::ZERO_INT_ATOMIC;
use mago_codex::ttype::union::TUnion;
use mago_codex::utils::php_integer_power;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;

use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::binary::analyze_operands;
use crate::expression::operator_overloading::is_xml_number;
use crate::expression::operator_overloading::report_disabled_operator_overloading;

#[inline]
pub fn analyze_arithmetic_operation<'ctx, 'arena, A>(
    binary: &Binary<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let was_inside_general_use = block_context.flags.inside_general_use();
    block_context.flags.set_inside_general_use(true);
    analyze_operands(binary, context, block_context, artifacts)?;
    block_context.flags.set_inside_general_use(was_inside_general_use);

    let fallback = Rc::new(get_mixed());
    let left_type = artifacts.get_rc_expression_type(&binary.lhs).cloned().unwrap_or_else(|| Rc::clone(&fallback));
    let right_type = artifacts.get_rc_expression_type(&binary.rhs).cloned().unwrap_or_else(|| Rc::clone(&fallback));
    if matches!(
        binary.operator,
        BinaryOperator::Addition(_) | BinaryOperator::Subtraction(_) | BinaryOperator::Multiplication(_)
    ) && is_same_template(&left_type, &right_type)
    {
        assign_arithmetic_type(artifacts, (*left_type).clone(), binary);
        return Ok(());
    }

    let left_type = generic_bound(&left_type).map_or(left_type, Rc::new);
    let right_type = generic_bound(&right_type).map_or(right_type, Rc::new);
    let split_left_type = split_array_key(&left_type);
    let split_right_type = split_array_key(&right_type);
    let (is_left_array_key, is_right_array_key) = (split_left_type.is_some(), split_right_type.is_some());
    let left_type = split_left_type.map_or(left_type, Rc::new);
    let right_type = split_right_type.map_or(right_type, Rc::new);
    let (left_type, right_type) = if matches!(
        binary.operator,
        BinaryOperator::Addition(_)
            | BinaryOperator::Subtraction(_)
            | BinaryOperator::Multiplication(_)
            | BinaryOperator::Division(_)
            | BinaryOperator::Exponentiation(_)
    ) && !left_type.has_object_type()
        && !right_type.has_object_type()
    {
        (
            numeric_string_literals_as_numbers(&left_type).map_or(left_type, Rc::new),
            numeric_string_literals_as_numbers(&right_type).map_or(right_type, Rc::new),
        )
    } else {
        (left_type, right_type)
    };

    if left_type.is_never() || right_type.is_never() {
        assign_arithmetic_type(artifacts, get_never(), binary);
        return Ok(());
    }

    if is_isset_from_loop_mixed(Some(&left_type)) || is_isset_from_loop_mixed(Some(&right_type)) {
        assign_arithmetic_type(artifacts, get_mixed_maybe_from_loop(true), binary);
        return Ok(());
    }

    let mut final_result_type: Option<TUnion> = None;

    if left_type.is_null() {
        context.collector.report_with_code(
            IssueCode::NullOperand,
            Issue::error("Left operand in arithmetic operation cannot be `null`.")
                .with_annotation(Annotation::primary(binary.lhs.span()).with_message("This is `null`."))
                .with_note("Performing arithmetic operations on `null` typically results in `0`.")
                .with_help("Ensure the left operand is a number (int/float) or a type that can be cast to a number."),
        );

        // In Psalm, null operand often leads to mixed result or halts analysis for this path.
        // Let's set result to mixed and return, similar to Psalm's behavior.
        final_result_type = Some(get_mixed());
    } else if left_type.is_nullable() && !left_type.ignore_nullable_issues() {
        context.collector.report_with_code(
            IssueCode::PossiblyNullOperand,
            Issue::warning(format!(
                "Left operand in arithmetic operation might be `null` (type `{}`).",
                left_type.get_id()
            ))
            .with_annotation(Annotation::primary(binary.lhs.span()).with_message("This might be `null`."))
            .with_note("Performing arithmetic operations on `null` typically results in `0`.")
            .with_help(
                "Ensure the left operand is non-null before the operation, potentially using checks or assertions.",
            ),
        );
    }

    if right_type.is_null() {
        context.collector.report_with_code(
            IssueCode::NullOperand,
            Issue::error("Right operand in arithmetic operation cannot be `null`.")
                .with_annotation(Annotation::primary(binary.rhs.span()).with_message("This is `null`."))
                .with_note("Performing arithmetic operations on `null` typically results in `0`.")
                .with_help("Ensure the right operand is a number (int/float) or a type that can be cast to a number."),
        );

        final_result_type = Some(get_mixed());
    } else if right_type.is_nullable() && !right_type.ignore_nullable_issues() {
        context.collector.report_with_code(
            IssueCode::PossiblyNullOperand,
            Issue::warning(format!(
                "Right operand in arithmetic operation might be `null` (type `{}`).",
                right_type.get_id()
            ))
            .with_annotation(Annotation::primary(binary.rhs.span()).with_message("This might be `null`"))
            .with_note("Performing arithmetic operations on `null` typically results in `0`.")
            .with_help(
                "Ensure the right operand is non-null before the operation, potentially using checks or assertions.",
            ),
        );
    }

    if let Some(final_result_type) = final_result_type {
        assign_arithmetic_type(artifacts, final_result_type, binary);

        return Ok(());
    }

    let is_bitwise = matches!(
        binary.operator,
        BinaryOperator::BitwiseAnd(_)
            | BinaryOperator::BitwiseOr(_)
            | BinaryOperator::BitwiseXor(_)
            | BinaryOperator::LeftShift(_)
            | BinaryOperator::RightShift(_)
    );

    if (is_bitwise || matches!(binary.operator, BinaryOperator::Modulo(_)))
        && !left_type.has_object_type()
        && !right_type.has_object_type()
    {
        let operator = BytesDisplay(binary.operator.as_bytes());
        report_fractional_float_operand(
            context,
            binary.lhs.span(),
            &left_type,
            &format!("Left operand of `{operator}`"),
        );
        report_fractional_float_operand(
            context,
            binary.rhs.span(),
            &right_type,
            &format!("Right operand of `{operator}`"),
        );
    }

    if left_type.is_false() && !is_bitwise {
        context.collector.report_with_code(
            IssueCode::FalseOperand,
            Issue::warning(
                "Left operand in arithmetic operation is `false`.",
            )
            .with_annotation(Annotation::primary(binary.lhs.span()).with_message("This is `false`"))
            .with_note("Performing arithmetic operations on `false` typically results in `0`.")
            .with_help(
                "Ensure the left operand is a number (int/float). Using `false` directly in arithmetic is discouraged.",
            ),
        );
        // We'll treat it as 0 in the loop below, but the warning is issued.
        // If *only* false, Psalm might bail; let's continue for now
    } else if left_type.is_falsable() && !left_type.ignore_falsable_issues() && !is_bitwise {
        context.collector.report_with_code(
            IssueCode::PossiblyFalseOperand,
            Issue::warning(format!(
                "Left operand in arithmetic operation might be `false` (type `{}`).",
                left_type.get_id()
            ))
            .with_annotation(
                Annotation::primary(binary.lhs.span())
                    .with_message("This might be `false`.")
            )
            .with_note(
                "Performing arithmetic operations on `false` typically results in `0`."
            )
            .with_help(
                "Ensure the left operand is non-falsy before the operation, or explicitly cast if coercion is intended."
            ),
        );
    }

    if right_type.is_false() && !is_bitwise {
        context.collector.report_with_code(
            IssueCode::FalseOperand,
            Issue::warning(
                "Right operand in arithmetic operation is `false`."
            )
            .with_annotation(
                Annotation::primary(binary.rhs.span())
                    .with_message("This is `false`.")
            )
            .with_note(
                "Performing arithmetic operations on `false` typically results in `0` after a warning/notice."
            )
            .with_help(
                "Ensure the right operand is a number (int/float). Using `false` directly in arithmetic is discouraged."
            ),
        );
    } else if right_type.is_falsable() && !right_type.ignore_falsable_issues() && !is_bitwise {
        context.collector.report_with_code(
            IssueCode::PossiblyFalseOperand,
            Issue::warning(format!(
                "Right operand in arithmetic operation might be `false` (type `{}`).",
                right_type.get_id()
            ))
            .with_annotation(
                Annotation::primary(binary.rhs.span())
                    .with_message("This might be `false`.")
            )
            .with_note(
                "Performing arithmetic operations on `false` typically results in `0`."
            )
            .with_help(
                "Ensure the right operand is non-falsy before the operation, or explicitly cast if coercion is intended."
            ),
        );
    }

    let mut result_atomic_types: Vec<TAtomic> = Vec::new();
    let mut invalid_left_messages: Vec<(String, Span)> = Vec::new();
    let mut invalid_right_messages: Vec<(String, Span)> = Vec::new();
    let mut has_valid_left_operand = false;
    let mut has_valid_right_operand = false;
    let mut overloading_class_names: Vec<&'static str> = Vec::new();
    let mut has_pair_without_overloading = false;

    let left_atomic_types = left_type
        .types
        .iter()
        .cloned()
        .flat_map(|atomic| {
            if let TAtomic::GenericParameter(parameter) = atomic {
                Arc::unwrap_or_clone(parameter.constraint).types.into_owned()
            } else if is_xml_number(&atomic, context.codebase) {
                vec![TAtomic::Scalar(TScalar::int()), TAtomic::Scalar(TScalar::float())]
            } else {
                vec![atomic]
            }
        })
        .collect::<VecDeque<_>>();

    let right_atomic_types = right_type
        .types
        .iter()
        .cloned()
        .flat_map(|atomic| {
            if let TAtomic::GenericParameter(parameter) = atomic {
                Arc::unwrap_or_clone(parameter.constraint).types.into_owned()
            } else if is_xml_number(&atomic, context.codebase) {
                vec![TAtomic::Scalar(TScalar::int()), TAtomic::Scalar(TScalar::float())]
            } else {
                vec![atomic]
            }
        })
        .collect::<Vec<_>>();

    for left_operand in &left_atomic_types {
        if left_operand.is_null() {
            continue;
        }

        let left_atomic = bool_as_int(left_operand);

        for right_operand in &right_atomic_types {
            if right_operand.is_null() {
                continue;
            }

            let right_atomic = bool_as_int(right_operand);

            let mut pair_result_atomics: Vec<TAtomic> = Vec::new();
            let mut invalid_pair = false;
            let mut is_overloaded_pair = false;

            if left_atomic.is_mixed() {
                context.collector.report_with_code(
                    IssueCode::MixedOperand,
                    Issue::error(
                        "Left operand in binary operation has type `mixed`."
                    )
                    .with_annotation(
                        Annotation::primary(binary.lhs.span())
                            .with_message("Operand is `mixed`.")
                    )
                    .with_note(
                        "Performing operations on `mixed` is unsafe as the actual runtime type is unknown."
                    )
                    .with_help(
                        "Ensure the left operand has a known type (e.g., `int`, `float`, `string`) using type hints, assertions, or checks."
                    ),
                );

                pair_result_atomics.push(TAtomic::Mixed(TMixed::new()));
                if !right_atomic.is_mixed() {
                    has_valid_right_operand = true;
                }
            }

            if right_atomic.is_mixed() {
                context.collector.report_with_code(
                    IssueCode::MixedOperand,
                    Issue::error(
                        "Right operand in binary operation has type `mixed`."
                    )
                    .with_annotation(
                        Annotation::primary(binary.rhs.span())
                            .with_message("Operand is `mixed`.")
                    )
                    .with_note(
                        "Performing operations on `mixed` is unsafe as the actual runtime type is unknown."
                    )
                    .with_help(
                        "Ensure the right operand has a known type (e.g., `int`, `float`, `string`) using type hints, assertions, or checks."
                    ),
                );

                if !pair_result_atomics.iter().any(mago_codex::ttype::atomic::TAtomic::is_mixed) {
                    pair_result_atomics.push(TAtomic::Mixed(TMixed::new()));
                }
                if !left_atomic.is_mixed() {
                    has_valid_left_operand = true;
                }
            }

            if left_atomic.is_mixed() || right_atomic.is_mixed() {
                result_atomic_types.extend(pair_result_atomics);
                continue;
            }

            if matches!(binary.operator, BinaryOperator::Addition(_))
                && (left_atomic.is_array() || right_atomic.is_array())
            {
                if let (TAtomic::Array(left_array), TAtomic::Array(right_array)) = (left_atomic, right_atomic) {
                    let combined = compose_array_plus(left_array, right_array, context);

                    pair_result_atomics.extend(combined);

                    has_valid_left_operand = true;
                    has_valid_right_operand = true;
                } else if left_atomic.is_array() {
                    invalid_right_messages.push((
                        format!("Cannot add array to non-array type {}", right_atomic.get_id()),
                        binary.rhs.span(),
                    ));

                    has_valid_left_operand = true;
                    invalid_pair = true;
                } else {
                    invalid_left_messages.push((
                        format!("Cannot add {} to non-array type array", left_atomic.get_id()),
                        binary.lhs.span(),
                    ));

                    has_valid_right_operand = true;
                    invalid_pair = true;
                }
            } else if is_bitwise
                && matches!(
                    binary.operator,
                    BinaryOperator::BitwiseAnd(_) | BinaryOperator::BitwiseOr(_) | BinaryOperator::BitwiseXor(_)
                )
                && left_atomic.is_any_string()
                && right_atomic.is_any_string()
            {
                pair_result_atomics.push(string_bitwise_result(&binary.operator, left_atomic, right_atomic));
                has_valid_left_operand = true;
                has_valid_right_operand = true;
            } else if let Some((class, instance_side)) =
                get_operation_handler(&binary.operator, left_operand, right_operand)
            {
                let name = class.get_name();
                let left_is_instance = instance_side == OperandSide::Left;
                let left_acceptance =
                    if left_is_instance { OperandAcceptance::Accepted } else { class.accepts_operand(left_operand) };
                let right_acceptance = if left_is_instance && is_exponent_or_shift(&binary.operator) {
                    class.accepts_exponent_or_shift_amount(
                        right_operand,
                        matches!(binary.operator, BinaryOperator::LeftShift(_) | BinaryOperator::RightShift(_)),
                    )
                } else {
                    class.accepts_operand(right_operand)
                };
                let left_is_valid = left_acceptance != OperandAcceptance::Rejected;
                let right_is_valid = right_acceptance != OperandAcceptance::Rejected;
                let is_division_by_zero = right_is_valid
                    && matches!(binary.operator, BinaryOperator::Division(_) | BinaryOperator::Modulo(_))
                    && class.is_literal_zero(right_atomic);

                if left_is_valid {
                    has_valid_left_operand = true;
                }

                if left_acceptance != OperandAcceptance::Accepted {
                    invalid_left_messages.push((
                        format!("Cannot use {} as an operand with {name}", left_operand.get_id()),
                        binary.lhs.span(),
                    ));
                }

                if right_acceptance != OperandAcceptance::Accepted {
                    let message = match binary.operator {
                        BinaryOperator::Exponentiation(_) if left_is_instance => {
                            format!("Cannot raise {name} to the power of {}", right_operand.get_id())
                        }
                        BinaryOperator::LeftShift(_) | BinaryOperator::RightShift(_) if left_is_instance => {
                            format!("Cannot shift {name} by {}", right_operand.get_id())
                        }
                        _ => format!("Cannot use {} as an operand with {name}", right_operand.get_id()),
                    };

                    invalid_right_messages.push((message, binary.rhs.span()));
                }

                if is_division_by_zero {
                    invalid_right_messages.push(("Division or modulo by zero".to_string(), binary.rhs.span()));
                    result_atomic_types.push(TAtomic::Never);
                } else if right_is_valid {
                    has_valid_right_operand = true;
                }

                if left_is_valid && right_is_valid && !is_division_by_zero {
                    pair_result_atomics.extend(class.get_result_atomics(
                        &binary.operator,
                        if left_is_instance { right_operand } else { left_operand },
                    ));
                    is_overloaded_pair = true;
                    if !overloading_class_names.contains(&name) {
                        overloading_class_names.push(name);
                    }
                } else {
                    invalid_pair = true;
                }
            } else if left_atomic.is_numeric() && right_atomic.is_numeric() {
                if let Some(reason) = definite_arithmetic_runtime_error(&binary.operator, right_atomic) {
                    invalid_right_messages.push((reason, binary.rhs.span()));
                    pair_result_atomics.push(TAtomic::Never);
                    result_atomic_types.extend(pair_result_atomics);
                    continue;
                }

                let mut numeric_results = determine_numeric_result(&binary.operator, left_atomic, right_atomic);

                if context.settings.strict_arithmetic
                    && let (TAtomic::Scalar(TScalar::Integer(left_int)), TAtomic::Scalar(TScalar::Integer(right_int))) =
                        (left_atomic, right_atomic)
                {
                    add_overflow_float(&binary.operator, *left_int, *right_int, &mut numeric_results);
                }

                if numeric_results.iter().any(|a| matches!(a, TAtomic::Never)) {
                    invalid_pair = true;
                    if matches!(binary.operator, BinaryOperator::Division(_) | BinaryOperator::Modulo(_)) {
                        let right_is_zero = matches!(right_atomic.get_literal_int_value(), Some(0))
                            || matches!(right_atomic.get_literal_float_value(), Some(0.0));

                        if right_is_zero {
                            invalid_right_messages.push(("Division or modulo by zero".to_string(), binary.rhs.span()));
                            pair_result_atomics.push(TAtomic::Never);
                        } else {
                            pair_result_atomics.extend(numeric_results);
                        }
                    } else {
                        pair_result_atomics.extend(numeric_results);
                    }
                } else {
                    pair_result_atomics.extend(numeric_results);
                    has_valid_left_operand = true;
                    has_valid_right_operand = true;
                }
            } else if left_atomic.is_numeric() {
                invalid_right_messages.push((
                    format!("Cannot perform arithmetic operation with non-numeric type {}", right_atomic.get_id()),
                    binary.rhs.span(),
                ));
                has_valid_left_operand = true;
                invalid_pair = true;
            } else if right_atomic.is_numeric() {
                invalid_left_messages.push((
                    format!("Cannot perform arithmetic operation with non-numeric type {}", left_atomic.get_id()),
                    binary.lhs.span(),
                ));
                has_valid_right_operand = true;
                invalid_pair = true;
            } else {
                invalid_left_messages.push((
                    format!("Cannot perform arithmetic operation on type {}", left_atomic.get_id()),
                    binary.lhs.span(),
                ));

                invalid_right_messages.push((
                    format!("Cannot perform arithmetic operation on type {}", right_atomic.get_id()),
                    binary.rhs.span(),
                ));

                invalid_pair = true;
            }

            if !invalid_pair {
                has_pair_without_overloading |= !is_overloaded_pair;
                result_atomic_types.extend(pair_result_atomics);
            } else if !(left_atomic.is_numeric() && right_atomic.is_numeric())
                && let Some(left_number) = number_read_from(left_atomic, is_left_array_key)
                && let Some(right_number) = number_read_from(right_atomic, is_right_array_key)
            {
                result_atomic_types.extend(determine_numeric_result(&binary.operator, &left_number, &right_number));
            }
        }
    }

    if invalid_left_messages.is_empty() && invalid_right_messages.is_empty() {
        report_disabled_operator_overloading(
            context,
            binary.span(),
            binary.operator.as_bytes(),
            &overloading_class_names,
            !has_pair_without_overloading,
        );
    }

    if !invalid_left_messages.is_empty() {
        let issue_kind =
            if has_valid_left_operand { IssueCode::PossiblyInvalidOperand } else { IssueCode::InvalidOperand };

        let mut issue = if has_valid_left_operand {
            Issue::warning("Possibly invalid type for left operand.")
        } else {
            Issue::error("Invalid type for left operand.")
        };

        let mut is_first = true;
        for (msg, span) in invalid_left_messages {
            issue = issue.with_annotation(if is_first {
                Annotation::primary(span).with_message(msg)
            } else {
                Annotation::secondary(span).with_message(msg)
            });

            is_first = false;
        }

        context.collector.report_with_code(
            issue_kind,
                issue
                    .with_note(
                        "The type(s) of the left operand are not compatible with this binary operation."
                    )
                    .with_help(
                        "Ensure the left operand has a type suitable for this operation (e.g., number for arithmetic, string for concatenation)."
                    )

        );
    }

    if !invalid_right_messages.is_empty() {
        let issue_kind =
            if has_valid_right_operand { IssueCode::PossiblyInvalidOperand } else { IssueCode::InvalidOperand };

        let mut issue = if has_valid_right_operand {
            Issue::warning("Possibly invalid type for right operand.")
        } else {
            Issue::error("Invalid type for right operand.")
        };

        let mut is_first = true;
        for (msg, span) in invalid_right_messages {
            issue = issue.with_annotation(if is_first {
                Annotation::primary(span).with_message(msg)
            } else {
                Annotation::secondary(span).with_message(msg)
            });

            is_first = false;
        }

        context.collector.report_with_code(
            issue_kind,

                issue
                    .with_note(
                        "The type(s) of the right operand are not compatible with this binary operation."
                    )
                    .with_help(
                        "Ensure the right operand has a type suitable for this operation (e.g., number for arithmetic, string for concatenation)."
                    )
        );
    }

    let final_type =
        infer_subtraction_type_from_active_relation(context, block_context, binary, &left_type, &right_type)
            .unwrap_or_else(|| {
                if result_atomic_types.is_empty() {
                    if matches!(binary.operator, BinaryOperator::Modulo(_)) { get_int() } else { get_mixed() }
                } else {
                    TUnion::from_vec(combiner::combine(
                        result_atomic_types,
                        context.codebase,
                        context.settings.combiner_options(),
                    ))
                }
            });

    assign_arithmetic_type(artifacts, final_type, binary);

    Ok(())
}

fn is_same_template(left: &TUnion, right: &TUnion) -> bool {
    matches!(
        (left.types.as_ref(), right.types.as_ref()),
        ([TAtomic::GenericParameter(left)], [TAtomic::GenericParameter(right)])
            if left.parameter_name == right.parameter_name && left.defining_entity == right.defining_entity
    )
}

/// An `array-key` operand is an `int` or a `string`, so only its string half is invalid.
/// The numbers PHP reads from a union of literal numeric strings, so arithmetic on them folds.
fn numeric_string_literals_as_numbers(union: &TUnion) -> Option<TUnion> {
    union
        .types
        .iter()
        .map(|atomic| {
            if matches!(atomic, TAtomic::Scalar(TScalar::String(string)) if string.is_decimal_int == Some(true)) {
                return Some(TAtomic::Scalar(TScalar::int()));
            }

            let value = atomic.get_literal_string_value().filter(|value| str_is_numeric_bytes(value))?;
            let value = std::str::from_utf8(value).ok()?.trim_ascii();

            Some(TAtomic::Scalar(match value.parse::<i64>() {
                Ok(value) => TScalar::literal_int(value),
                Err(_) => TScalar::literal_float(value.parse::<f64>().ok()?),
            }))
        })
        .collect::<Option<Vec<_>>>()
        .map(TUnion::from_vec)
}

fn number_read_from(atomic: &TAtomic, is_array_key: bool) -> Option<Cow<'_, TAtomic>> {
    match atomic {
        _ if atomic.is_numeric() => Some(Cow::Borrowed(atomic)),
        TAtomic::Scalar(TScalar::String(_)) if !is_array_key && atomic.get_literal_string_value().is_none() => {
            Some(Cow::Owned(TAtomic::Scalar(TScalar::numeric_string())))
        }
        _ => None,
    }
}

fn split_array_key(union: &TUnion) -> Option<TUnion> {
    if !union.types.iter().any(|atomic| matches!(atomic, TAtomic::Scalar(TScalar::ArrayKey))) {
        return None;
    }

    let mut split = union.clone();
    split.types = split
        .types
        .iter()
        .flat_map(|atomic| match atomic {
            TAtomic::Scalar(TScalar::ArrayKey) => {
                vec![TAtomic::Scalar(TScalar::int()), TAtomic::Scalar(TScalar::string())]
            }
            atomic => vec![atomic.clone()],
        })
        .collect::<Vec<_>>()
        .into();

    Some(split)
}

fn generic_bound(union: &TUnion) -> Option<TUnion> {
    if !union.is_single() {
        return None;
    }

    let TAtomic::GenericParameter(generic_parameter) = union.get_single() else {
        return None;
    };

    (!generic_parameter.constraint.is_mixed()).then(|| (*generic_parameter.constraint).clone())
}

#[inline]
pub fn assign_arithmetic_type(artifacts: &mut AnalysisArtifacts, cond_type: TUnion, binary: &Binary<'_>) {
    let from_docblock = [binary.lhs, binary.rhs]
        .iter()
        .any(|operand| artifacts.get_expression_type(operand).is_some_and(TUnion::from_docblock));

    artifacts.set_expression_type(binary, cond_type.with_from_docblock(from_docblock));
}

/// Infer the sign of `left - right` from an exact, active variable relation.
fn infer_subtraction_type_from_active_relation<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    binary: &Binary<'arena>,
    left_type: &TUnion,
    right_type: &TUnion,
) -> Option<TUnion>
where
    A: Arena,
{
    if !matches!(binary.operator, BinaryOperator::Subtraction(_))
        || left_type.get_minimum_int_value().is_none()
        || right_type.get_minimum_int_value().is_none()
    {
        return None;
    }

    let assertion_context = context.get_assertion_context_from_block(block_context);
    let left_id = assertion_context.get_expression_id(binary.lhs)?;
    let right_id = assertion_context.get_expression_id(binary.rhs)?;

    for clause in &block_context.clauses {
        if clause.wedge || !clause.reconcilable || clause.possibilities.len() != 1 {
            continue;
        }

        let Some((&variable, assertions)) = clause.possibilities.iter().next() else {
            continue;
        };
        if assertions.len() != 1 {
            continue;
        }

        let Some(assertion) = assertions.values().next() else {
            continue;
        };

        match (variable, assertion) {
            (variable, Assertion::IsGreaterThanVariable(other)) if variable == left_id && *other == right_id => {
                return Some(get_positive_int());
            }
            (variable, Assertion::IsGreaterThanOrEqualVariable(other)) if variable == left_id && *other == right_id => {
                return Some(get_non_negative_int());
            }
            (variable, Assertion::IsLessThanVariable(other)) if variable == right_id && *other == left_id => {
                return Some(get_positive_int());
            }
            (variable, Assertion::IsLessThanOrEqualVariable(other)) if variable == right_id && *other == left_id => {
                return Some(get_non_negative_int());
            }
            _ => {}
        }
    }

    None
}

fn determine_numeric_result(op: &BinaryOperator<'_>, left: &TAtomic, right: &TAtomic) -> Vec<TAtomic> {
    let is_bitwise_op = matches!(
        op,
        BinaryOperator::BitwiseAnd(_)
            | BinaryOperator::BitwiseOr(_)
            | BinaryOperator::BitwiseXor(_)
            | BinaryOperator::LeftShift(_)
            | BinaryOperator::RightShift(_)
    );

    if is_bitwise_op {
        let to_int = |atomic: &TAtomic| match atomic {
            TAtomic::Scalar(TScalar::Integer(i)) => *i,
            TAtomic::Scalar(TScalar::Float(TFloat::Literal(v))) => TInteger::Literal(v.into_inner() as i64),
            _ => TInteger::Unspecified,
        };

        let left_int = to_int(left);
        let right_int = to_int(right);
        let combined = calculate_int_arithmetic(op, left_int, right_int).unwrap_or(TInteger::Unspecified);

        return vec![TAtomic::Scalar(TScalar::Integer(combined))];
    }

    match (left, right) {
        (TAtomic::Scalar(TScalar::Integer(left_int)), TAtomic::Scalar(TScalar::Integer(right_int))) => {
            if let Some(overflow) = integer_overflow_result(op, *left_int, *right_int) {
                return vec![TAtomic::Scalar(TScalar::Integer(overflow))];
            }

            let result = calculate_int_arithmetic(op, *left_int, *right_int);

            match result {
                Some(integer) => {
                    vec![TAtomic::Scalar(TScalar::Integer(integer))]
                }
                None => {
                    if matches!(op, BinaryOperator::Division(_)) {
                        if right_int.is_zero() {
                            vec![TAtomic::Never]
                        } else if let (Some(left), Some(right)) =
                            (left_int.get_literal_value(), right_int.get_literal_value())
                        {
                            vec![TAtomic::Scalar(TScalar::literal_float(left as f64 / right as f64))]
                        } else if let Some(quotients) = small_range_quotients(*left_int, *right_int) {
                            quotients
                        } else {
                            vec![TAtomic::Scalar(TScalar::int()), TAtomic::Scalar(TScalar::finite_float())]
                        }
                    } else if matches!(op, BinaryOperator::Exponentiation(_)) {
                        integer_power_result(*left_int, *right_int)
                    } else {
                        vec![TAtomic::Scalar(TScalar::int())]
                    }
                }
            }
        }
        (TAtomic::Scalar(TScalar::Float(_)), _) | (_, TAtomic::Scalar(TScalar::Float(_))) => match op {
            BinaryOperator::Modulo(_) => {
                let right_f = match right {
                    TAtomic::Scalar(TScalar::Float(TFloat::Literal(v))) => Some(v.into_inner()),
                    TAtomic::Scalar(TScalar::Integer(i)) => i.get_literal_value().map(|v| v as f64),
                    _ => None,
                };

                if matches!(right_f, Some(v) if v == 0.0) {
                    vec![TAtomic::Never]
                } else {
                    vec![TAtomic::Scalar(TScalar::int())]
                }
            }
            _ => {
                let left_f = match left {
                    TAtomic::Scalar(TScalar::Float(float)) => float.get_literal_value(),
                    TAtomic::Scalar(TScalar::Integer(i)) => i.get_literal_value().map(|v| v as f64),
                    _ => None,
                };

                let right_f = match right {
                    TAtomic::Scalar(TScalar::Float(float)) => float.get_literal_value(),
                    TAtomic::Scalar(TScalar::Integer(i)) => i.get_literal_value().map(|v| v as f64),
                    _ => None,
                };

                if matches!(op, BinaryOperator::Division(_)) && right_f == Some(0.0) {
                    return vec![TAtomic::Never];
                }

                if let (Some(l), Some(r)) = (left_f, right_f) {
                    if matches!(op, BinaryOperator::Exponentiation(_))
                        && l == 0.0
                        && r < 0.0
                        && r.rem_euclid(2.0) == 1.0
                    {
                        return vec![
                            TAtomic::Scalar(TScalar::literal_float(f64::INFINITY)),
                            TAtomic::Scalar(TScalar::literal_float(f64::NEG_INFINITY)),
                        ];
                    }

                    let result = match op {
                        BinaryOperator::Addition(_) => Some(l + r),
                        BinaryOperator::Subtraction(_) => Some(l - r),
                        BinaryOperator::Multiplication(_) => Some(l * r),
                        BinaryOperator::Division(_) => Some(l / r),
                        BinaryOperator::Exponentiation(_) => Some(l.powf(r)),
                        _ => None,
                    };

                    if let Some(v) = result {
                        return vec![TAtomic::Scalar(TScalar::literal_float(v))];
                    }
                }

                float_result(op, left, right)
            }
        },
        _ => match op {
            BinaryOperator::Modulo(_) => vec![TAtomic::Scalar(TScalar::int())],
            _ => {
                vec![TAtomic::Scalar(TScalar::int()), TAtomic::Scalar(TScalar::float())]
            }
        },
    }
}

/// The floats an unfolded `left op right` can give. Finite operands give a finite result unless it may pass
/// `PHP_FLOAT_MAX`, which gives `INF` or `-INF`; `NAN` needs an infinite operand.
fn float_result(op: &BinaryOperator<'_>, left: &TAtomic, right: &TAtomic) -> Vec<TAtomic> {
    // The largest magnitude of a finite operand, `None` when it may be any finite float.
    let magnitude = |atomic: &TAtomic| match atomic {
        TAtomic::Scalar(TScalar::Integer(_)) => Some(Some(2f64.powi(63))),
        TAtomic::Scalar(TScalar::Float(TFloat::Literal(value))) => Some(Some(value.abs())),
        TAtomic::Scalar(TScalar::Float(TFloat::Finite | TFloat::UnspecifiedLiteral)) => Some(None),
        _ => None,
    };

    let (Some(left_magnitude), Some(right_magnitude)) = (magnitude(left), magnitude(right)) else {
        return vec![TAtomic::Scalar(TScalar::float())];
    };

    let stays_finite = match op {
        // Adding less than half the gap below `PHP_FLOAT_MAX` cannot round past it.
        BinaryOperator::Addition(_) | BinaryOperator::Subtraction(_) => {
            left_magnitude.zip(right_magnitude).is_some_and(|(left, right)| left + right <= f64::MAX)
                || [left_magnitude, right_magnitude].into_iter().flatten().any(|magnitude| magnitude < 2f64.powi(970))
        }
        BinaryOperator::Multiplication(_) => match (left_magnitude, right_magnitude) {
            (Some(left), Some(right)) => left * right <= f64::MAX,
            (Some(factor), None) | (None, Some(factor)) => factor <= 1.0,
            (None, None) => false,
        },
        // A zero divisor throws, so an int divisor is at least 1 in size.
        BinaryOperator::Division(_) => {
            let divisor = match right {
                TAtomic::Scalar(TScalar::Integer(_)) => Some(1.0),
                TAtomic::Scalar(TScalar::Float(TFloat::Literal(value))) => Some(value.abs()),
                _ => None,
            };

            divisor.is_some_and(|divisor| {
                divisor >= 1.0 || left_magnitude.is_some_and(|dividend| dividend / divisor <= f64::MAX)
            })
        }
        // `(-8.0) ** 0.5` is `NAN`.
        _ => return vec![TAtomic::Scalar(TScalar::float())],
    };

    if stays_finite {
        vec![TAtomic::Scalar(TScalar::finite_float())]
    } else {
        [TFloat::Finite, TFloat::PositiveInfinite, TFloat::NegativeInfinite]
            .map(|float| TAtomic::Scalar(TScalar::Float(float)))
            .to_vec()
    }
}

/// Compute the result of `string ^ string`, `string & string`, or
/// `string | string`. PHP applies the op byte-by-byte; the result is a string
/// whose length follows the operator (min for AND/XOR, max for OR). Falls
/// back to a generic `string` when either operand isn't a tracked literal.
fn string_bitwise_result(op: &BinaryOperator<'_>, left: &TAtomic, right: &TAtomic) -> TAtomic {
    let (Some(left_str), Some(right_str)) = (left.get_literal_string_value(), right.get_literal_string_value()) else {
        return TAtomic::Scalar(TScalar::string());
    };

    let left_bytes = left_str;
    let right_bytes = right_str;

    let result_bytes: Vec<u8> = match op {
        BinaryOperator::BitwiseAnd(_) => {
            let len = left_bytes.len().min(right_bytes.len());

            (0..len).map(|i| left_bytes[i] & right_bytes[i]).collect()
        }
        BinaryOperator::BitwiseXor(_) => {
            let len = left_bytes.len().min(right_bytes.len());

            (0..len).map(|i| left_bytes[i] ^ right_bytes[i]).collect()
        }
        BinaryOperator::BitwiseOr(_) => {
            let (longer, shorter) = if left_bytes.len() >= right_bytes.len() {
                (left_bytes, right_bytes)
            } else {
                (right_bytes, left_bytes)
            };

            longer
                .iter()
                .enumerate()
                .map(|(i, byte)| if i < shorter.len() { byte | shorter[i] } else { *byte })
                .collect()
        }
        _ => return TAtomic::Scalar(TScalar::string()),
    };

    match std::str::from_utf8(&result_bytes) {
        Ok(text) => TAtomic::Scalar(TScalar::literal_string(mago_word::word(text))),
        Err(_) => TAtomic::Scalar(TScalar::string()),
    }
}

/// `int + int`, `int - int` and `int * int` on bounded operands: a bound that leaves the int range is open.
/// Adds the float an int `+`, `-`, `*` or `**` gives once it leaves the int range, when it may (an open bound is
/// `PHP_INT_MIN` or `PHP_INT_MAX`): any finite float for `+`, `-` and `*`, any float for `**` (`10 ** 400` is `INF`).
fn add_overflow_float(op: &BinaryOperator<'_>, left: TInteger, right: TInteger, results: &mut Vec<TAtomic>) {
    if results.iter().any(|atomic| matches!(atomic, TAtomic::Scalar(TScalar::Float(_)))) {
        return;
    }

    let overflow = match op {
        BinaryOperator::Addition(_) | BinaryOperator::Subtraction(_) | BinaryOperator::Multiplication(_) => {
            let apply: fn(i128, i128) -> i128 = match op {
                BinaryOperator::Addition(_) => |a, b| a + b,
                BinaryOperator::Subtraction(_) => |a, b| a - b,
                _ => |a, b| a * b,
            };
            let bounds = |integer: TInteger| {
                let (minimum, maximum) = integer.get_bounds();
                [i128::from(minimum.unwrap_or(i64::MIN)), i128::from(maximum.unwrap_or(i64::MAX))]
            };

            if let (Some(left), Some(right)) = (left.get_literal_value(), right.get_literal_value())
                && let Err(_) = i64::try_from(apply(i128::from(left), i128::from(right)))
            {
                let value = match op {
                    BinaryOperator::Addition(_) => left as f64 + right as f64,
                    BinaryOperator::Subtraction(_) => left as f64 - right as f64,
                    _ => left as f64 * right as f64,
                };

                *results = vec![TAtomic::Scalar(TScalar::literal_float(value))];

                return;
            }

            bounds(left)
                .into_iter()
                .any(|left| bounds(right).into_iter().any(|right| i64::try_from(apply(left, right)).is_err()))
                .then(|| TAtomic::Scalar(TScalar::finite_float()))
        }
        BinaryOperator::Exponentiation(_) => {
            add_power_overflow_float(results);

            return;
        }
        _ => None,
    };

    if let Some(overflow) = overflow
        && !results.contains(&overflow)
    {
        results.push(overflow);
    }
}

/// Adds the float an int power gives once it leaves the int range, when it may (`10 ** 400` is `INF`).
pub(crate) fn add_power_overflow_float(results: &mut Vec<TAtomic>) {
    let open = results.iter().any(|atomic| {
        matches!(atomic, TAtomic::Scalar(TScalar::Integer(integer)) if integer.get_bounds().0.is_none() || integer.get_bounds().1.is_none())
    });

    if open && !results.iter().any(TAtomic::is_float) {
        results.push(TAtomic::Scalar(TScalar::float()));
    }
}

fn integer_overflow_result(op: &BinaryOperator<'_>, left: TInteger, right: TInteger) -> Option<TInteger> {
    let apply: fn(i128, i128) -> i128 = match op {
        BinaryOperator::Addition(_) => |a, b| a + b,
        BinaryOperator::Subtraction(_) => |a, b| a - b,
        BinaryOperator::Multiplication(_) => |a, b| a * b,
        _ => return None,
    };

    let (Some(left_min), Some(left_max)) = left.get_bounds() else { return None };
    let (Some(right_min), Some(right_max)) = right.get_bounds() else { return None };

    let corners = [
        apply(i128::from(left_min), i128::from(right_min)),
        apply(i128::from(left_min), i128::from(right_max)),
        apply(i128::from(left_max), i128::from(right_min)),
        apply(i128::from(left_max), i128::from(right_max)),
    ];

    let (minimum, maximum) = (corners.iter().min()?, corners.iter().max()?);
    let (minimum, maximum) = (i64::try_from(*minimum).ok(), i64::try_from(*maximum).ok());
    if minimum.is_some() && maximum.is_some() {
        return None;
    }

    Some(TInteger::from_bounds(minimum, maximum))
}

/// `int ** int` is a float when the exponent is negative or the result overflows.
pub(crate) fn integer_power_result(base: TInteger, exponent: TInteger) -> Vec<TAtomic> {
    if let (Some(base), Some(exponent)) = (base.get_literal_value(), exponent.get_literal_value()) {
        let value = match u64::try_from(exponent) {
            Ok(exponent) => match php_integer_power(base, exponent) {
                Ok(value) => return vec![TAtomic::Scalar(TScalar::literal_int(value))],
                Err(value) => value,
            },
            Err(_) => (base as f64).powf(exponent as f64),
        };

        return vec![if value.is_finite() {
            TAtomic::Scalar(TScalar::literal_float(value))
        } else {
            TAtomic::Scalar(TScalar::float())
        }];
    }

    if let Some(range) = integer_power_range(base, exponent) {
        return vec![TAtomic::Scalar(TScalar::Integer(range))];
    }

    match exponent.get_bounds() {
        (Some(minimum), _) if minimum >= 0 => vec![TAtomic::Scalar(TScalar::int())],
        (_, Some(maximum)) if maximum < 0 => vec![TAtomic::Scalar(TScalar::float())],
        _ => vec![TAtomic::Scalar(TScalar::int()), TAtomic::Scalar(TScalar::float())],
    }
}

fn integer_power_range(base: TInteger, exponent: TInteger) -> Option<TInteger> {
    let exponent = u32::try_from(exponent.get_literal_value()?).ok()?;
    if exponent == 0 {
        return Some(TInteger::literal(1));
    }

    let power = |value: i64| value.checked_pow(exponent);
    let raise = |bound: Option<i64>| bound.map_or(Some(None), |value| power(value).map(Some));
    let (lower, upper) = base.get_bounds();

    let (lower, upper) = if exponent % 2 == 1 {
        (raise(lower)?, raise(upper)?)
    } else {
        let smallest = match (lower, upper) {
            (Some(lower), _) if lower > 0 => power(lower)?,
            (_, Some(upper)) if upper < 0 => power(upper.checked_abs()?)?,
            _ => 0,
        };
        let largest = match (lower, upper) {
            (Some(lower), Some(upper)) => {
                Some(power(i64::try_from(lower.unsigned_abs().max(upper.unsigned_abs())).ok()?)?)
            }
            _ => None,
        };

        (Some(smallest), largest)
    };

    Some(TInteger::from_bounds(lower, upper))
}

fn calculate_int_arithmetic(op: &BinaryOperator<'_>, left: TInteger, right: TInteger) -> Option<TInteger> {
    use TInteger::Literal;
    use TInteger::Unspecified;

    let result = match op {
        BinaryOperator::Addition(_) => left + right,
        BinaryOperator::Subtraction(_) => left - right,
        BinaryOperator::Multiplication(_) => left * right,
        BinaryOperator::Modulo(_) => left % right,
        BinaryOperator::BitwiseAnd(_) => left & right,
        BinaryOperator::BitwiseOr(_) => left | right,
        BinaryOperator::BitwiseXor(_) => left ^ right,
        BinaryOperator::LeftShift(_) => left << right,
        BinaryOperator::RightShift(_) => left >> right,
        BinaryOperator::Division(_) => match (left, right) {
            (Literal(l_val), Literal(r_val)) => match l_val.checked_rem(r_val) {
                Some(0) => l_val.checked_div(r_val).map_or(Unspecified, Literal),
                _ => Unspecified,
            },
            _ => Unspecified,
        },
        BinaryOperator::Exponentiation(_) => match (left, right) {
            (Literal(l_val), Literal(r_val)) => {
                if r_val < 0 {
                    Unspecified
                } else {
                    match r_val.try_into() {
                        Ok(exponent_u32) => l_val.checked_pow(exponent_u32).map_or(Unspecified, TInteger::Literal),
                        Err(_) => Unspecified,
                    }
                }
            }
            _ => Unspecified,
        },
        _ => return None,
    };

    let result = result.normalized();
    if result.is_unspecified() { None } else { Some(result) }
}

/// Reports a float literal with a fraction (or out of the int range) where PHP converts it to an int.
pub(crate) fn report_fractional_float_operand<A>(
    context: &mut Context<'_, '_, A>,
    operand_span: Span,
    operand_type: &TUnion,
    operand_description: &str,
) where
    A: Arena,
{
    let Some(value) = operand_type.types.iter().find_map(|atomic| {
        atomic
            .get_literal_float_value()
            .filter(|value| value.fract() != 0.0 || *value < i64::MIN as f64 || *value >= -(i64::MIN as f64))
            .filter(|value| {
                value.is_finite() || !operand_type.types.contains(&TAtomic::Scalar(TScalar::Float(TFloat::Finite)))
            })
    }) else {
        return;
    };

    let text = php_float_string(value);
    let representable = value.is_finite() && value >= i64::MIN as f64 && value < -(i64::MIN as f64);
    context.collector.report_with_code(
        IssueCode::ImplicitFloatToIntCast,
        Issue::warning(format!(
            "{operand_description} is converted to the int `{}`, which loses the value of `{text}`.",
            php_float_to_int(value)
        ))
        .with_annotation(
            Annotation::primary(operand_span).with_message(format!("This float (`{text}`) does not fit an int exactly")),
        )
        .with_note(if representable {
            "PHP drops the fraction and emits \"Deprecated: Implicit conversion from float to int loses precision\" (since PHP 8.1)."
        } else {
            "The float is outside the int range; PHP 8.5 emits \"Warning: The float is not representable as an int\"."
        })
        .with_help("Convert it explicitly with `(int)`, or round it first with `round()`, `floor()` or `ceil()`."),
    );
}

/// Compose two array shapes under PHP's `+` operator.
fn compose_array_plus<A>(left: &TArray, right: &TArray, context: &Context<'_, '_, A>) -> Vec<TAtomic>
where
    A: Arena,
{
    if let Some(map) = TArray::join_key_templates(&[right, left], false, context.codebase) {
        return vec![TAtomic::Array(map)];
    }

    let (left, right) = (left.specialize(None, context.codebase), right.specialize(None, context.codebase));
    let (left, right) = (left.as_ref(), right.as_ref());

    match (left, right) {
        (TArray::Keyed(left_keyed), TArray::Keyed(right_keyed)) => {
            return vec![TAtomic::Array(TArray::Keyed(compose_keyed_plus(left_keyed, right_keyed, context.codebase)))];
        }
        (TArray::Keyed(left_keyed), TArray::List(right_list)) => {
            return vec![TAtomic::Array(TArray::Keyed(compose_keyed_plus(
                left_keyed,
                &list_as_keyed(right_list),
                context.codebase,
            )))];
        }
        (TArray::List(left_list), TArray::Keyed(right_keyed)) => {
            return vec![TAtomic::Array(TArray::Keyed(compose_keyed_plus(
                &list_as_keyed(left_list),
                right_keyed,
                context.codebase,
            )))];
        }
        (TArray::List(left_list), TArray::List(right_list))
            if left_list.element_type.is_never() && right_list.element_type.is_never() =>
        {
            let left_elements = left_list.known_elements.as_deref().cloned().unwrap_or_default();
            let mut elements = left_elements.clone();
            for (index, (right_optional, right_value)) in
                right_list.known_elements.iter().flat_map(|elements| elements.iter())
            {
                match left_elements.get(index) {
                    Some((false, _)) => {}
                    Some((true, left_value)) => {
                        elements.insert(
                            *index,
                            (
                                *right_optional,
                                combine_union_types(
                                    left_value,
                                    right_value,
                                    context.codebase,
                                    context.settings.combiner_options(),
                                ),
                            ),
                        );
                    }
                    None => {
                        elements.insert(*index, (*right_optional, right_value.clone()));
                    }
                }
            }

            let mut list = TList::new(Arc::new(get_never()));
            list.non_empty = elements.values().any(|(optional, _)| !optional);
            list.known_elements = (!elements.is_empty()).then(|| elements.into());

            return vec![TAtomic::Array(TArray::List(list))];
        }
        (TArray::List(_), TArray::List(_)) => {}
    }

    let mut combined = combiner::combine(
        vec![TAtomic::Array(left.clone()), TAtomic::Array(right.clone())],
        context.codebase,
        context.settings.combiner_options(),
    );

    let should_be_non_empty = left.is_non_empty() || right.is_non_empty();
    for atomic in &mut combined {
        if let TAtomic::Array(result_array) = atomic {
            match result_array {
                TArray::Keyed(keyed) => keyed.non_empty = should_be_non_empty,
                TArray::List(list) => list.non_empty = should_be_non_empty,
            }
        }
    }

    combined
}

fn list_as_keyed(list: &TList) -> TKeyedArray {
    TKeyedArray {
        known_items: list.known_elements.as_deref().map(|elements| {
            elements
                .iter()
                .map(|(index, (optional, value))| (ArrayKey::Integer(*index as i64), (*optional, value.clone())))
                .collect::<std::collections::BTreeMap<_, _>>()
                .into()
        }),
        parameters: (!list.element_type.is_never())
            .then(|| (Arc::new(get_non_negative_int()), Arc::clone(&list.element_type))),
        non_empty: list.non_empty,
        known_non_list: false,
    }
}

/// `+` composition for two keyed shapes.
pub(crate) fn compose_keyed_plus(left: &TKeyedArray, right: &TKeyedArray, codebase: &CodebaseMetadata) -> TKeyedArray {
    use std::collections::BTreeMap;

    let left_known = left.known_items.as_deref();
    let right_known = right.known_items.as_deref();

    let mut composed_known: BTreeMap<_, _> = BTreeMap::new();

    if let Some(left_known) = left_known {
        for (key, (left_optional, left_value)) in left_known {
            if !*left_optional {
                composed_known.insert(*key, (false, left_value.clone()));
                continue;
            }

            if let Some(right_known) = right_known
                && let Some((right_optional, right_value)) = right_known.get(key)
            {
                let merged_value = left_value.clone();
                let merged_value = mago_codex::ttype::combine_optional_union_types(
                    Some(&merged_value),
                    Some(right_value),
                    &CodebaseMetadata::default(),
                );
                let new_optional = *left_optional && *right_optional;
                composed_known.insert(*key, (new_optional, merged_value));
                continue;
            }

            if let Some((right_key_type, right_value_type)) = right.parameters.as_ref() {
                let key_could_match = key_could_be_in_param(key, right_key_type, codebase);
                if key_could_match {
                    let merged_value = mago_codex::ttype::combine_optional_union_types(
                        Some(left_value),
                        Some(right_value_type),
                        &CodebaseMetadata::default(),
                    );
                    composed_known.insert(*key, (true, merged_value));
                    continue;
                }
            }

            composed_known.insert(*key, (true, left_value.clone()));
        }
    }

    if let Some(right_known) = right_known {
        let left_has_catch_all_for_string_keys =
            left.parameters.as_ref().is_some_and(|(k, _)| matches!(k.types.first(), Some(t) if !t.is_never()));

        for (key, (right_optional, right_value)) in right_known {
            if composed_known.contains_key(key) {
                continue;
            }

            if left_has_catch_all_for_string_keys
                && let Some((left_key_type, left_value_type)) = left.parameters.as_ref()
                && key_could_be_in_param(key, left_key_type, codebase)
            {
                let merged_value = mago_codex::ttype::combine_optional_union_types(
                    Some(left_value_type),
                    Some(right_value),
                    &CodebaseMetadata::default(),
                );

                composed_known.insert(*key, (*right_optional, merged_value));
            } else {
                composed_known.insert(*key, (*right_optional, right_value.clone()));
            }
        }
    }

    let composed_parameters = match (left.parameters.as_ref(), right.parameters.as_ref()) {
        (Some((lk, lv)), Some((rk, rv))) => {
            let merged_k =
                mago_codex::ttype::combine_optional_union_types(Some(lk), Some(rk), &CodebaseMetadata::default());
            let merged_v =
                mago_codex::ttype::combine_optional_union_types(Some(lv), Some(rv), &CodebaseMetadata::default());
            Some((Arc::new(merged_k), Arc::new(merged_v)))
        }
        (Some(p), None) | (None, Some(p)) => Some(p.clone()),
        (None, None) => None,
    };

    let non_empty =
        left.is_non_empty() || right.is_non_empty() || composed_known.values().any(|(optional, _)| !*optional);

    TKeyedArray {
        known_items: Some(composed_known).filter(|m| !m.is_empty()).map(Into::into),
        parameters: composed_parameters,
        non_empty,
        known_non_list: left.known_non_list
            || (!left.non_empty
                && left.parameters.is_none()
                && left.known_items.as_deref().is_none_or(BTreeMap::is_empty)
                && right.known_non_list),
    }
}

fn key_could_be_in_param(key: &ArrayKey, param: &TUnion, codebase: &CodebaseMetadata) -> bool {
    matches!(key, ArrayKey::ClassLikeConstant { .. })
        || union_comparator::can_be_identical(codebase, &key.to_union(), param)
}

fn bool_as_int(atomic: &TAtomic) -> &TAtomic {
    match atomic {
        TAtomic::Scalar(TScalar::Bool(bool)) if bool.is_false() => ZERO_INT_ATOMIC,
        TAtomic::Scalar(TScalar::Bool(bool)) if bool.is_true() => ONE_INT_ATOMIC,
        TAtomic::Scalar(TScalar::Bool(_)) => INT_ATOMIC,
        atomic => atomic,
    }
}

fn is_exponent_or_shift(operator: &BinaryOperator<'_>) -> bool {
    matches!(operator, BinaryOperator::Exponentiation(_) | BinaryOperator::LeftShift(_) | BinaryOperator::RightShift(_))
}

/// Detect arithmetic operations that are statically guaranteed to throw at
/// runtime, where the failure does not surface as `Never` from
/// [`determine_numeric_result`].
fn definite_arithmetic_runtime_error(op: &BinaryOperator<'_>, right: &TAtomic) -> Option<String> {
    match op {
        BinaryOperator::Modulo(_) => {
            let zero = matches!(right.get_literal_int_value(), Some(0))
                || right.get_literal_float_value().is_some_and(|value| value.trunc() == 0.0);

            if zero { Some("Modulo by zero".to_string()) } else { None }
        }
        BinaryOperator::Division(_) => {
            let zero = matches!(right.get_literal_int_value(), Some(0)) || right.get_literal_float_value() == Some(0.0);

            if zero { Some("Division by zero".to_string()) } else { None }
        }
        BinaryOperator::LeftShift(_) | BinaryOperator::RightShift(_) => {
            let value = right
                .get_literal_int_value()
                .or_else(|| right.get_literal_float_value().map(|value| value.trunc() as i64))?;

            if value < 0 { Some(format!("Bit shift by a negative number (`{value}`)")) } else { None }
        }
        _ => None,
    }
}

fn small_range_quotients(left: TInteger, right: TInteger) -> Option<Vec<TAtomic>> {
    const MAXIMUM_PAIRS: i128 = 64;

    let (Some(left_minimum), Some(left_maximum)) = left.get_bounds() else {
        return None;
    };

    let (Some(right_minimum), Some(right_maximum)) = right.get_bounds() else {
        return None;
    };

    let (left_minimum, left_maximum) = (i128::from(left_minimum), i128::from(left_maximum));
    let (right_minimum, right_maximum) = (i128::from(right_minimum), i128::from(right_maximum));
    if (left_maximum - left_minimum + 1) * (right_maximum - right_minimum + 1) > MAXIMUM_PAIRS {
        return None;
    }

    let mut bounds: Option<(i64, i64)> = None;
    let mut has_float = false;
    for dividend in left_minimum..=left_maximum {
        for divisor in (right_minimum..=right_maximum).filter(|divisor| *divisor != 0) {
            match i64::try_from(dividend / divisor) {
                Ok(quotient) if dividend % divisor == 0 => {
                    bounds = Some(bounds.map_or((quotient, quotient), |(minimum, maximum)| {
                        (minimum.min(quotient), maximum.max(quotient))
                    }));
                }
                _ => has_float = true,
            }
        }
    }

    let mut quotients = Vec::with_capacity(2);
    if let Some((minimum, maximum)) = bounds {
        quotients.push(TAtomic::Scalar(TScalar::Integer(TInteger::from_bounds(Some(minimum), Some(maximum)))));
    }

    if has_float {
        quotients.push(TAtomic::Scalar(TScalar::finite_float()));
    }

    (!quotients.is_empty()).then_some(quotients)
}
