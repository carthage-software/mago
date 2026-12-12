use std::borrow::Cow;
use std::rc::Rc;
use std::slice::from_ref;

use mago_allocator::Arena;
use mago_codex::assertion::Assertion;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::expander::expand_union;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_mixed_maybe_from_loop;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_null;
use mago_codex::ttype::union::TUnion;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_syntax::cst::NullSafePropertyAccess;
use mago_syntax::cst::PropertyAccess;
use mago_syntax::cst::Variable;
use mago_word::Word;
use mago_word::concat_word;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::editor::MemberReference;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::resolver::property::add_property_hook_thrown_exceptions;
use crate::resolver::property::report_deprecated_property;
use crate::resolver::property::resolve_declared_property;
use crate::resolver::property::resolve_instance_properties;
use crate::utils::expression::expression_has_observable_side_effect;
use crate::utils::expression::get_block_expression_id;
use crate::utils::expression::get_property_access_expression_id;
use crate::utils::expression::get_variable_id;
use crate::visibility::is_visible_from_scope;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for PropertyAccess<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_property_access(
            context,
            block_context,
            artifacts,
            self.span(),
            self.object,
            self.arrow.span(),
            &self.property,
            false,
        )
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for NullSafePropertyAccess<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_property_access(
            context,
            block_context,
            artifacts,
            self.span(),
            self.object,
            self.question_mark_arrow.span(),
            &self.property,
            true,
        )
    }
}

