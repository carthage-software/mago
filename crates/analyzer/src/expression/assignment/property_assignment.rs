use mago_allocator::Arena;
use std::rc::Rc;

use mago_codex::ttype::TType;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::intersect_union_types;
use mago_codex::ttype::store_ints_as_floats;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Literal;
use mago_syntax::cst::LiteralString;
use mago_syntax::cst::PropertyAccess;
use mago_syntax::cst::Variable;
use mago_word::Word;
use mago_word::WordSet;
use mago_word::concat_word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::assignment::PropertyWriteKind;
use crate::resolver::property::resolve_instance_properties;
use crate::utils::expected_type::infer_written_property_type;
use crate::utils::expression::get_block_expression_id;
use crate::utils::expression::get_property_access_expression_id;
use crate::utils::get_type_diff;

#[inline]
pub fn analyze<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    property_access: &PropertyAccess<'arena>,
    assigned_value_type: &TUnion,
    assigned_value: Option<&Expression<'arena>>,
    write_kind: PropertyWriteKind,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let assigned_value_span = assigned_value.map(HasSpan::span);
    let property_access_id = get_property_access_expression_id(
        property_access.object,
        &property_access.property,
        false,
        block_context.scope.get_class_like_name(),
        context.resolved_names,
        Some(context.codebase),
    );

    let known_property = property_access_id.is_some_and(|id| block_context.locals.contains_key(&id));
    let was_inside_assignment = block_context.flags.inside_assignment();
    block_context.flags.set_inside_assignment(true);
    let resolution_result = resolve_instance_properties(
        context,
        block_context,
        artifacts,
        property_access.object,
        &property_access.property,
        property_access.arrow.span(),
        false, // `null_safe`
        true,  // `for_assignment`
        known_property,
    )?;
    block_context.flags.set_inside_assignment(was_inside_assignment);

    if assigned_value_type.by_reference() {
        for resolved_property in &resolution_result.properties {
            if let Some(declaring_class_id) = resolved_property.declaring_class_id {
                artifacts.symbol_references.add_reference_for_property_read(
                    &block_context.scope,
                    declaring_class_id,
                    resolved_property.property_name,
                );
            }
        }
    }

    let receiver_takes_any_property = artifacts.get_expression_type(property_access.object).is_some_and(|object_type| {
        object_type.types.iter().all(|atomic| {
            matches!(atomic, TAtomic::Object(TObject::Named(named)) if named.name.as_bytes().eq_ignore_ascii_case(b"stdClass"))
        })
    });

    let mut resolved_property_type = None;
    let mut readable_type: Option<TUnion> = None;
    let mut has_read_clamp = false;
    let mut has_hooks = false;
    let mut matched_all_properties = true;
    let mut widened_assigned_type: Option<TUnion> = None;
    let mut native_float_types = Vec::new();
    let in_place_union_type =
        (matches!(write_kind, PropertyWriteKind::Mutation | PropertyWriteKind::ArrayAccessMutation)
            && resolution_result.properties.len() > 1)
            .then(|| {
                resolution_result.properties.iter().fold(None, |union: Option<TUnion>, property| {
                    Some(add_optional_union_type(property.property_type.clone(), union.as_ref(), context.codebase))
                })
            })
            .flatten();
    let mut in_place_mismatch_reported = false;
    for resolved_property in resolution_result.properties {
        has_read_clamp |= resolved_property.read_type.is_some();
        if let Some(native_type) = resolved_property.declaring_class_id.and_then(|class| {
            context
                .codebase
                .get_declaring_property(class.as_bytes(), resolved_property.property_name.as_bytes())
                .and_then(|property| property.type_declaration_metadata.as_ref())
        }) {
            native_float_types.push(native_type.type_union.clone());
        }

        // A virtual property, or a hooked one whose hooks an implementation provides, may read back
        // something else than what was written.
        has_hooks |= resolved_property.declaring_class_id.is_some_and(|class| {
            context
                .codebase
                .get_declaring_property(class.as_bytes(), resolved_property.property_name.as_bytes())
                .is_some_and(|property| {
                    !property.hooks.is_empty()
                        && (property.flags.is_virtual_property()
                            || property.flags.is_abstract()
                            || context
                                .codebase
                                .get_class_like(class.as_bytes())
                                .is_some_and(|metadata| metadata.kind.is_interface()))
                })
        });

        // A magic-governed write goes through `__set()`, never through the real property of the
        // same name that may exist on the declaring class (e.g. a `readonly` backing property).
        if !resolved_property.is_magic
            && let Some(declaring_class_id) = resolved_property.declaring_class_id
        {
            crate::readonly::check_property_write(
                context,
                block_context,
                artifacts,
                property_access.object,
                declaring_class_id,
                resolved_property.property_name,
                property_access_id,
                property_access.span(),
                property_access.property.span(),
                write_kind,
            );
        }

        let mut union_comparison_result = ComparisonResult::new();

        let mut type_match_found = (receiver_takes_any_property
            && resolved_property.declaring_class_id.is_none()
            && !resolved_property.is_magic)
            || union_comparator::is_contained_by(
                context.codebase,
                assigned_value_type,
                in_place_union_type.as_ref().unwrap_or(&resolved_property.property_type),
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

        if type_match_found && let Some(replacement) = union_comparison_result.replacement_union_type {
            widened_assigned_type = Some(match widened_assigned_type {
                Some(existing) => add_union_type(existing, &replacement, context.codebase, CombinerOptions::default()),
                None => replacement,
            });
        }

        if !type_match_found && !in_place_mismatch_reported {
            in_place_mismatch_reported = in_place_union_type.is_some();
            let property_name = resolved_property.property_name;
            let property_type_str = in_place_union_type.as_ref().unwrap_or(&resolved_property.property_type).get_id();
            let assigned_type_str = assigned_value_type.get_id();

            let mut issue;

            if union_comparison_result.type_coerced == Some(true) {
                let issue_kind;

                if union_comparison_result.type_coerced_from_nested_mixed.unwrap_or(false) {
                    issue_kind = IssueCode::MixedPropertyTypeCoercion;
                    issue = Issue::error(format!(
                        "A value with a less specific type `{assigned_type_str}` is being assigned to property `{property_name}` ({property_type_str})."
                    ))
                    .with_note("The assigned value contains a nested `mixed` type, which can hide potential bugs.");
                } else {
                    issue_kind = IssueCode::PropertyTypeCoercion;
                    issue = Issue::error(format!(
                        "A value of a less specific type `{assigned_type_str}` is being assigned to property `{property_name}` ({property_type_str})."
                    ))
                    .with_note(format!("While `{assigned_type_str}` can be assigned to `{property_type_str}`, it is a wider type which may accept values that are invalid for this property."));
                }

                if let Some(value_span) = assigned_value_span {
                    issue = issue.with_annotation(
                        Annotation::primary(value_span)
                            .with_message(format!("This value has the less specific type `{assigned_type_str}`")),
                    );
                } else {
                    issue = issue.with_annotation(
                        Annotation::primary(property_access.span())
                            .with_message("The value assigned to this property is of a less specific type"),
                    );
                }

                if let Some(property_span) = resolved_property.property_span {
                    issue = issue.with_annotation(Annotation::secondary(property_span).with_message(format!(
                        "This property `{property_name}` is declared with type `{property_type_str}`"
                    )));
                }

                if let Some(type_diff) = get_type_diff(context, &resolved_property.property_type, assigned_value_type) {
                    issue = issue.with_note(type_diff);
                }

                context.collector.report_with_code(
                    issue_kind,
                    issue.with_help(
                        "Consider adding a type assertion to narrow the type of the value before the assignment.",
                    ),
                );
            } else {
                if let Some(value_span) = assigned_value_span {
                    issue = Issue::error(format!(
                        "Invalid type for property `{property_name}`: expected `{property_type_str}`, but got `{assigned_type_str}`."
                    ))
                    .with_annotation(
                        Annotation::primary(value_span)
                            .with_message(format!("This expression has type `{assigned_type_str}`")),
                    );
                } else {
                    issue = Issue::error(format!(
                        "Invalid assignment to property `{property_name}`: cannot assign value of type `{assigned_type_str}` to expected type `{property_type_str}`."
                    ))
                    .with_annotation(
                        Annotation::primary(property_access.span())
                            .with_message("The value assigned to this property is of an incompatible type"),
                    );
                }

                if let Some(property_span) = resolved_property.property_span {
                    issue = issue.with_annotation(Annotation::secondary(property_span).with_message(format!(
                        "This property `{property_name}` is declared with type `{property_type_str}`"
                    )));
                }

                if let Some(type_diff) = get_type_diff(context, &resolved_property.property_type, assigned_value_type) {
                    issue = issue.with_note(type_diff);
                }

                context.collector.report_with_code(
                    IssueCode::InvalidPropertyAssignmentValue,
                    issue
                         .with_note(format!("The type `{assigned_type_str}` is not compatible with and cannot be assigned to `{property_type_str}`."))
                         .with_help("Change the assigned value to match the property's type, or update the property's type declaration."),
                );
            }
        }

        // The type a read yields for this property: the distinct read type when writes and reads
        // diverge — a magic property (writes go through `__set`, reads through `__get`) or a hook
        // property with a wider `set` parameter (writes go through `set`, reads through `get`) —
        // else the property type itself (writes round-trip).
        let property_readable_type =
            resolved_property.read_type.clone().unwrap_or_else(|| resolved_property.property_type.clone());
        readable_type = Some(add_optional_union_type(property_readable_type, readable_type.as_ref(), context.codebase));

        resolved_property_type = Some(add_optional_union_type(
            resolved_property.property_type,
            resolved_property_type.as_ref(),
            context.codebase,
        ));

        matched_all_properties &= type_match_found;
    }

    let mut resulting_type = if matched_all_properties && context.settings.memoize_properties {
        let stored_type = widened_assigned_type.unwrap_or_else(|| assigned_value_type.clone());

        // A typed `float` property stores an int as a float, also under `strict_types`.
        Some(match native_float_types.as_slice() {
            [native_type] => store_ints_as_floats(native_type, stored_type),
            _ => stored_type,
        })
    } else {
        resolved_property_type
    };

    if resolution_result.has_ambiguous_path
        || resolution_result.encountered_mixed
        || resolution_result.has_possibly_defined_property
    {
        resulting_type = Some(add_optional_union_type(get_mixed(), resulting_type.as_ref(), context.codebase));
    }

    if resolution_result.has_error_path || resolution_result.has_invalid_path || resolution_result.encountered_null {
        resulting_type = Some(add_optional_union_type(get_never(), resulting_type.as_ref(), context.codebase));
    }

    let resulting_type = Rc::new(resulting_type.unwrap_or_else(get_never));

    if let Some(property_access_id) = property_access_id
        && (!context.settings.memoize_properties || resolution_result.has_unreadable_property || has_hooks)
    {
        block_context.locals.remove(&property_access_id);
    } else if let Some(property_access_id) = property_access_id {
        // Memoize the written value so later reads of the same access see it — but only to the
        // extent it survives a read. When writes and reads diverge — a magic property (read goes
        // through `__get`, yielding the `@property-read` type) or a hook property with a wider `set`
        // parameter (read goes through `get`, yielding the property type) — only the part of the
        // written value that overlaps the read type is observable: intersect with it, and fall back
        // to the full read type when the write converts (a value that shares nothing with the read
        // type, e.g. a string coerced to int). Real and dynamic (`stdClass`) properties round-trip
        // and have no distinct read type, so their written value is memoized as-is.
        let memoized_type = if has_read_clamp && let Some(readable) = &readable_type {
            let observable = intersect_union_types(readable, &resulting_type, context.codebase)
                .filter(|intersection| !intersection.is_never());

            Rc::new(observable.unwrap_or_else(|| readable.clone()))
        } else {
            Rc::clone(&resulting_type)
        };

        block_context.unchecked_property_ids.remove(&property_access_id);
        block_context.locals.insert(property_access_id, memoized_type);
    }

    artifacts.set_rc_expression_type(property_access, Rc::clone(&resulting_type));

    if let Some(property_access_id) = property_access_id {
        block_context.definitely_uninitialized_property_ids.remove(&property_access_id);
    }

    forget_aliased_properties(
        context,
        block_context,
        artifacts,
        property_access,
        property_access_id,
        assigned_value_type,
    );

    if matches!(write_kind, PropertyWriteKind::Direct | PropertyWriteKind::Coalesce)
        || (write_kind == PropertyWriteKind::Mutation
            && block_context
                .scope
                .get_function_like()
                .is_some_and(|method| method.name.as_bytes().eq_ignore_ascii_case(b"__clone")))
    {
        record_initialization(block_context, property_access);
    }

    Ok(())
}

