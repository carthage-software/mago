use mago_allocator::Arena;
use std::rc::Rc;

use mago_codex::ttype::TType;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::store_ints_as_floats;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::StaticPropertyAccess;
use mago_syntax::cst::Variable;
use mago_word::Word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::assignment::PropertyWriteKind;
use crate::expression::assignment::property_assignment::get_literal_names;
use crate::resolver::static_property::resolve_static_properties;
use crate::utils::expected_type::infer_written_property_type;
use crate::utils::get_type_diff;

pub(crate) fn analyze<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    property_access: &StaticPropertyAccess<'arena>,
    assigned_value_type: &TUnion,
    assigned_value: Option<&Expression<'arena>>,
    property_access_id: Option<Word>,
    write_kind: PropertyWriteKind,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let property_resolution = resolve_static_properties(
        context,
        block_context,
        artifacts,
        property_access.class,
        &property_access.property,
        true,
    )?;

    let mut resolved_property_type = None;
    let mut matched_all_properties = true;
    let mut widened_assigned_type: Option<TUnion> = None;
    let mut native_float_types = Vec::new();
    let in_place_union_type = (write_kind != PropertyWriteKind::Direct && property_resolution.properties.len() > 1)
        .then(|| {
            property_resolution.properties.iter().fold(None, |union: Option<TUnion>, property| {
                Some(add_optional_union_type(property.property_type.clone(), union.as_ref(), context.codebase))
            })
        })
        .flatten();
    let mut in_place_mismatch_reported = false;
    for resolved_property in property_resolution.properties {
        if let Some(native_type) = resolved_property.declaring_class_id.and_then(|class| {
            context
                .codebase
                .get_declaring_property(class.as_bytes(), resolved_property.property_name.as_bytes())
                .and_then(|property| property.type_declaration_metadata.as_ref())
        }) {
            native_float_types.push(&native_type.type_union);
        }

        if let Some(declaring_class_id) = resolved_property.declaring_class_id {
            artifacts.symbol_references.add_reference_for_property_write(
                &block_context.scope,
                declaring_class_id,
                resolved_property.property_name,
            );

            if assigned_value_type.by_reference() {
                artifacts.symbol_references.add_reference_for_property_read(
                    &block_context.scope,
                    declaring_class_id,
                    resolved_property.property_name,
                );
            }
        }

        let mut union_comparison_result = ComparisonResult::new();

        let expected_type = in_place_union_type.as_ref().unwrap_or(&resolved_property.property_type);
        let mut type_match_found = union_comparator::is_contained_by(
            context.codebase,
            assigned_value_type,
            expected_type,
            assigned_value_type.ignore_nullable_issues(),
            assigned_value_type.ignore_falsable_issues(),
            false,
            &mut union_comparison_result,
        );

        if !type_match_found
            && let Some(written_type) = assigned_value.and_then(|value| {
                infer_written_property_type(context, artifacts, value, write_kind, &resolved_property.property_type)
            })
        {
            type_match_found = true;
            union_comparison_result =
                ComparisonResult { replacement_union_type: Some(written_type), ..ComparisonResult::new() };
        }

        if !type_match_found && union_comparison_result.type_coerced.is_none() && !in_place_mismatch_reported {
            in_place_mismatch_reported = in_place_union_type.is_some();
            let declaring_class_display: String = match resolved_property.declaring_class_id {
                Some(w) => w.to_string(),
                None => "<object>".to_string(),
            };
            let mut issue = Issue::error("Invalid property assignment value").with_annotation(
                Annotation::primary(property_access.class.span()).with_message(format!(
                    "{}::{} with declared type {}, cannot be assigned type {}",
                    declaring_class_display,
                    resolved_property.property_name,
                    expected_type.get_id(),
                    assigned_value_type.get_id(),
                )),
            );

            if let Some(type_diff) = get_type_diff(context, expected_type, assigned_value_type) {
                issue = issue.with_note(type_diff);
            }

            context.collector.report_with_code(IssueCode::InvalidPropertyAssignmentValue, issue);
        }

        if union_comparison_result.type_coerced.is_some() {
            if union_comparison_result.type_coerced_from_nested_mixed.is_some() {
                context.collector.report_with_code(
                    IssueCode::MixedPropertyTypeCoercion,
                    Issue::error("Mixed property type coercion").with_annotation(
                        Annotation::primary(property_access.class.span()).with_message(format!(
                            "{} expects {}, parent type {} provided",
                            property_access_id.map_or_else(|| "This property".to_string(), |a| a.to_string()),
                            resolved_property.property_type.get_id(),
                            assigned_value_type.get_id(),
                        )),
                    ),
                );
            } else {
                context.collector.report_with_code(
                    IssueCode::PropertyTypeCoercion,
                    Issue::error("Property type coercion").with_annotation(
                        Annotation::primary(property_access.class.span()).with_message(format!(
                            "{} expects {}, parent type {} provided",
                            property_access_id.map_or_else(|| "This property".to_string(), |a| a.to_string()),
                            resolved_property.property_type.get_id(),
                            assigned_value_type.get_id(),
                        )),
                    ),
                );
            }
        }

        if type_match_found && let Some(replacement) = union_comparison_result.replacement_union_type {
            widened_assigned_type = Some(match widened_assigned_type {
                Some(existing) => add_union_type(existing, &replacement, context.codebase, CombinerOptions::default()),
                None => replacement,
            });
        }

        if let Some(var_id) = property_access_id {
            block_context.locals.insert(var_id, Rc::new(assigned_value_type.clone()));
        }

        resolved_property_type = Some(add_optional_union_type(
            resolved_property.property_type,
            resolved_property_type.as_ref(),
            context.codebase,
        ));

        matched_all_properties &= type_match_found;
    }

    let mut resulting_type = if matched_all_properties && context.settings.memoize_properties {
        let stored_type = widened_assigned_type.unwrap_or_else(|| assigned_value_type.clone());

        Some(match native_float_types.as_slice() {
            [native_type] => store_ints_as_floats(native_type, stored_type),
            _ => stored_type,
        })
    } else {
        resolved_property_type
    };

    if property_resolution.has_ambiguous_path
        || property_resolution.encountered_mixed
        || property_resolution.has_possibly_defined_property
    {
        resulting_type = Some(add_optional_union_type(get_mixed(), resulting_type.as_ref(), context.codebase));
    }

    if property_resolution.has_error_path
        || property_resolution.has_invalid_path
        || property_resolution.encountered_null
    {
        resulting_type = Some(add_optional_union_type(get_never(), resulting_type.as_ref(), context.codebase));
    }

    let resulting_type = Rc::new(resulting_type.unwrap_or_else(get_never));

    let written_members = match (property_access_id, &property_access.property) {
        (Some(id), _) => Some(
            memchr::memmem::find(id.as_bytes(), b"::$")
                .map(|start| word(&id.as_bytes()[start + 3..]))
                .into_iter()
                .collect(),
        ),
        (None, Variable::Direct(_)) => Some(Vec::new()),
        (None, Variable::Indirect(name)) => get_literal_names(artifacts.get_expression_type(name.expression)),
        (None, Variable::Nested(name)) => get_literal_names(artifacts.get_expression_type(name.variable)),
    };

    block_context.forget_locals(|id, _| {
        Some(id) != property_access_id
            && memchr::memmem::find_iter(id.as_bytes(), b"::$").any(|start| {
                let member = &id.as_bytes()[start + 3..];
                written_members.as_ref().is_none_or(|names| {
                    names.iter().any(|name| {
                        member
                            .strip_prefix(name.as_bytes())
                            .is_some_and(|rest| rest.first().is_none_or(|next| matches!(next, b'-' | b'[' | b']')))
                    })
                })
            })
    });

    if context.settings.memoize_properties
        && let Some(property_access_id) = property_access_id
    {
        block_context.locals.insert(property_access_id, Rc::clone(&resulting_type));
    }

    artifacts.set_rc_expression_type(property_access, resulting_type);

    Ok(())
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = write_public_static_property,
        code = indoc! {r#"
            <?php
            class MyClass { public static string $prop = ""; }

            /** @param string $_s */
            function i_take_string(string $_s): void {}

            MyClass::$prop = "new value";
            i_take_string(MyClass::$prop);
        "#},
    }

    test_analysis! {
        name = write_protected_static_property_from_child,
        code = indoc! {"
            <?php
            class ParentClass { protected static int $prop = 1; }
            class ChildClass extends ParentClass {
                public static function setProp(int $val): void {
                    self::$prop = $val;
                    parent::$prop = $val + 1;
                }
            }
        "},
    }

    test_analysis! {
        name = write_private_static_property_from_same_class,
        code = indoc! {"
            <?php
            class PrivateWriteTest {
                private static int $value = 0;
                public static function setValue(int $new): void {
                    self::$value = $new;
                }
            }
        "},
        issues = [
            IssueCode::WriteOnlyProperty,
        ]
    }

    test_analysis! {
        name = write_wrong_type_to_typed_static_property,
        code = indoc! {r#"
            <?php
            class MyClass { public static string $prop = ""; }
            MyClass::$prop = 123;
        "#},
        issues = [
            IssueCode::InvalidPropertyAssignmentValue,
        ]
    }

    test_analysis! {
        name = write_to_undefined_static_property,
        code = indoc! {"
            <?php
            class MyClass {}
            MyClass::$undefined = 'new';
        "},
        issues = [
            IssueCode::NonExistentProperty,
        ]
    }

    test_analysis! {
        name = write_private_static_property_from_outside,
        code = indoc! {"
            <?php
            class PrivateWrite { private static int $value = 0; }
            PrivateWrite::$value = 1;
        "},
        issues = [
            IssueCode::UnusedProperty,
            IssueCode::InvalidPropertyRead,
        ]
    }

    test_analysis! {
        name = write_protected_static_property_from_outside,
        code = indoc! {"
            <?php
            class MyClass { protected static int $prop = 1; }
            MyClass::$prop = 500;
        "},
        issues = [
            IssueCode::InvalidPropertyRead,
        ]
    }

    test_analysis! {
        name = assigning_static_property_with_union_type,
        code = indoc! {r#"
            <?php

            class A {
                public static null|int $x = 1;
                public static null|bool $y = true;
            }

            class B {
                public static null|float $x = 2.5;
                public static null|string $y = "hello";
            }

            /** @param 'x'|'y' $prop */
            function delta(A|B $obj, string $prop): void {
                $obj::${$prop} = null;
                $obj::$$prop = null;
            }
        "#},
    }
}
