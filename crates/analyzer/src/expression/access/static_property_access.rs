use mago_allocator::Arena;
use std::rc::Rc;

use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_null;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::StaticPropertyAccess;
use mago_syntax::cst::Variable;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::editor::MemberReference;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::nullsafe::get_short_circuited_type;
use crate::expression::nullsafe::is_short_circuited;
use crate::resolver::class_name::get_class_name_from_atomic;
use crate::resolver::property::report_deprecated_property;
use crate::resolver::static_property::resolve_static_properties;
use crate::utils::expression::expression_is_nullsafe;
use crate::utils::expression::get_block_expression_id;
use crate::utils::expression::get_static_property_access_expression_id;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for StaticPropertyAccess<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let property_access_id = get_static_property_access_expression_id(
            self.class,
            &self.property,
            block_context.scope.get_class_like_name(),
            context.resolved_names,
            Some(context.codebase),
        );

        if context.settings.memoize_properties
            && let Some(property_access_id) = &property_access_id
            && let Some(existing_type) = block_context.locals.get(property_access_id).cloned()
        {
            add_memoized_static_property_reference(context, block_context, artifacts, self.class, &self.property)?;
            artifacts.set_rc_expression_type(self, existing_type);

            return Ok(());
        }

        let resolution_result =
            resolve_static_properties(context, block_context, artifacts, self.class, &self.property, false)?;

        if is_short_circuited(self.class, false, artifacts) {
            artifacts.set_expression_type(self, get_short_circuited_type());

            return Ok(());
        }

        let mut resulting_expression_type = None;
        let memoize = !matches!(self.class, Expression::Identifier(identifier) if !context.codebase.class_like_exists(context.resolved_names.get(identifier)));
        if !resolution_result.has_error_path {
            for resolved_property in resolution_result.properties {
                if let Some(declaring_class_id) = resolved_property.declaring_class_id {
                    artifacts.symbol_references.add_reference_for_property_read(
                        &block_context.scope,
                        declaring_class_id,
                        resolved_property.property_name,
                    );
                }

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

            if resolution_result.has_invalid_path
                || (resolution_result.encountered_null && expression_is_nullsafe(self.class))
            {
                resulting_expression_type =
                    Some(add_optional_union_type(get_null(), resulting_expression_type.as_ref(), context.codebase));
            }
        }

        let resulting_type = Rc::new(resulting_expression_type.unwrap_or_else(get_never));
        if let Some(property_access_id) = property_access_id
            && memoize
        {
            block_context.locals.insert(property_access_id, Rc::clone(&resulting_type));
        }

        artifacts.set_rc_expression_type(self, resulting_type);

        Ok(())
    }
}