#[inline]
fn analyze_property_access<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    span: Span,
    object: &'ast Expression<'arena>,
    arrow_span: Span,
    property_selector: &'ast ClassLikeMemberSelector<'arena>,
    is_null_safe: bool,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let property_access_id = get_property_access_expression_id(
        object,
        property_selector,
        is_null_safe,
        block_context.scope.get_class_like_name(),
        context.resolved_names,
        Some(context.codebase),
    );

    if context.settings.memoize_properties
        && let Some(property_access_id) = &property_access_id
        && let Some(existing_type) = block_context.locals.get(property_access_id).cloned()
        && !expression_has_observable_side_effect(object)
        && (is_null_safe
            || block_context.flags.inside_isset()
            || !block_context.unchecked_property_ids.contains(property_access_id)
            || !get_block_expression_id(object, context, block_context)
                .and_then(|object_id| block_context.locals.get(&object_id))
                .is_some_and(|object_type| object_type.has_null()))
    {
        // Once the receiver is known not to be null, the nullsafe fetch reads what `->` would.
        let existing_type = if is_null_safe
            && let Some(object_id) = get_block_expression_id(object, context, block_context)
            && block_context
                .locals
                .get(&object_id)
                .is_some_and(|object_type| !object_type.can_be_null() && !object_type.possibly_undefined())
            && let Some(non_nullsafe_id) = get_property_access_expression_id(
                object,
                property_selector,
                false,
                block_context.scope.get_class_like_name(),
                context.resolved_names,
                Some(context.codebase),
            )
            && let Some(narrowed_type) = block_context.locals.get(&non_nullsafe_id)
        {
            Rc::clone(narrowed_type)
        } else {
            existing_type
        };

        add_memoized_property_reference(context, block_context, artifacts, object, property_selector, is_null_safe)?;
        add_memoized_property_hook_thrown_exceptions(context, block_context, artifacts, object, property_selector);

        artifacts.set_rc_expression_type(&span, existing_type);

        return Ok(());
    }

    let resolution_result = resolve_instance_properties(
        context,
        block_context,
        artifacts,
        object,
        property_selector,
        arrow_span,
        is_null_safe,
        false, // `for_assignment`
        false, // `known_property`
    )?;

    let mut resulting_expression_type = None;
    if !resolution_result.has_error_path {
        for resolved_property in resolution_result.properties {
            resulting_expression_type = Some(add_optional_union_type(
                resolved_property.property_type,
                resulting_expression_type.as_ref(),
                context.codebase,
            ));
        }

        if resolution_result.has_ambiguous_path
            || resolution_result.encountered_mixed
            || resolution_result.has_possibly_defined_property
        {
            resulting_expression_type =
                Some(add_optional_union_type(get_mixed(), resulting_expression_type.as_ref(), context.codebase));
        }

        if resolution_result.has_invalid_path || resolution_result.encountered_null {
            resulting_expression_type =
                Some(add_optional_union_type(get_null(), resulting_expression_type.as_ref(), context.codebase));
        }

        if resolution_result.encountered_mixed && is_isset_from_loop_mixed(artifacts.get_expression_type(object)) {
            resulting_expression_type = Some(get_mixed_maybe_from_loop(true));
        }
    }

    let narrowed_from_non_nullsafe = if is_null_safe
        && let Some(object_type) = artifacts.get_rc_expression_type(object)
        && !object_type.can_be_null()
        && !object_type.possibly_undefined()
        && let Some(non_nullsafe_id) = get_property_access_expression_id(
            object,
            property_selector,
            false,
            block_context.scope.get_class_like_name(),
            context.resolved_names,
            Some(context.codebase),
        ) {
        block_context.locals.get(&non_nullsafe_id).cloned()
    } else {
        None
    };

    if is_null_safe && let Some(var_id) = get_block_expression_id(object, context, block_context) {
        artifacts
            .true_branch_only_assertions
            .entry((span.start.offset, span.end.offset))
            .or_default()
            .entry(var_id)
            .or_default()
            .push(vec![Assertion::IsNotType(TAtomic::Null)]);
    }

    if let Some(narrowed_rc) = narrowed_from_non_nullsafe {
        if let Some(property_access_id) = property_access_id {
            block_context.locals.insert(property_access_id, Rc::clone(&narrowed_rc));
        }

        artifacts.set_rc_expression_type(&span, narrowed_rc);
        return Ok(());
    }

    let mut resulting_type = resulting_expression_type.unwrap_or_else(get_never);
    if artifacts.get_expression_type(object).is_some_and(|t| t.possibly_undefined()) {
        resulting_type.set_possibly_undefined(true, None);

        // A missing receiver reads as `null`, so a nullsafe access short-circuits to `null`.
        if is_null_safe && !resulting_type.is_never() {
            resulting_type = add_union_type(resulting_type, &get_null(), context.codebase, CombinerOptions::default());
        }
    }

    let object_has_nullsafe_null = artifacts.get_expression_type(object).is_some_and(|t| t.has_nullsafe_null());
    if resolution_result.all_properties_non_nullable
        && ((is_null_safe && resolution_result.encountered_null) || object_has_nullsafe_null)
    {
        resulting_type.set_nullsafe_null(true);
    }

    expand_union(
        context.codebase,
        &mut resulting_type,
        &TypeExpansionOptions {
            self_class: block_context.scope.get_class_like_name(),
            static_class_type: if let Some(calling_class) = block_context.scope.get_class_like_name() {
                StaticClassType::Name(calling_class)
            } else {
                StaticClassType::None
            },
            ..Default::default()
        },
    );

    let resulting_type = Rc::new(resulting_type);
    if let Some(property_access_id) = property_access_id {
        if !is_null_safe && resolution_result.encountered_null && block_context.flags.inside_isset() {
            block_context.unchecked_property_ids.insert(property_access_id);
        } else {
            block_context.unchecked_property_ids.remove(&property_access_id);
        }

        block_context.locals.insert(property_access_id, Rc::clone(&resulting_type));
    }

    artifacts.set_rc_expression_type(&span, resulting_type);

    Ok(())
}

