use mago_allocator::Arena;
use std::rc::Rc;

use mago_word::Word;
use mago_word::concat_word;
use mago_word::i64_word;
use mago_word::word;

use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringCasing;
use mago_codex::ttype::atomic::scalar::string::TStringLiteral;
use mago_codex::ttype::get_mixed_maybe_from_loop;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_string;
use mago_codex::ttype::get_string_with_props;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Expression;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::access::property_access::is_isset_from_loop_mixed;
use crate::expression::binary::is_read_after;
use crate::utils::php_emulation::str_is_numeric_bytes as str_is_numeric;

/// Iteratively collects all operands in a string concatenation chain.
///
/// For `"a" . "b" . "c"`, this returns `["a", "b", "c"]` instead of recursing through the nested binary nodes.
/// This avoids stack overflow on deeply nested concatenations.
fn collect_concat_operands<'ast, 'arena>(binary: &'ast Binary<'arena>) -> Vec<&'ast Expression<'arena>> {
    let mut operands = Vec::new();
    let mut stack: Vec<&Expression<'arena>> = vec![&binary.rhs, &binary.lhs];

    while let Some(expr) = stack.pop() {
        if let Expression::Binary(inner_binary) = expr
            && matches!(&inner_binary.operator, BinaryOperator::StringConcat(_))
        {
            stack.push(inner_binary.rhs);
            stack.push(inner_binary.lhs);
            continue;
        }

        operands.push(expr);
    }

    operands
}

/// Analyzes a string concatenation operation using an iterative approach to avoid stack overflow.
///
/// Instead of recursively calling analyze on each operand (which would recurse back into this
/// function for nested concatenations), we:
/// 1. Flatten the concatenation chain into a list of leaf operands
/// 2. Analyze each leaf operand (non-concat expressions don't cause deep recursion)
/// 3. Validate and compute the result type by folding left-to-right
#[inline(never)]
pub fn analyze_string_concat_operation<'ctx, 'arena, A>(
    binary: &Binary<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let operands = collect_concat_operands(binary);

    let (target, sources) = operands.split_at(usize::from(block_context.flags.take_reads_left_operand_last()));
    let ordered = match sources {
        [first, second, ..] if is_read_after(first, second) => {
            second.analyze(context, block_context, artifacts)?;
            first.analyze(context, block_context, artifacts)?;
            2
        }
        _ => 0,
    };

    for operand in sources.iter().skip(ordered).chain(target) {
        operand.analyze(context, block_context, artifacts)?;
    }

    if operands.iter().any(|operand| artifacts.get_expression_type(operand).is_some_and(TUnion::is_never)) {
        artifacts.set_expression_type(binary, get_never());

        return Ok(());
    }

    if operands.iter().any(|operand| is_isset_from_loop_mixed(artifacts.get_expression_type(operand))) {
        artifacts.set_expression_type(binary, get_mixed_maybe_from_loop(true));

        return Ok(());
    }

    let len = operands.len();
    for (i, operand) in operands.iter().enumerate() {
        let side = if i == 0 {
            "left"
        } else if i == len - 1 {
            "right"
        } else {
            "middle"
        };

        analyze_string_concat_operand(context, artifacts, operand, side);
    }

    let result_type = fold_concat_operands(&operands, artifacts, context.settings.string_combination_threshold);
    artifacts.set_rc_expression_type(binary, Rc::new(result_type));

    Ok(())
}