/// Adds the written value to the same property of the other objects that may be the one written to, so after
/// `$other->p = 1` a narrowing of `$this->p` also allows `1`.
fn forget_aliased_properties<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &AnalysisArtifacts,
    property_access: &PropertyAccess<'_>,
    property_access_id: Option<Word>,
    assigned_type: &TUnion,
) where
    A: Arena,
{
    let names = match &property_access.property {
        ClassLikeMemberSelector::Identifier(name) => Some(vec![word(name.value)]),
        ClassLikeMemberSelector::Variable(name) => get_literal_names(artifacts.get_expression_type(name)),
        ClassLikeMemberSelector::Expression(name) => get_literal_names(artifacts.get_expression_type(name.expression)),
        ClassLikeMemberSelector::Missing(_) => return,
    };

    let object_type = artifacts.get_expression_type(property_access.object);
    let written_id = match (names.as_deref(), get_block_expression_id(property_access.object, context, block_context)) {
        (Some([name]), Some(object_id)) => Some(concat_word!(object_id.as_bytes(), b"->", name.as_bytes())),
        _ => None,
    };

    let aliases = block_context
        .locals
        .keys()
        .chain(block_context.clauses.iter().flat_map(|clause| clause.possibilities.keys()))
        .filter(|key| key.as_bytes().starts_with(b"$"))
        .filter_map(|key| {
            let key = key.as_bytes();
            memchr::memmem::find_iter(key, b"->").find_map(|start| {
                let member = &key[start + 2..];
                let member = &member[..memchr::memchr2(b'[', b'-', member).unwrap_or(member.len())];
                let alias = &key[..start + 2 + member.len()];
                if property_access_id.is_some_and(|id| id.as_bytes() == alias)
                    || names.as_ref().is_some_and(|names| !names.iter().any(|name| name.as_bytes() == member))
                {
                    return None;
                }

                let base = key[..start].strip_suffix(b"?").unwrap_or(&key[..start]);
                let may_be_written = match (object_type, block_context.locals.get(&word(base))) {
                    (Some(object_type), Some(base_type)) => {
                        union_comparator::can_be_identical(context.codebase, object_type, base_type)
                    }
                    _ => true,
                };

                may_be_written.then(|| word(alias))
            })
        })
        .collect::<WordSet>();

    for alias in aliases {
        let existing_type = block_context.locals.get(&alias).cloned();
        block_context.remove_descendants(context, alias, existing_type.as_deref().unwrap_or(&get_mixed()), None);

        let Some(existing_type) = existing_type else {
            continue;
        };

        if names.is_none() || assigned_type.is_mixed() {
            block_context.locals.remove(&alias);
        } else if written_id == Some(alias) {
            block_context.locals.insert(alias, Rc::new(assigned_type.clone()));
        } else {
            block_context.locals.insert(
                alias,
                Rc::new(add_union_type(
                    (*existing_type).clone(),
                    assigned_type,
                    context.codebase,
                    CombinerOptions::default(),
                )),
            );
        }
    }
}