/// Adds symbol reference for a memoized property access.
///
/// When property access is memoized, we still need to track the symbol reference
/// so that unused property detection works correctly.
pub(super) fn add_memoized_property_reference<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    object: &'ast Expression<'arena>,
    property_selector: &'ast ClassLikeMemberSelector<'arena>,
    is_null_safe: bool,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let is_this = matches!(object, Expression::Variable(Variable::Direct(var)) if var.name == b"$this");
    if artifacts.editor.is_some() {
        super::record_cached_receiver(context, block_context, artifacts, object)?;
        if let ClassLikeMemberSelector::Expression(selector) = property_selector {
            super::record_cached_receiver(context, block_context, artifacts, selector.expression)?;
        }
    }

    let selector_type = match property_selector {
        ClassLikeMemberSelector::Variable(variable) => {
            get_variable_id(variable).and_then(|id| block_context.locals.get(&word(id)).cloned())
        }
        ClassLikeMemberSelector::Expression(selector) => {
            artifacts.get_rc_expression_type(selector.expression).cloned().or_else(|| {
                get_block_expression_id(selector.expression, context, block_context)
                    .and_then(|id| block_context.locals.get(&id).cloned())
            })
        }
        _ => None,
    };

    let direct_name = match property_selector {
        ClassLikeMemberSelector::Identifier(ident) => Some(concat_word!(b"$", ident.value)),
        _ => None,
    };

    let names: Cow<'_, [Word]> = match direct_name.as_ref() {
        Some(name) => Cow::Borrowed(from_ref(name)),
        None => Cow::Owned(
            selector_type
                .iter()
                .flat_map(|union| union.types.iter())
                .filter_map(|atomic| atomic.get_literal_string_value().map(|name| concat_word!(b"$", name)))
                .collect(),
        ),
    };

    if artifacts.editor.is_some() {
        let receiver_type = super::saved_receiver_type(context, block_context, artifacts, object);
        let mut reference = MemberReference::property(
            block_context.scope.get_reference_origin(),
            object.span(),
            property_selector.span(),
            word(""),
        );

        reference.dynamic = !matches!(property_selector, ClassLikeMemberSelector::Identifier(_));
        reference.uncertain = selector_type
            .is_some_and(|union| union.types.iter().any(|atomic| atomic.get_literal_string_value().is_none()));
        reference.uncertain |= !is_null_safe && receiver_type.as_ref().is_some_and(|union| union.can_be_null());
        if is_this {
            reference.lookup_class = block_context.scope.get_class_like_name();
        }

        if let Some(editor) = &mut artifacts.editor {
            for name in names.iter() {
                reference.name = *name;
                editor.record_saved_properties(
                    context.codebase,
                    block_context.scope.get_class_like_name(),
                    reference,
                    receiver_type.as_deref(),
                );
            }
        }
    }

    for &property_name in names.iter() {
        let lookup_classes = memoized_lookup_classes(context, block_context, artifacts, object);

        for lookup_class in lookup_classes {
            let Some(class_metadata) = context.codebase.get_class_like_by_name(lookup_class) else {
                continue;
            };

            let Some(resolution) = resolve_declared_property(
                context.codebase,
                class_metadata,
                property_name,
                true,
                block_context.scope.get_class_like_name(),
            ) else {
                continue;
            };

            if !block_context.is_enclosing_scope_deprecated() {
                report_deprecated_property(
                    context,
                    &block_context.scope,
                    resolution.declaring_class,
                    resolution.property,
                    property_selector.span(),
                );
            }

            artifacts.symbol_references.add_reference_for_property_read(
                &block_context.scope,
                resolution.declaring_class.name,
                property_name,
            );
        }
    }

    Ok(())
}

fn memoized_lookup_classes<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &AnalysisArtifacts,
    object: &Expression<'arena>,
) -> Vec<Word>
where
    A: Arena,
{
    let mut lookup_classes: Vec<Word> = Vec::new();

    if matches!(object, Expression::Variable(Variable::Direct(var)) if var.name == b"$this") {
        if let Some(class_name) = block_context.scope.get_class_like_name() {
            lookup_classes.push(class_name);
        }
    } else if let Some(object_type) = artifacts.get_expression_type(object).or_else(|| {
        get_block_expression_id(object, context, block_context)
            .and_then(|id| block_context.locals.get(&id).map(AsRef::as_ref))
    }) {
        for atomic in object_type.types.iter() {
            lookup_classes.extend(atomic.get_all_object_names());
        }
    }

    lookup_classes
}