/// Adds symbol reference for a memoized static property access.
pub(super) fn add_memoized_static_property_reference<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    class: &'ast Expression<'arena>,
    property: &'ast Variable<'arena>,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let property_name = match property {
        Variable::Direct(var) => word(var.name),
        _ => return Ok(()),
    };

    let class_name = match class.unparenthesized() {
        Expression::Identifier(ident) => Some(word(context.resolved_names.get(ident))),
        Expression::Self_(_) | Expression::Static(_) => block_context.scope.get_class_like_name(),
        Expression::Parent(_) => block_context.scope.get_class_like().and_then(|class| class.direct_parent_class),
        _ => None,
    };
    if artifacts.editor.is_some() {
        super::record_cached_receiver(context, block_context, artifacts, class)?;
        let receiver_type = super::saved_receiver_type(context, block_context, artifacts, class);
        let mut reference = MemberReference::property(
            block_context.scope.get_reference_origin(),
            class.span(),
            property.span(),
            property_name,
        );

        reference.lookup_class = class_name;
        reference.static_access = true;
        reference.uncertain = receiver_type.as_ref().is_some_and(|union| union.can_be_null());
        if let Some(editor) = &mut artifacts.editor {
            editor.record_saved_properties(
                context.codebase,
                block_context.scope.get_class_like_name(),
                reference,
                receiver_type.as_deref(),
            );
        }
    }

    let class_type = if class_name.is_none() {
        artifacts.get_rc_expression_type(class).cloned().or_else(|| {
            get_block_expression_id(class, context, block_context).and_then(|id| block_context.locals.get(&id).cloned())
        })
    } else {
        None
    };

    let codebase = context.codebase;
    for class_name in class_name.into_iter().chain(
        class_type
            .iter()
            .flat_map(|union| union.types.iter())
            .filter_map(|atomic| get_class_name_from_atomic(codebase, atomic).and_then(|name| name.fqcn)),
    ) {
        let Some(declaring_class) =
            codebase.get_declaring_property_class(class_name.as_bytes(), property_name.as_bytes())
        else {
            continue;
        };

        if let Some(class_metadata) = context.codebase.get_class_like_by_name(declaring_class)
            && let Some(property_metadata) = class_metadata.properties.get(&property_name)
            && !block_context.is_enclosing_scope_deprecated()
        {
            report_deprecated_property(
                context,
                &block_context.scope,
                class_metadata,
                property_metadata,
                property.span(),
            );
        }

        artifacts.symbol_references.add_reference_for_property_read(
            &block_context.scope,
            declaring_class,
            property_name,
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::code::IssueCode;
    use crate::test_analysis;
    use indoc::indoc;

    test_analysis! {
        name = read_public_static_property_directly,
        code = indoc! {r#"
            <?php
            class MyClass { public static string $prop = "value"; }
            /** @param string $_s */
            function i_take_string(string $_s): void {}
            i_take_string(MyClass::$prop);
        "#},
    }

    test_analysis! {
        name = read_public_static_property_from_parent,
        code = indoc! {r#"
            <?php
            class ParentClass { public static string $prop = "value"; }
            class ChildClass extends ParentClass {}
            /** @param string $_s */
            function i_take_string(string $_s): void {}
            i_take_string(ChildClass::$prop);
        "#},
    }

    test_analysis! {
        name = read_protected_static_property_from_child,
        code = indoc! {"
            <?php
            class ParentClass { protected static int $prop = 1; }
            class ChildClass extends ParentClass {
                public static function getValue(): int {
                    return self::$prop;
                }
            }
            /** @param int $_i */
            function i_take_int(int $_i): void {}
            i_take_int(ChildClass::getValue());
        "},
    }

    test_analysis! {
        name = read_private_static_property_from_same_class,
        code = indoc! {"
            <?php
            class PrivateTest {
                private static int $secret = 42;
                public static function getSecret(): int {
                    return self::$secret;
                }
            }
        "},
    }

    test_analysis! {
        name = read_static_property_with_static_keyword,
        code = indoc! {r#"
            <?php
            class Base { public static string $name = "Base"; }
            class Sub extends Base { public static string $name = "Sub"; }
            function get_name(Base $instance): string {
                return $instance::$name;
            }
        "#},
    }

    test_analysis! {
        name = read_static_property_dynamically_with_literal,
        code = indoc! {r#"
            <?php
            class MyClass { public static string $prop = "value"; }
            /** @param string $_s */
            function i_take_string(string $_s): void {}
            $propName = 'prop';
            i_take_string(MyClass::${$propName});
        "#},
    }

    test_analysis! {
        name = read_undefined_static_property,
        code = indoc! {"
            <?php
            class MyClass {}
            echo MyClass::$non_existent;
        "},
        issues = [
            IssueCode::NonExistentProperty,
            IssueCode::NoValue,
        ]
    }

    test_analysis! {
        name = read_private_static_property_from_outside,
        code = indoc! {"
            <?php
            class MyClass { private static int $secret = 1; }
            echo MyClass::$secret;
        "},
        issues = [
            IssueCode::UnusedProperty,
            IssueCode::InvalidPropertyRead,
            IssueCode::NoValue,
        ]
    }

    test_analysis! {
        name = read_private_static_property_from_parent_in_child,
        code = indoc! {"
            <?php
            class P { private static int $secret = 1; }
            class C extends P {
                public function getSecret() {
                    return self::$secret;
                }
            }
        "},
        issues = [
            IssueCode::UnusedProperty,
            IssueCode::NonExistentProperty,
            IssueCode::NeverReturn,
        ]
    }

    test_analysis! {
        name = read_protected_static_property_from_outside,
        code = indoc! {"
            <?php
            class MyClass { protected static int $prop = 1; }
            echo MyClass::$prop;
        "},
        issues = [
            IssueCode::InvalidPropertyRead,
            IssueCode::NoValue,
        ]
    }

    test_analysis! {
        name = read_instance_property_statically,
        code = indoc! {"
            <?php
            class HasInstanceProp { public int $instance_prop = 1; }
            echo HasInstanceProp::$instance_prop;
        "},
        issues = [
            IssueCode::InvalidStaticPropertyAccess,
            IssueCode::NoValue,
        ]
    }

    test_analysis! {
        name = read_static_property_on_interface,
        code = indoc! {"
            <?php
            interface MyInterface {}
            echo MyInterface::$some_prop;
        "},
        issues = [
            IssueCode::NonExistentProperty,
            IssueCode::NoValue,
        ]
    }

    test_analysis! {
        name = read_static_property_on_enum,
        code = indoc! {"
            <?php
            enum MyEnum {}
            echo MyEnum::$some_prop;
        "},
        issues = [
            IssueCode::NonExistentProperty,
            IssueCode::NoValue,
        ]
    }

    test_analysis! {
        name = reading_static_property_with_union_type,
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
            function delta(A|B $obj, string $prop): int|float|bool|string|null {
                return $obj::${$prop};
            }
        "#},
    }

    test_analysis! {
        name = static_property_reconciliation,
        code = indoc! {"
            <?php

            class A
            {
                private static null|string $foo = null;

                public static function getFoo(): string
                {
                    if (self::$foo !== null) {
                        return self::$foo;
                    }

                    self::$foo = 'bar';

                    return self::$foo;
                }
            }
        "},
    }
}