#[inline]
fn analyze_string_concat_operand<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    artifacts: &AnalysisArtifacts,
    operand: &Expression<'arena>,
    side: &'static str,
) where
    A: Arena,
{
    let Some(operand_type) = artifacts.get_expression_type(operand) else {
        return;
    };

    if operand_type.is_null() {
        context.collector.report_with_code(
            IssueCode::NullOperand,
            Issue::error(format!(
                "Implicit conversion of `null` to empty string for {side} operand in string concatenation."
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("Operand is `null` here"))
            .with_note("Using `null` in string concatenation results in an empty string `''`.")
            .with_help(
                "Explicitly cast to string `(string) $var` or handle the `null` case if concatenation is not intended.",
            ),
        );

        return;
    }

    if operand_type.is_false() {
        context.collector.report_with_code(
            IssueCode::FalseOperand,
            Issue::error(format!(
                "Implicit conversion of `false` to empty string for {side} operand in string concatenation."
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("Operand is `false` here"))
            .with_note("Using `false` in string concatenation results in an empty string `''`.")
            .with_help("Explicitly cast to string `(string) $var` or handle the `false` case if concatenation is not intended."),
        );

        return;
    }

    if operand_type.is_nullable() && !operand_type.ignore_nullable_issues() {
        context.collector.report_with_code(
            IssueCode::PossiblyNullOperand,
            Issue::warning(format!(
                "Possibly null {} operand used in string concatenation (type `{}`).",
                side,
                operand_type.get_id()
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("This might be `null`"))
            .with_note("If this operand is `null` at runtime, it will be implicitly converted to an empty string `''`.")
            .with_help("Ensure the operand is non-null before concatenation using checks or assertions, or explicitly cast to string."),
        );
    }

    if operand_type.is_falsable() && !operand_type.ignore_falsable_issues() {
        context.collector.report_with_code(
            IssueCode::PossiblyFalseOperand,
            Issue::warning(format!(
                "Possibly false {} operand used in string concatenation (type `{}`).",
                side,
                operand_type.get_id()
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("This might be `false`"))
            .with_note(
                "If this operand is `false` at runtime, it will be implicitly converted to an empty string `''`.",
            )
            .with_help("Ensure the operand is non-falsy before concatenation, or explicitly cast to string."),
        );
    }

    let has_array = operand_type.types.iter().any(|t| matches!(t, TAtomic::Array(_)));
    let has_non_array = operand_type.types.iter().any(|t| !matches!(t, TAtomic::Array(_)));
    let is_mixed_union = has_array && has_non_array;

    let mut overall_type_match = true;
    let mut has_at_least_one_valid_operand_type = false;
    let mut reported_invalid_issue = false;
    let mut pending_invalid: Option<Issue> = None;

    for operand_atomic_type in operand_type.types.as_ref() {
        if operand_atomic_type.is_any_string()
            || operand_atomic_type.is_int()
            || operand_atomic_type.is_float()
            || operand_atomic_type.is_array_key()
            || operand_atomic_type.is_null()
            || operand_atomic_type.is_numeric()
            || operand_atomic_type.is_false()
        {
            has_at_least_one_valid_operand_type = true;
            continue;
        }

        let mut current_atomic_is_valid = false;

        match operand_atomic_type {
            TAtomic::GenericParameter(parameter) => {
                let is_stringable_object = |atom: &TAtomic| matches!(atom, TAtomic::Object(object) if object.get_name().is_some_and(|name| context.codebase.method_exists(name.as_bytes(), b"__toString")));
                let constraint = parameter.constraint.as_ref();
                let stringable_through_intersection =
                    parameter.intersection_types.as_ref().is_some_and(|types| types.iter().any(is_stringable_object));
                let constraint_is_concatenable = stringable_through_intersection
                    || !constraint.types.is_empty()
                        && constraint.types.iter().all(|atom| match atom {
                            TAtomic::Scalar(scalar) => {
                                scalar.is_any_string()
                                    || scalar.is_int()
                                    || scalar.is_float()
                                    || scalar.is_array_key()
                                    || scalar.is_numeric()
                            }
                            _ => is_stringable_object(atom),
                        });

                if constraint_is_concatenable {
                    current_atomic_is_valid = true;

                    if stringable_through_intersection || constraint.types.iter().any(is_stringable_object) {
                        context.collector.report_with_code(
                            IssueCode::ImplicitToStringCast,
                            Issue::warning(format!(
                                "Implicit conversion to `string` for {side} operand via `{}::__toString()`.",
                                parameter.parameter_name
                            ))
                            .with_annotation(Annotation::primary(operand.span()).with_message(format!(
                                "Template `{}` implicitly converted using `__toString()`",
                                parameter.parameter_name
                            )))
                            .with_help("Cast the value explicitly with `(string)` to make the conversion visible."),
                        );
                    }
                } else if parameter.constraint.is_mixed() {
                    if !reported_invalid_issue {
                        context.collector.report_with_code(
                            IssueCode::MixedOperand,
                            Issue::error(format!(
                                "Invalid {} operand: template parameter `{}` is unconstrained (effectively `mixed`) and cannot be reliably used in string concatenation.",
                                side,
                                parameter.parameter_name,
                            ))
                            .with_annotation(Annotation::primary(operand.span()).with_message("Template type is unconstrained"))
                            .with_note("An unconstrained template parameter could be substituted with any type, including arrays or objects without `__toString`.")
                            .with_help(format!("Constrain the template parameter, e.g. `@template {} of string` or `@template {} of string|int`, or cast the value explicitly.", parameter.parameter_name, parameter.parameter_name)),
                        );

                        reported_invalid_issue = true;
                    }

                    overall_type_match = false;
                } else {
                    if pending_invalid.is_none() {
                        pending_invalid = Some(Issue::error(format!(
                                "Invalid {} operand: template parameter `{}` constraint `{}` is not compatible with string concatenation.",
                                side,
                                parameter.parameter_name,
                                parameter.constraint.get_id()
                            ))
                            .with_annotation(Annotation::primary(operand.span()).with_message("Template type not guaranteed to be string/numeric"))
                            .with_help("Ensure the template parameter constraint allows string conversion or cast the value explicitly."));
                    }

                    overall_type_match = false;
                }
            }
            TAtomic::Object(object) => {
                let stringable_part =
                    operand_atomic_type.get_intersection_types().into_iter().flatten().find_map(|part| {
                        match part {
                            TAtomic::Object(object) => object.get_name(),
                            _ => None,
                        }
                        .filter(|name| context.codebase.method_exists(name.as_bytes(), b"__toString"))
                    });
                let Some(class_like_name) = stringable_part.or(object.get_name()) else {
                    if pending_invalid.is_none() {
                        pending_invalid = Some(
                            Issue::error(format!(
                                "Invalid {side} operand: cannot determine if generic `object` is stringable."
                            ))
                            .with_annotation(
                                Annotation::primary(operand.span())
                                    .with_message("Cannot verify `__toString` for generic `object`"),
                            )
                            .with_note("Only objects with a `__toString` method can be used in string concatenation.")
                            .with_help("Use a more specific object type or ensure the object implements `Stringable`."),
                        );
                    }

                    overall_type_match = false;
                    continue;
                };

                if context.codebase.method_exists(class_like_name.as_bytes(), b"__toString") {
                    current_atomic_is_valid = true;

                    context.collector.report_with_code(
                        IssueCode::ImplicitToStringCast,
                        Issue::warning(format!(
                            "Implicit conversion to `string` for {side} operand via `{class_like_name}::__toString()`."
                        ))
                        .with_annotation(Annotation::primary(operand.span())
                            .with_message(format!("Object implicitly converted using `{class_like_name}::__toString()`"))
                        )
                        .with_note("Objects implementing `__toString` are automatically converted when used in string context.")
                        .with_help("For clarity, consider explicit casting `(string) $object` or calling the `__toString` method directly."),
                    );
                } else {
                    if pending_invalid.is_none() {
                        pending_invalid = Some(Issue::error(format!(
                                "Invalid {} operand: object of type `{}` cannot be converted to `string`.",
                                side,
                                operand_atomic_type.get_id()
                            ))
                            .with_annotation(Annotation::primary(operand.span())
                                .with_message(format!("Type `{}` does not have a `__toString` method", operand_atomic_type.get_id()))
                            )
                            .with_note("Only objects implementing the `Stringable` interface (or having a `__toString` method) can be used in string concatenation.")
                            .with_help("Implement `__toString` on the class or avoid using this object in string context."));
                    }

                    overall_type_match = false;
                }
            }
            TAtomic::Array(_) => {
                if !reported_invalid_issue {
                    if is_mixed_union {
                        context.collector.report_with_code(
                            IssueCode::ArrayToStringConversion,
                            Issue::warning(format!(
                                "Potential array in {side} operand of string concatenation."
                            ))
                            .with_annotation(
                                Annotation::primary(operand.span())
                                    .with_message("This expression may be an array."),
                            )
                            .with_note(
                                "Using an array in string concatenation produces the literal 'Array' and triggers a PHP warning.",
                            )
                            .with_help(
                                "Add a type check (e.g., `is_string()`) before concatenation to ensure the value is not an array.",
                            ),
                        );
                    } else {
                        context.collector.report_with_code(
                            IssueCode::ArrayToStringConversion,
                            Issue::error(format!(
                                "Invalid {side} operand: cannot use type `array` in string concatenation."
                            ))
                            .with_annotation(
                                Annotation::primary(operand.span())
                                    .with_message("Cannot concatenate with an `array`"),
                            )
                            .with_note(
                                "PHP raises an `E_WARNING` or `E_NOTICE` and uses the literal string 'Array' when an array is used in string context.",
                            )
                            .with_help(
                                "Do not use arrays directly in string concatenation. Use `implode()`, `json_encode()`, or loop to format its contents.",
                            ),
                        );
                    }

                    reported_invalid_issue = true;
                }

                overall_type_match = false;
            }
            TAtomic::Resource(_) => {
                context.collector.report_with_code(
                    IssueCode::ImplicitResourceToStringCast,
                    Issue::warning(format!(
                        "Implicit conversion of `resource` to string for {side} operand."
                    ))
                    .with_annotation(Annotation::primary(operand.span()).with_message("Resource implicitly converted to string"))
                    .with_note("PHP converts resources to the string format 'Resource id #[id]' when used in string context.")
                    .with_help("Avoid relying on implicit resource-to-string conversion; extract necessary information from the resource first if possible."),
                );

                current_atomic_is_valid = true;
            }
            TAtomic::Mixed(_) => {
                if !reported_invalid_issue
                    && !context.collector.report_ignored(IssueCode::MixedOperand.as_str(), operand.span())
                {
                    context.collector.report_with_code(
                        IssueCode::MixedOperand,
                        Issue::error(format!(
                            "Invalid {} operand: type `{}` cannot be reliably used in string concatenation.",
                            side,
                            operand_atomic_type.get_id()
                        ))
                        .with_annotation(Annotation::primary(operand.span()).with_message("Operand has `mixed` type"))
                        .with_note("Using `mixed` in string concatenation is unsafe as the actual runtime type and its string representation are unknown.")
                        .with_help("Ensure the operand has a known type (`string`, `int`, `null`, `false`, or stringable object) using type hints, assertions, or checks."),
                    );
                }

                reported_invalid_issue = true;

                overall_type_match = false;
            }
            _ => {
                if pending_invalid.is_none() {
                    pending_invalid = Some(Issue::error(format!(
                            "Invalid type `{}` for {} operand in string concatenation.",
                             operand_atomic_type.get_id(),
                             side
                        ))
                        .with_annotation(Annotation::primary(operand.span()).with_message("Invalid type for concatenation"))
                        .with_help("Ensure the operand is a string, number, null, false, resource, or an object with `__toString`."));
                }

                overall_type_match = false;
            }
        }

        has_at_least_one_valid_operand_type = has_at_least_one_valid_operand_type || current_atomic_is_valid;
    }

    let has_pending_invalid = pending_invalid.is_some();
    if let Some(issue) = pending_invalid
        && !has_at_least_one_valid_operand_type
    {
        context.collector.report_with_code(IssueCode::InvalidOperand, issue);
    } else if !overall_type_match && !has_at_least_one_valid_operand_type && !reported_invalid_issue {
        context.collector.report_with_code(
            IssueCode::InvalidOperand,
            Issue::error(format!(
                "Invalid type `{}` for {} operand in string concatenation.",
                operand_type.get_id(), side
            ))
            .with_annotation(Annotation::primary(operand.span()).with_message("Invalid type for concatenation"))
            .with_note("Operands in string concatenation must be strings, numbers, null, false, resources, or objects implementing `__toString`.")
            .with_help("Ensure the operand has a compatible type or cast it explicitly to `string`."),
        );
    } else if !overall_type_match
        && has_at_least_one_valid_operand_type
        && (!reported_invalid_issue || has_pending_invalid)
    {
        context.collector.report_with_code(
            IssueCode::PossiblyInvalidOperand,
            Issue::warning(format!(
                "Possibly invalid type `{}` for {} operand in string concatenation.",
                operand_type.get_id(),
                side
            ))
            .with_annotation(
                Annotation::primary(operand.span()).with_message("Operand type might be invalid for concatenation"),
            )
            .with_note("Some possible types for this operand are not compatible with string concatenation.")
            .with_help(
                "Ensure the operand always has a compatible type using checks or assertions before concatenation.",
            ),
        );
    }
}

/// Folds multiple operands into a single result type by concatenating left-to-right.
///
/// This is used by the iterative concat analysis to compute the final type from
/// a flattened list of operands.
fn fold_concat_operands(operands: &[&Expression<'_>], artifacts: &AnalysisArtifacts, threshold: u16) -> TUnion {
    if operands.is_empty() {
        return get_string();
    }

    // Get strings for the first operand
    let first_type = artifacts.get_expression_type(operands[0]);
    let mut current_strings = match first_type {
        Some(t) => get_operand_strings(t),
        None => vec![TString::general()],
    };
    let has_text = |strings: &[TString]| {
        strings.iter().all(|string| string.get_known_literal_value().is_some_and(has_non_decimal_text))
    };
    let mut is_non_decimal = has_text(&current_strings);

    // Fold each subsequent operand
    for operand in &operands[1..] {
        let operand_type = artifacts.get_expression_type(*operand);
        let operand_strings = match operand_type {
            Some(t) => get_operand_strings(t),
            None => vec![TString::general()],
        };

        is_non_decimal |= has_text(&operand_strings);
        current_strings = concat_string_lists(current_strings, &operand_strings, threshold);
    }

    if current_strings.is_empty() {
        return get_string();
    }

    let mut result = if current_strings.iter().all(|s| !s.is_literal_origin()) {
        let is_non_empty = current_strings.iter().all(|s| s.is_non_empty);
        let is_truthy = current_strings.iter().all(|s| s.is_truthy);
        let casing = if current_strings.iter().all(|s| s.is_lowercase()) {
            TStringCasing::Lowercase
        } else if current_strings.iter().all(|s| s.is_uppercase()) {
            TStringCasing::Uppercase
        } else {
            TStringCasing::Unspecified
        };

        // Only a string concatenated with `''` keeps its numeric flag; joining two drops it.
        let is_numeric = current_strings.iter().all(|s| s.is_numeric);

        // lose the callable flag on concat.
        if current_strings.iter().all(|s| s.get_decimal_int() == Some(true)) {
            TUnion::from_atomic(TAtomic::Scalar(TScalar::String(
                TString::general_with_props(is_numeric, is_truthy, is_non_empty, false, casing).with_decimal_int(true),
            )))
        } else {
            get_string_with_props(is_numeric, is_truthy, is_non_empty, false, casing)
        }
    } else {
        TUnion::new(current_strings.into_iter().map(|string| TAtomic::Scalar(TScalar::String(string))).collect())
    };

    if is_non_decimal {
        mark_non_decimal(&mut result);
    }

    result
}

pub(crate) fn has_non_decimal_text(text: &[u8]) -> bool {
    text.iter().any(|byte| !byte.is_ascii_digit() && *byte != b'-')
}

pub(crate) fn mark_non_decimal(union: &mut TUnion) {
    for atomic in union.types.to_mut() {
        if let TAtomic::Scalar(TScalar::String(string)) = atomic
            && string.get_known_literal_value().is_none()
        {
            string.is_decimal_int = Some(false);
        }
    }
}

fn stays_numeric(left: &TString, right: &TString) -> bool {
    left.get_decimal_int() == Some(true)
        && right.get_known_literal_value().is_some_and(|text| str_is_numeric(&[b"1", text].concat()))
}

/// Concatenates two lists of string types, producing all possible combinations.
fn concat_string_lists(left_strings: Vec<TString>, right_strings: &[TString], threshold: u16) -> Vec<TString> {
    let is_empty_literal = |string: &TString| string.get_known_literal_value() == Some(b"");
    if right_strings.iter().all(is_empty_literal) {
        return left_strings;
    }

    if left_strings.iter().all(is_empty_literal) {
        return right_strings.to_vec();
    }

    let has_literals =
        left_strings.iter().any(|s| s.literal.is_some()) || right_strings.iter().any(|s| s.literal.is_some());

    if !has_literals || left_strings.len().saturating_mul(right_strings.len()) > threshold as usize {
        let left_is_non_empty = left_strings.iter().all(|s| s.is_non_empty);
        let right_is_non_empty = right_strings.iter().all(|s| s.is_non_empty);
        let is_non_empty = left_is_non_empty || right_is_non_empty;
        let is_truthy = (left_is_non_empty && right_is_non_empty)
            || left_strings.iter().all(|s| s.is_truthy)
            || right_strings.iter().all(|s| s.is_truthy);
        let casing = if left_strings.iter().all(|s| s.is_lowercase()) && right_strings.iter().all(|s| s.is_lowercase())
        {
            TStringCasing::Lowercase
        } else if left_strings.iter().all(|s| s.is_uppercase()) && right_strings.iter().all(|s| s.is_uppercase()) {
            TStringCasing::Uppercase
        } else {
            TStringCasing::Unspecified
        };

        let mut string = TString::general_with_props(false, is_truthy, is_non_empty, false, casing);
        // Too many to list, but still made only of literals.
        if left_strings.iter().chain(right_strings).all(|string| string.literal.is_some()) {
            string.literal = Some(TStringLiteral::Unspecified);
        }

        return vec![string];
    }

    let mut result_strings = Vec::new();
    for left_string in left_strings {
        for right_string in right_strings {
            let mut resulting_string = TString::general();
            resulting_string.is_numeric = stays_numeric(&left_string, right_string);
            resulting_string.is_non_empty = left_string.is_non_empty || right_string.is_non_empty;
            resulting_string.is_truthy = left_string.is_truthy
                || right_string.is_truthy
                || (left_string.is_non_empty && right_string.is_non_empty);
            resulting_string.casing = if left_string.is_lowercase() && right_string.is_lowercase() {
                TStringCasing::Lowercase
            } else if left_string.is_uppercase() && right_string.is_uppercase() {
                TStringCasing::Uppercase
            } else {
                TStringCasing::Unspecified
            };
            resulting_string.literal = match (&left_string.literal, &right_string.literal) {
                (Some(TStringLiteral::Value(left_literal)), Some(TStringLiteral::Value(right_literal))) => {
                    result_strings.push(TString::known_literal(concat_word!(left_literal, right_literal)));

                    continue;
                }
                (Some(_), Some(_)) => Some(TStringLiteral::Unspecified),
                _ => None,
            };

            result_strings.push(resulting_string);
        }
    }

    result_strings
}

/// The text PHP gives a float converted to a string (`precision` = 14): `100`, `0.3`, `1.0E+15`, `-INF`, `NAN`.
pub(crate) fn php_float_string(value: f64) -> Word {
    if value.is_nan() {
        return word("NAN");
    }

    if value.is_infinite() {
        return word(if value > 0.0 { "INF" } else { "-INF" });
    }

    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value == 0.0 {
        return word(if sign.is_empty() { "0" } else { "-0" });
    }

    let scientific = format!("{:.13e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits = mantissa.replace('.', "");
    let digits = digits.trim_end_matches('0');
    let point = exponent + 1;

    let text = if !(-3..=14).contains(&point) {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };

        format!("{sign}{first}.{rest}E{exponent_sign}{}", exponent.unsigned_abs())
    } else if point <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
    } else if digits.len() <= point as usize {
        format!("{sign}{digits}{}", "0".repeat(point as usize - digits.len()))
    } else {
        let (whole, fraction) = digits.split_at(point as usize);

        format!("{sign}{whole}.{fraction}")
    };

    word(&text)
}

#[inline]
pub(crate) fn get_operand_strings(operand_type: &TUnion) -> Vec<TString> {
    let mut operand_strings = vec![];

    for operand_atomic_type in operand_type.types.as_ref() {
        match operand_atomic_type {
            TAtomic::Array(_) => {
                operand_strings.push(TString::known_literal(word("Array")));

                continue;
            }
            TAtomic::Never | TAtomic::Null | TAtomic::Void => {
                operand_strings.push(TString::known_literal(word("")));

                continue;
            }
            TAtomic::Resource(_) => {
                operand_strings.push(TString::general_with_props(false, true, true, false, TStringCasing::Unspecified));

                continue;
            }
            _ => {}
        }

        let TAtomic::Scalar(operand_scalar) = operand_atomic_type else {
            operand_strings.push(TString::general_with_props(false, false, false, false, TStringCasing::Unspecified));

            continue;
        };

        match operand_scalar {
            TScalar::Bool(boolean) => {
                if boolean.is_true() {
                    operand_strings.push(TString::known_literal(word("1")));
                } else if boolean.is_false() {
                    operand_strings.push(TString::known_literal(word("")));
                } else {
                    operand_strings.push(TString::known_literal(word("1")));
                    operand_strings.push(TString::known_literal(word("")));
                }
            }
            TScalar::Integer(tint) => {
                if let Some(v) = tint.get_literal_value() {
                    operand_strings.push(TString::known_literal(i64_word(v)));
                } else if let (Some(from), Some(to)) = tint.get_bounds()
                    && to.checked_sub(from).is_some_and(|span| (0..10).contains(&span))
                {
                    operand_strings.extend((from..=to).map(|v| TString::known_literal(i64_word(v))));
                } else {
                    operand_strings.push(
                        TString::general_with_props(
                            true,
                            tint.is_positive() || tint.is_negative(),
                            true,
                            false,
                            TStringCasing::Lowercase,
                        )
                        .with_decimal_int(true),
                    );
                }
            }
            TScalar::Float(tfloat) => {
                if let Some(v) = tfloat.get_literal_value() {
                    if v == 0.0 {
                        operand_strings.push(TString::known_literal(word("-0")));
                        operand_strings.push(TString::known_literal(word("0")));
                    } else {
                        operand_strings.push(TString::known_literal(php_float_string(v)));
                    }
                } else {
                    // A finite float prints as a number, like `1.5`, `-0` or `1.0E+25`.
                    operand_strings.push(TString::general_with_props(
                        tfloat.is_finite(),
                        false,
                        true,
                        false,
                        TStringCasing::Unspecified,
                    ));
                }
            }
            TScalar::String(operand_string) => {
                operand_strings.push(*operand_string);
            }
            TScalar::ClassLikeString(tclass_like_string) => {
                if let Some(id) = tclass_like_string.literal_value() {
                    operand_strings.push(TString::known_literal(id));
                } else {
                    operand_strings.push(TString::general_with_props(
                        false,
                        true,
                        true,
                        false,
                        TStringCasing::Unspecified,
                    ));
                }
            }
            _ => {
                operand_strings.push(TString::general());
            }
        }
    }

    operand_strings
}