fn add_memoized_property_hook_thrown_exceptions<'ctx, 'ast, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &AnalysisArtifacts,
    object: &'ast Expression<'arena>,
    property_selector: &'ast ClassLikeMemberSelector<'arena>,
) where
    A: Arena,
{
    let ClassLikeMemberSelector::Identifier(ident) = property_selector else {
        return;
    };

    let property_name = concat_word!(b"$", ident.value);

    for lookup_class in memoized_lookup_classes(context, block_context, artifacts, object) {
        let Some(class_metadata) = context.codebase.get_class_like_by_name(lookup_class) else {
            continue;
        };

        let Some(resolution) = resolve_declared_property(
            context.codebase,
            class_metadata,
            property_name,
            true,
            block_context.scope.get_class_like_name(),
        ) else {
            continue;
        };

        if !resolution.is_magic()
            && is_visible_from_scope(
                context.codebase,
                resolution.property.read_visibility,
                resolution.declaring_class.name.as_bytes(),
                block_context.scope.get_class_like_name(),
            )
        {
            add_property_hook_thrown_exceptions(
                block_context,
                object,
                property_name,
                resolution.property,
                false,
                property_selector.span(),
            );
        }
    }
}

pub(crate) fn is_isset_from_loop_mixed(object_type: Option<&TUnion>) -> bool {
    object_type.is_some_and(|object_type| object_type.types.iter().all(TAtomic::is_mixed_isset_from_loop))
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = accessing_generic_property,
        code = indoc! {"
            <?php

            /**
             * @template K
             * @template V
             */
            class Collection
            {
                /**
                 * @var array<K, V>
                 */
                public $items = [];
            }

            /**
             * @param Collection<int, non-empty-string> $collection
             *
             * @return null|non-empty-string
             */
            function read_entries(Collection $collection, int $key): null|string {
                return $collection->items[$key] ?? null;
            }
        "}
    }

    test_analysis! {
        name = accessing_string_enum_properties,
        code = indoc! {"
            <?php

            enum Color: string {
                case Red = 'red';
                case Green = 'green';
                case Blue = 'blue';
            }

            /**
             * @return 'Red'|'Green'|'Blue'
             */
            function get_color_name(Color $color): string {
                return $color->name;
            }

            /**
             * @return 'red'|'green'|'blue'
             */
            function get_color_value(Color $color): string {
                return $color->value;
            }

            /**
             * @return 'Red'
             */
            function get_specific_case_name(): string {
                return Color::Red->name;
            }

            /**
             * @return 'red'
             */
            function get_specific_case_value(): string {
                return Color::Red->value;
            }
        "}
    }

    test_analysis! {
        name = accessing_int_enum_properties,
        code = indoc! {"
            <?php

            enum Color: int {
                case Red = 0;
                case Green = 1;
                case Blue = 2;
            }

            /**
             * @return 'Red'|'Green'|'Blue'
             */
            function get_color_name(Color $color): string {
                return $color->name;
            }

            /**
             * @return 0|1|2
             */
            function get_color_value(Color $color): int {
                return $color->value;
            }

            /**
             * @return 'Red'
             */
            function get_specific_case_name(): string {
                return Color::Red->name;
            }

            /**
             * @return 0
             */
            function get_specific_case_value(): int {
                return Color::Red->value;
            }
        "}
    }

    test_analysis! {
        name = accessing_enum_properties,
        code = indoc! {"
            <?php

            enum Color {
                case Red;
                case Green;
                case Blue;
            }

            /**
             * @return 'Red'|'Green'|'Blue'
             */
            function get_color_name(Color $color): string {
                return $color->name;
            }

            /**
             * @return 'Red'
             */
            function get_specific_case_name(): string {
                return Color::Red->name;
            }
        "}
    }

    test_analysis! {
        name = redundant_nullsafe_property_access,
        code = indoc! {"
            <?php

            class Foo {
                public string $bar = '';
            }

            function test(Foo $foo): void {
                echo $foo?->bar;
            }
        "},
        issues = [
            IssueCode::RedundantNullsafeOperator,
        ]
    }

    test_analysis! {
        name = accessing_property_on_null,
        code = indoc! {"
            <?php

            class Foo {
                public string $bar = '';
            }

            function test(?Foo $foo): void {
                echo $foo->bar;
            }
        "},
        issues = [
            IssueCode::PossiblyNullPropertyAccess,
        ]
    }

    test_analysis! {
        name = accessing_property_on_null_inside_coalescing,
        code = indoc! {"
            <?php

            class Foo {
                public string $bar = '';
            }

            function test(?Foo $foo): void {
                $bar = $foo->bar ?? 'default';

                echo $bar;
            }
        "},
    }

    test_analysis! {
        name = accessing_property_on_null_inside_isset,
        code = indoc! {r#"
            <?php

            class Foo {
                public string $bar = '';
            }

            function test(?Foo $foo): void {
                if (isset($foo->bar)) {
                    echo "Property exists";
                }
            }
        "#},
    }

    test_analysis! {
        name = accessing_property_on_nullsafe,
        code = indoc! {"
            <?php

            class Foo {
                public string $bar = '';
            }

            function test(?Foo $foo): void {
                echo $foo?->bar;
            }
        "},
        issues = []
    }

    test_analysis! {
        name = accessing_property_on_mixed,
        code = indoc! {"
            <?php

            function test(mixed $value): void {
                echo $value->bar;
            }
        "},
        issues = [
            IssueCode::MixedPropertyAccess,
            IssueCode::MixedArgument,
        ]
    }

    test_analysis! {
        name = accessing_property_on_non_object,
        code = indoc! {"
            <?php

            function test(int $value): void {
                echo $value->bar;
            }
        "},
        issues = [
            IssueCode::InvalidPropertyAccess,
        ]
    }

    test_analysis! {
        name = accessing_non_existent_property,
        code = indoc! {"
            <?php

            class Foo {
                public string $bar = '';
            }

            function i_take_null(null $_): void {}

            function test(Foo $foo): void {
                i_take_null($foo->baz);
            }
        "},
        issues = [
            IssueCode::NonExistentProperty,
            IssueCode::MixedArgument,
        ]
    }

    test_analysis! {
        name = accessing_property_on_generic_object,
        code = indoc! {"
            <?php

            /**
             * @template T
             */
            class GenericClass {
                /**
                 * @var T
                 */
                public $value;
            }

            /**
             * @param GenericClass<int> $generic
             *
             * @return int
             */
            function test(GenericClass $generic): int {
                return $generic->value;
            }
        "}
    }

    test_analysis! {
        name = property_access_definite_null_error,
        code = indoc! {"
            <?php

            function test(): null {
                $obj = null;
                $value = $obj->property;
                return $value;
            }
        "},
        issues = [
            IssueCode::NullPropertyAccess,
        ]
    }

    test_analysis! {
        name = property_access_dynamic_name_unknown_type,
        code = indoc! {r#"
            <?php

            class Foo { public string $known = "val"; }

            function test(): string {
                $obj = new Foo();
                return $obj->{$propName};
             }
        "#},
        issues = [
            IssueCode::UndefinedVariable,
            IssueCode::InvalidMemberSelector,
            IssueCode::MixedReturnStatement,
        ]
    }

    test_analysis! {
        name = property_access_dynamic_name_literal_string,
        code = indoc! {r#"
            <?php
            class Foo { public string $known = "val"; }

            function test(): string {
                $obj = new Foo();
                $propName = "k" . "nown";
                return $obj->{$propName};
            }
        "#},
    }

    test_analysis! {
        name = property_access_dynamic_numeric_name,
        code = indoc! {r#"
            <?php

            class Foo { public string $known = "val"; }

            function test(): string {
                $obj = new Foo();
                $propName = 123;
                return $obj->{$propName};
            }
        "#},
        issues = [
            IssueCode::NonExistentProperty,
            IssueCode::MixedReturnStatement,
        ]
    }

    test_analysis! {
        name = property_access_on_generic_object_type_error,
        code = indoc! {"
            <?php

            function get_prop(object $obj): mixed {
                return $obj->some_property;
            }
        "},
        issues = [IssueCode::AmbiguousObjectPropertyAccess]
    }

    test_analysis! {
        name = property_access_nullsafe_on_nullable_union_valid,
        code = indoc! {r#"
            <?php
            class Bar { public string $prop = "value"; }

            function get_prop_safe(Bar|null $obj): ?string {
                return $obj?->prop;
            }
        "#},
    }

    test_analysis! {
        name = property_access_on_interface_variable,
        code = indoc! {"
            <?php

            interface MyInterface {}

            function get_prop_from_interface(MyInterface $iface): null {
                return $iface->some_prop;
            }
        "},
        issues = [
            IssueCode::NonExistentProperty,
            IssueCode::MixedReturnStatement,
        ]
    }

    test_analysis! {
        name = property_access_on_enum_variable,
        code = indoc! {"
            <?php

            enum X {}

            function get_prop_from_enum(X $x): null {
                return $x->some_prop;
            }
        "},
        issues = [
            IssueCode::NonExistentProperty,
        ]
    }

    test_analysis! {
        name = property_access_on_final_class_variable,
        code = indoc! {"
            <?php

            final class X {}

            function get_prop_from_final_class(X $x): null {
                return $x->some_prop;
            }
        "},
        issues = [
            IssueCode::NonExistentProperty,
        ]
    }

    test_analysis! {
        name = property_access_chain_intermediate_possibly_null,
        code = indoc! {r#"
            <?php

            class A { public ?B $b_prop = null; }
            class B { public string $c_prop = "value"; }

            function get_nested(A $a): ?string {
                return $a->b_prop->c_prop;
            }
        "#},
        issues = [
            IssueCode::PossiblyNullPropertyAccess
        ]
    }

    test_analysis! {
        name = property_access_chain_nullsafe_intermediate,
        code = indoc! {r#"
            <?php

            class A { public ?B $b_prop = null; }
            class B { public string $c_prop = "value"; }

            function get_nested_safe(A $a): ?string {
                return $a->b_prop?->c_prop;
            }
        "#},
    }

    test_analysis! {
        name = property_access_on_void_function_result,
        code = indoc! {"
            <?php

            function returns_void(): void {}

            $result = returns_void();
            echo $result->property;
        "},
        issues = [
            IssueCode::NullPropertyAccess,
        ]
    }

    test_analysis! {
        name = property_access_multiple_selectors,
        code = indoc! {"
            <?php

            class a
            {
                public string $x = '';
                public bool $y = false;
            }

            class b
            {
                public int $x = 1;
                public float $y = 1.2;
            }

            /**
             * @template T of scalar
             */
            class c
            {
                /**
                 * @var list<T>
                 */
                public array $x = [];

                public false $y = false;
            }

            /**
             * @param a|b|c<int> $o
             * @param 'x'|'y' $p
             * @return bool|float|string|int|list<int>
             */
            function get(a|b|c $o, string $p): bool|float|string|int|array
            {
                return $o->{$p};
            }
        "},
    }

    test_analysis! {
        name = accessing_non_existent_class_property,
        code = indoc! {"
            <?php

            function example($class): void {
                if ($class instanceof NonExistingClass) {
                    $class->bar;
                }
            }
        "},
        issues = [
            IssueCode::NonExistentClassLike,
            IssueCode::NonExistentClassLike,
            IssueCode::UnusedStatement,
        ]
    }

    test_analysis! {
        name = trait_property_access,
        code = indoc! {r#"
            <?php

            trait A {
                private string $x = "hello 1";
                protected string $y = "hello 2";
            }

            class B {
                use A;

                public function c(): void {
                    echo $this->x; // private property access
                    echo $this->y; // protected property access
                }
            }

            new B()->c();
        "#},
    }
}