pub(super) fn get_literal_names(name_type: Option<&TUnion>) -> Option<Vec<Word>> {
    name_type?.types.iter().map(|atomic| atomic.get_literal_string_value().map(word)).collect()
}

pub(crate) fn record_initialization(block_context: &mut BlockContext<'_>, property_access: &PropertyAccess<'_>) {
    if !block_context.flags.collect_initializations()
        || !matches!(property_access.object, Expression::Variable(Variable::Direct(var)) if var.name == b"$this")
    {
        return;
    }

    let property_name = match &property_access.property {
        ClassLikeMemberSelector::Identifier(ident) => mago_word::concat_word!(b"$", ident.value),
        ClassLikeMemberSelector::Expression(selector) => match selector.expression {
            Expression::Literal(Literal::String(LiteralString { value: Some(value), .. })) => {
                mago_word::concat_word!(b"$", value)
            }
            _ => return,
        },
        ClassLikeMemberSelector::Variable(Variable::Direct(variable)) => {
            match block_context.locals.get(&word(variable.name)).and_then(|name| name.get_single_literal_string_value())
            {
                Some(value) => mago_word::concat_word!(b"$", value),
                None => return,
            }
        }
        _ => return,
    };

    block_context.definitely_initialized_properties.insert(property_name);
    block_context.possibly_initialized_properties.insert(property_name);
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::test_analysis;

    test_analysis! {
        name = memoized_property_assignment,
        code = indoc! {"
            <?php

            class A {
                /** @var int<0, max> */
                private int $a = 0;

                public function work(): void {
                    $this->a++;
                    $this->a--;
                    $this->a += 5;
                    $this->a -= 2;
                    $this->a *= 2;
                    $this->a %= 2;
                    $this->a = 1;
                    $this->a = 0;
                    ++$this->a;
                    --$this->a;
                }
            }
        "}
    }
}
