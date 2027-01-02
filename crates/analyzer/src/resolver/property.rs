use std::borrow::Cow;

use foldhash::HashMap;
use indexmap::IndexMap;
use mago_allocator::Arena;
use mago_bytes::BytesDisplay;
use mago_bytes::trim_start_byte;
use mago_codex::context::ScopeContext;
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::property::PropertyMetadata;
use mago_codex::metadata::ttype::TypeMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::TType;
use mago_codex::ttype::TypeRef;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::r#enum::TEnum;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::expander;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_null;
use mago_codex::ttype::resolve_unbound_generic_parameters;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Variable;
use mago_text_edit::TextEdit;
use mago_word::Word;
use mago_word::ascii_lowercase_word;
use mago_word::concat_word;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::editor::MemberReference;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block::PossiblyThrownGenericException;
use crate::error::AnalysisError;
use crate::external::PropertyAccessKind;
use crate::resolver::class_name::report_non_existent_class_like;
use crate::resolver::method::collect_mixin_types;
use crate::resolver::method::has_incomplete_hierarchy;
use crate::resolver::selector::resolve_nullsafe_member_selector;
use crate::utils::exception::get_throw_type_object_names;
use crate::utils::exception::is_structural_throw_type;
use crate::utils::names::display_class_like_name;
use crate::utils::symbol_existence::is_static_property_proven;
use crate::utils::template::get_template_types_for_class_member;
use crate::visibility::check_resolved_property_read_visibility;
use crate::visibility::check_resolved_property_write_visibility;
use crate::visibility::effective_write_visibility;
use crate::visibility::is_reached_through_narrowed_this;
use crate::visibility::is_resolved_property_visible;
use crate::visibility::is_visible_from_scope;
use crate::visibility::private_member_scope;

/// Represents a successfully resolved instance property.
#[derive(Debug)]
pub struct ResolvedProperty {
    pub property_name: Word,
    pub lookup_class: Option<Word>,
    pub declaring_class_id: Option<Word>,
    pub property_span: Option<Span>,
    pub property_type: TUnion,
    pub is_magic: bool,
    /// When resolved for assignment and writes diverge from reads, the type a read produces
    /// regardless of the written value: the `@property-read` type of a magic property (reads go
    /// through `__get`) or the declared type of a hook property with a `set` parameter (reads go
    /// through `get`). `property_type` here is the (possibly wider) write type — the `@property-write`
    /// type or the `set` parameter type — so a written value that is not assignable to `read_type`
    /// does not survive a read; memoization clamps to `read_type` in that case. `None` for reads
    /// and for real/dynamic properties, whose writes round-trip (`property_type` is the read type).
    pub read_type: Option<TUnion>,
}

/// Holds the results of a property resolution attempt.
#[derive(Debug, Default)]
pub struct PropertyResolutionResult {
    pub properties: Vec<ResolvedProperty>,
    pub has_ambiguous_path: bool,
    pub has_error_path: bool,
    pub has_invalid_path: bool,
    pub has_hidden_property: bool,
    pub encountered_null: bool,
    pub encountered_mixed: bool,
    pub has_possibly_defined_property: bool,
    /// True when a successfully written extension property cannot subsequently be read.
    pub has_unreadable_property: bool,
    /// True if all resolved properties are non-nullable.
    /// When combined with `encountered_null` and nullsafe access, indicates
    /// the null in the result type came ONLY from nullsafe short-circuit.
    pub all_properties_non_nullable: bool,
    /// Properties missing on some members of a union read inside `isset`, reported only when no member has them.
    missing_isset_properties: Option<Vec<(Word, Word)>>,
}

/// Resolves all possible instance properties from an object expression and a member selector.
pub fn resolve_instance_properties<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    object_expression: &'ast Expression<'arena>,
    property_selector: &'ast ClassLikeMemberSelector<'arena>,
    operator_span: Span,
    is_null_safe: bool,
    for_assignment: bool,
    known_property: bool,
) -> Result<PropertyResolutionResult, AnalysisError>
where
    A: Arena,
{
    let mut result = PropertyResolutionResult::default();

    // A compound write (`$o[$i++]->p .= 'x'`) has read the target already: PHP evaluates its object once.
    if !for_assignment || artifacts.get_expression_type(object_expression).is_none() {
        let was_inside_general_use = block_context.flags.inside_general_use();
        block_context.flags.set_inside_general_use(true);
        object_expression.analyze(context, block_context, artifacts)?;
        block_context.flags.set_inside_general_use(was_inside_general_use);
    }

    let selectors = resolve_nullsafe_member_selector(
        context,
        block_context,
        artifacts,
        object_expression,
        property_selector,
        is_null_safe,
        true,
    )?;

    let Some(object_type) = artifacts.get_rc_expression_type(object_expression).cloned() else {
        return Ok(result);
    };

    let is_nullable = object_type.can_be_null() || object_type.possibly_undefined();
    let is_all_null = object_type.is_null() || object_type.is_void();

    if is_null_safe && !is_nullable && !is_all_null && !object_type.has_nullsafe_null() {
        report_redundant_nullsafe(context, operator_span, object_expression, &object_type, false);
    }

    let mut property_names = Vec::new();
    for selector in selectors {
        if selector.is_dynamic() {
            result.has_ambiguous_path = true;
        }

        if let Some(name) = selector.name() {
            property_names.push(concat_word!("$", &name));
        } else {
            result.has_invalid_path = true;
        }
    }

    if block_context.flags.inside_isset() && object_type.types.len() > 1 {
        result.missing_isset_properties = Some(vec![]);
    }

    let mut object_atomics = object_type.types.iter().collect::<Vec<_>>();
    while let Some(object_atomic) = object_atomics.pop() {
        if let TAtomic::GenericParameter(parameter) = object_atomic {
            object_atomics.extend(parameter.get_bound_types());

            continue;
        }

        if object_atomic.is_null()
            && object_type.ignore_nullable_issues()
            && !is_all_null
            && !is_null_safe
            && !block_context.flags.inside_isset()
        {
            continue;
        }

        if object_atomic.is_null() || object_atomic.is_void() {
            result.encountered_null = true;

            if !is_null_safe && !object_type.has_nullsafe_null() {
                report_access_on_null(
                    context,
                    block_context,
                    object_expression.span(),
                    operator_span,
                    is_all_null,
                    object_atomic.is_void(),
                );
            }

            continue;
        }

        if object_atomic.is_false() && object_type.ignore_falsable_issues() {
            continue;
        }

        let closure_object;
        let object = match object_atomic {
            TAtomic::Object(object) => object,
            TAtomic::Callable(callable) if callable.is_closure() => {
                closure_object = TObject::new_named(word("Closure"));
                &closure_object
            }
            _ => {
                result.has_invalid_path |= !object_atomic.is_never();
                if object_type.is_mixed() {
                    result.encountered_mixed = true;
                }

                if !block_context.flags.inside_isset() && !object_atomic.is_never() {
                    report_access_on_non_object(
                        context,
                        &object_type,
                        object_atomic,
                        property_selector,
                        object_expression.span(),
                    );
                }

                continue;
            }
        };

        let object = match object {
            TObject::HasMethod(has_method) => has_method
                .intersection_types
                .iter()
                .flatten()
                .find_map(|part| match part {
                    TAtomic::Object(shape @ TObject::WithProperties(_)) => Some(shape),
                    _ => None,
                })
                .unwrap_or(object),
            _ => object,
        };

        let classname = match object {
            TObject::Any => {
                result.has_ambiguous_path = true;

                if !block_context.flags.inside_isset() && !known_property {
                    report_ambiguous_access(
                        context,
                        property_selector.span(),
                        object_expression.span(),
                        word("object"),
                    );
                }

                continue;
            }
            TObject::HasMethod(has_method) => {
                let all_properties_match = property_names.iter().all(|prop_name| {
                    let prop_name_without_dollar = word(trim_start_byte(prop_name.as_bytes(), b'$'));
                    type_has_property_assertion(has_method.intersection_types.as_deref(), prop_name_without_dollar)
                });

                if all_properties_match {
                    for prop_name in &property_names {
                        result.properties.push(ResolvedProperty {
                            lookup_class: None,
                            property_span: None,
                            property_name: *prop_name,
                            declaring_class_id: None,
                            property_type: get_mixed(),
                            is_magic: false,
                            read_type: None,
                        });
                    }
                } else {
                    result.has_ambiguous_path = true;
                    if !block_context.flags.inside_isset() && !known_property {
                        report_ambiguous_access(
                            context,
                            property_selector.span(),
                            object_expression.span(),
                            object_type.get_id(),
                        );
                    }
                }

                continue;
            }
            TObject::HasProperty(has_property) => {
                let all_properties_match = property_names.iter().all(|prop_name| {
                    let prop_name_without_dollar = word(trim_start_byte(prop_name.as_bytes(), b'$'));
                    has_property.has_property(prop_name_without_dollar)
                        || type_has_property_assertion(
                            has_property.intersection_types.as_deref(),
                            prop_name_without_dollar,
                        )
                });

                if all_properties_match {
                    for prop_name in &property_names {
                        result.properties.push(ResolvedProperty {
                            lookup_class: None,
                            property_span: None,
                            property_name: *prop_name,
                            declaring_class_id: None,
                            property_type: get_mixed(),
                            is_magic: false,
                            read_type: None,
                        });
                    }
                } else {
                    result.has_ambiguous_path = true;
                    if !block_context.flags.inside_isset() && !known_property {
                        report_ambiguous_access(
                            context,
                            property_selector.span(),
                            object_expression.span(),
                            object_type.get_id(),
                        );
                    }
                }

                continue;
            }
            TObject::WithProperties(object) => {
                for prop_name in &property_names {
                    let key = word(trim_start_byte(prop_name.as_bytes(), b'$'));
                    let Some((_, value)) = object.known_properties.get_key_value(&key) else {
                        if object.sealed {
                            result.has_invalid_path = true;

                            report_non_existent_property(
                                context,
                                object_type.get_id(),
                                *prop_name,
                                property_selector.span(),
                                object_expression.span(),
                                true,
                            );

                            continue;
                        }

                        result.has_ambiguous_path = true;

                        if !block_context.flags.inside_isset() && !known_property {
                            report_ambiguous_access(
                                context,
                                property_selector.span(),
                                object_expression.span(),
                                object_type.get_id(),
                            );
                        }

                        continue;
                    };

                    let is_optional = value.0;
                    let mut property_type = value.1.clone();

                    if is_optional {
                        if !for_assignment && !block_context.flags.inside_isset() {
                            report_possibly_non_existent_property(
                                context,
                                object_type.get_id(),
                                *prop_name,
                                property_selector.span(),
                                object_expression.span(),
                            );
                        }

                        property_type = property_type.as_nullable();
                    }

                    let resolved_property = ResolvedProperty {
                        lookup_class: None,
                        property_span: None,
                        property_name: *prop_name,
                        declaring_class_id: None,
                        property_type,
                        is_magic: false,
                        read_type: None,
                    };

                    result.properties.push(resolved_property);
                }

                continue;
            }
            TObject::Named(named_object) => named_object.get_name(),
            TObject::Enum(r#enum) => r#enum.get_name(),
        };

        let magic_method_name = if for_assignment { "__set" } else { "__get" };
        let mut magic_method_identifier = MethodIdentifier::new(classname, word(magic_method_name));
        magic_method_identifier = context.codebase.get_declaring_method_identifier(&magic_method_identifier);
        let magic_method = context.codebase.get_method_by_id(&magic_method_identifier);

        for prop_name in &property_names {
            if let TObject::Enum(enum_type) = object
                && let Some(mut resolved) = resolve_enum_builtin_property(context, enum_type, *prop_name)
            {
                resolved.lookup_class = Some(classname);
                result.properties.push(resolved);
                continue;
            }

            let resolved_property = match resolve_external_property(
                context,
                classname,
                *prop_name,
                property_selector.span(),
                object,
                for_assignment,
                &mut result,
            )? {
                Some(ExternalPropertyResolution::Resolved(property)) => Some(property),
                Some(ExternalPropertyResolution::Invalid) => None,
                None => find_property_in_class(
                    context,
                    block_context,
                    artifacts,
                    classname,
                    *prop_name,
                    property_selector,
                    object_expression,
                    object,
                    operator_span,
                    for_assignment,
                    &mut result,
                    magic_method.is_some(),
                ),
            };

            let Some(mut resolved_property) = resolved_property else {
                result.has_invalid_path = true;

                continue;
            };
            resolved_property.lookup_class = Some(classname);

            if resolved_property.is_magic {
                match magic_method {
                    None => report_magic_property_without_get_set_method(
                        context,
                        object_expression.span(),
                        property_selector.span(),
                        classname,
                        *prop_name,
                        for_assignment,
                    ),
                    Some(method)
                        if (for_assignment || !block_context.flags.inside_isset())
                            && !is_documented_magic_property(context.codebase, &resolved_property, for_assignment) =>
                    {
                        let class_like =
                            context.codebase.get_class_like(magic_method_identifier.get_class_name().as_bytes());
                        for thrown_type in context.codebase.get_function_like_thrown_types(class_like, method) {
                            for exception in thrown_type.type_union.types.iter().flat_map(TAtomic::get_all_object_names)
                            {
                                block_context
                                    .possibly_thrown_exceptions
                                    .entry(exception)
                                    .or_default()
                                    .insert(property_selector.span());
                            }
                        }
                    }
                    Some(_) => {}
                }

                artifacts
                    .symbol_references
                    .add_reference_for_method_call(&block_context.scope, &magic_method_identifier);
            }

            if let Some(declaring_class_id) = resolved_property.declaring_class_id {
                if !resolved_property.is_magic
                    && let Some(declaring_class) = context.codebase.get_class_like(declaring_class_id.as_bytes())
                {
                    add_property_hook_thrown_exceptions(
                        context.codebase,
                        block_context,
                        object_expression,
                        declaring_class,
                        *prop_name,
                        for_assignment,
                        property_selector.span(),
                    );
                }

                if for_assignment {
                    artifacts.symbol_references.add_reference_for_property_write(
                        &block_context.scope,
                        declaring_class_id,
                        resolved_property.property_name,
                    );
                } else {
                    artifacts.symbol_references.add_reference_for_property_read(
                        &block_context.scope,
                        declaring_class_id,
                        resolved_property.property_name,
                    );
                }
            }

            result.properties.push(resolved_property);
        }
    }

    if let Some(missing_properties) = result.missing_isset_properties.take()
        && result.properties.is_empty()
        && !result.has_possibly_defined_property
    {
        for (class_id, prop_name) in missing_properties {
            report_non_existent_property(
                context,
                class_id,
                prop_name,
                property_selector.span(),
                object_expression.span(),
                false,
            );
        }
    }

    result.all_properties_non_nullable =
        !result.properties.is_empty() && result.properties.iter().all(|p| !p.property_type.is_nullable());

    if let Some(editor) = &mut artifacts.editor {
        let mut reference = MemberReference::property(
            block_context.scope.get_reference_origin(),
            object_expression.span(),
            property_selector.span(),
            word(""),
        );
        reference.dynamic = !matches!(property_selector, ClassLikeMemberSelector::Identifier(_));
        reference.write = for_assignment;
        reference.uncertain = result.encountered_null && !is_null_safe;
        editor.record_properties(reference, &result);
    }

    Ok(result)
}

enum ExternalPropertyResolution {
    Resolved(ResolvedProperty),
    Invalid,
}

fn resolve_external_property<A>(
    context: &mut Context<'_, '_, A>,
    class: Word,
    property: Word,
    span: Span,
    object: &TObject,
    for_assignment: bool,
    result: &mut PropertyResolutionResult,
) -> Result<Option<ExternalPropertyResolution>, AnalysisError>
where
    A: Arena,
{
    if context.external_analysis_session.is_none() || !context.plugin_registry.may_have_property_type_provider() {
        return Ok(None);
    }

    let property_without_dollar = trim_start_byte(property.as_bytes(), b'$');
    let receiver_type = TUnion::from_atomic(TAtomic::Object(object.clone()));
    let Some(effective) = context.plugin_registry.get_property_type(
        context.codebase,
        class.as_bytes(),
        property_without_dollar,
        if for_assignment { PropertyAccessKind::Write } else { PropertyAccessKind::Read },
        &receiver_type,
        span,
        context.external_analysis_session,
    ) else {
        return Ok(None);
    };

    if for_assignment {
        let Some(write_type) = effective.write_type else {
            report_external_invalid_property_access(context, class, property, span, true);
            result.has_error_path = true;
            return Ok(Some(ExternalPropertyResolution::Invalid));
        };

        result.has_unreadable_property |= effective.read_type.is_none();
        return Ok(Some(ExternalPropertyResolution::Resolved(ResolvedProperty {
            lookup_class: None,
            property_name: property,
            declaring_class_id: None,
            property_span: None,
            property_type: write_type,
            is_magic: true,
            read_type: effective.read_type,
        })));
    }

    let Some(read_type) = effective.read_type else {
        report_external_invalid_property_access(context, class, property, span, false);
        result.has_error_path = true;
        return Ok(Some(ExternalPropertyResolution::Invalid));
    };

    Ok(Some(ExternalPropertyResolution::Resolved(ResolvedProperty {
        lookup_class: None,
        property_name: property,
        declaring_class_id: None,
        property_span: None,
        property_type: read_type,
        is_magic: true,
        read_type: None,
    })))
}

fn report_external_invalid_property_access<A>(
    context: &mut Context<'_, '_, A>,
    class: Word,
    property: Word,
    span: Span,
    for_assignment: bool,
) where
    A: Arena,
{
    let class = context.codebase.get_class_like(class.as_bytes()).map_or(class, |metadata| metadata.original_name);
    let (code, action, direction) = if for_assignment {
        (IssueCode::InvalidPropertyWrite, "write to", "read-only")
    } else {
        (IssueCode::InvalidPropertyRead, "read from", "write-only")
    };
    context.collector.report_with_code(
        code,
        Issue::error(format!("Cannot {action} extension-provided {direction} property `{class}::{property}`."))
            .with_annotation(Annotation::primary(span).with_message(format!("This property is {direction}"))),
    );
}

/// Resolves built-in enum properties (`name` and `value`) with literal types.
///
/// For a specific enum case like `Foo::Bar`, returns the literal type:
/// - `name` returns `string('Bar')`
/// - `value` returns `string('bar')` or `int(123)` for backed enums
///
/// For a general enum type like `Color $c`, returns a union of all case literals:
/// - `name` returns `'Red'|'Green'|'Blue'`
/// - `value` returns `'red'|'green'|'blue'`
fn resolve_enum_builtin_property<A>(
    context: &Context<'_, '_, A>,
    enum_type: &TEnum,
    prop_name: Word,
) -> Option<ResolvedProperty>
where
    A: Arena,
{
    let prop_str = trim_start_byte(prop_name.as_bytes(), b'$');
    let property_type = get_enum_builtin_property_type(context.codebase, enum_type, prop_str)?;

    Some(ResolvedProperty {
        lookup_class: None,
        property_span: None,
        property_name: prop_name,
        declaring_class_id: Some(word(if prop_str == b"name" { "UnitEnum" } else { "BackedEnum" })),
        property_type,
        is_magic: false,
        read_type: None,
    })
}

/// The type of an enum's `name` or `value` property, given without the `$`; `None` for any other
/// property, or for `value` on a unit enum.
pub fn get_enum_builtin_property_type(
    codebase: &CodebaseMetadata,
    enum_type: &TEnum,
    property_name: &[u8],
) -> Option<TUnion> {
    let class_metadata = codebase.get_class_like(enum_type.name.as_bytes())?;
    let cases: Vec<_> = if let Some(case_name) = enum_type.case {
        class_metadata.enum_cases.get(&case_name).into_iter().collect()
    } else {
        class_metadata.enum_cases.values().collect()
    };

    let types: Vec<TAtomic> = match property_name {
        b"name" => cases.iter().map(|case| TAtomic::Scalar(TScalar::literal_string(case.name))).collect(),
        b"value" => cases.iter().filter_map(|case| case.value_type.clone()).collect(),
        _ => return None,
    };

    if types.is_empty() { None } else { Some(TUnion::from_vec(types)) }
}

pub(crate) fn add_property_hook_thrown_exceptions(
    codebase: &CodebaseMetadata,
    block_context: &mut BlockContext<'_>,
    object_expression: &Expression,
    declaring_class: &ClassLikeMetadata,
    prop_name: Word,
    for_assignment: bool,
    span: Span,
) {
    let Some(hook) = declaring_class
        .properties
        .get(&prop_name)
        .and_then(|property| property.hooks.get(&word(if for_assignment { b"set" } else { b"get" })))
    else {
        return;
    };

    if is_backing_store_access(object_expression, prop_name, block_context) {
        return;
    }

    for thrown_type in codebase.get_property_hook_thrown_types(declaring_class, prop_name, hook) {
        for atomic in thrown_type.type_union.types.iter() {
            if !atomic.is_generic_parameter()
                && is_structural_throw_type(atomic)
                && atomic.extends_or_implements(codebase, b"Throwable")
            {
                block_context.possibly_thrown_generic_exceptions.insert(PossiblyThrownGenericException {
                    object_names: get_throw_type_object_names(codebase, atomic),
                    atomic_type: atomic.clone(),
                    span,
                });
            } else {
                for exception in atomic.get_all_object_names() {
                    block_context.possibly_thrown_exceptions.entry(exception).or_default().insert(span);
                }
            }
        }
    }
}

/// Checks if this is a backing store access: `$this->prop` inside a hook for that property.
fn is_backing_store_access(object_expr: &Expression, prop_name: Word, block_context: &BlockContext) -> bool {
    let is_this = matches!(object_expr, Expression::Variable(Variable::Direct(var)) if var.name == b"$this");

    is_this && block_context.scope.get_property_hook().is_some_and(|(hook_prop_name, _)| hook_prop_name == prop_name)
}

/// How a declared property resolved at a given call site: through its real declaration, or
/// through a magic `@property`/`@property-read`/`@property-write` annotation.
#[derive(Debug, Clone, Copy)]
pub(crate) enum DeclaredPropertyKind<'ctx> {
    /// A real declaration governs the access.  The annotation of the same name on the accessed
    /// class, when one exists, may refine the declared type (see [`DeclaredProperty::declared_type`]).
    Real { annotation: Option<(&'ctx ClassLikeMetadata, &'ctx PropertyMetadata)> },
    /// A magic annotation governs the access, which goes through `__get`/`__set`.
    Magic,
}

/// The declaration governing a property access, as resolved by [`resolve_declared_property`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct DeclaredProperty<'ctx> {
    pub class: &'ctx ClassLikeMetadata,
    /// The class holding the governing declaration: the real property's declaring class, or
    /// the class whose docblock carries the `@property*` tag.
    pub declaring_class: &'ctx ClassLikeMetadata,
    pub property: &'ctx PropertyMetadata,
    pub kind: DeclaredPropertyKind<'ctx>,
}

impl DeclaredProperty<'_> {
    pub(crate) fn is_magic(&self) -> bool {
        matches!(self.kind, DeclaredPropertyKind::Magic)
    }

    /// The type the governing declaration gives the property: for a real declaration whose
    /// annotation narrows the declared type (a wide inherited `public $db` narrowed by
    /// `@property` on a subclass), the annotation's type; otherwise the declared type, or
    /// `mixed` when untyped.  A conflicting (non-narrowing) annotation type is ignored.
    pub(crate) fn declared_type(&self, codebase: &CodebaseMetadata) -> TUnion {
        let (declared_type, from_docblock) = self.declared_type_impl(codebase, false);

        declared_type.into_owned().with_from_docblock(from_docblock)
    }

    /// [`Self::declared_type`] without cloning, and whether a docblock declared it.
    pub(crate) fn declared_type_borrowed(&self, codebase: &CodebaseMetadata) -> (Cow<'_, TUnion>, bool) {
        self.declared_type_impl(codebase, false)
    }

    /// The type the governing declaration accepts when writing to the property: the distinct
    /// `@property-write` type when the declaration splits read and write types, otherwise the
    /// same type [`Self::declared_type`] returns.
    pub(crate) fn declared_write_type(&self, codebase: &CodebaseMetadata) -> TUnion {
        self.declared_type_impl(codebase, true).0.into_owned()
    }

    /// [`Self::declared_write_type`] when `for_assignment`, otherwise [`Self::declared_type`].
    pub(crate) fn declared_type_for(&self, codebase: &CodebaseMetadata, for_assignment: bool) -> TUnion {
        self.declared_type_impl(codebase, for_assignment).0.into_owned()
    }

    fn declared_type_impl(&self, codebase: &CodebaseMetadata, for_write: bool) -> (Cow<'_, TUnion>, bool) {
        fn annotation_type_metadata(annotation: &PropertyMetadata, for_write: bool) -> Option<&TypeMetadata> {
            if for_write { annotation.get_write_type_metadata() } else { annotation.type_metadata.as_ref() }
        }

        if let DeclaredPropertyKind::Real { annotation: Some((tag_class, annotation)) } = self.kind
            && let Some(annotation_type) = annotation_type_metadata(annotation, for_write).map(|tm| &tm.type_union)
        {
            let narrows = match self.property.type_metadata.as_ref().map(|tm| &tm.type_union) {
                None => true,
                Some(real_type) => {
                    let localized_type;
                    let real_type = if real_type.has_template_types()
                        && let Some(extended_parameters) =
                            tag_class.template_extended_parameters.get(&self.declaring_class.name)
                    {
                        let parent = GenericParent::ClassLike(self.declaring_class.name);
                        let lower_bounds = extended_parameters
                            .iter()
                            .map(|(name, parameter)| (*name, HashMap::from_iter([(parent, parameter.clone())])))
                            .collect();

                        localized_type = inferred_type_replacer::replace(
                            real_type,
                            &TemplateResult::new(IndexMap::default(), lower_bounds),
                            codebase,
                        );

                        &localized_type
                    } else {
                        real_type
                    };

                    real_type.is_mixed() || union_comparator::is_contained(codebase, annotation_type, real_type)
                }
            };

            if narrows {
                return (Cow::Borrowed(annotation_type), true);
            }
        }

        let effective_metadata = if let Some(docblock_meta) = annotation_type_metadata(self.property, for_write)
            && docblock_meta.from_docblock
            && !docblock_meta.type_union.has_template_types()
            && !docblock_meta.type_union.is_generic_parameter()
            && !docblock_meta.type_union.types.iter().any(|t| {
                t.is_derived()
                    || t.is_conditional()
                    || matches!(t, TAtomic::Alias(_) | TAtomic::Reference(_) | TAtomic::GenericParameter(_))
            })
            && let Some(native_meta) = self.property.type_declaration_metadata.as_ref()
            && ((native_meta.type_union.has_object_type()
                && !docblock_meta.type_union.has_object_type()
                && !docblock_meta.type_union.has_mixed())
                || (native_meta.type_union.is_void() && !docblock_meta.type_union.is_void())
                || (native_meta.type_union.is_array()
                    && !docblock_meta.type_union.is_array()
                    && !docblock_meta.type_union.is_list()
                    && !docblock_meta.type_union.has_iterable()
                    && !docblock_meta.type_union.has_mixed()))
        {
            Some(native_meta)
        } else {
            annotation_type_metadata(self.property, for_write).or(self.property.type_declaration_metadata.as_ref())
        };

        match effective_metadata {
            Some(metadata) => (
                Cow::Borrowed(&metadata.type_union),
                metadata.from_docblock
                    && self
                        .property
                        .type_declaration_metadata
                        .as_ref()
                        .is_none_or(|native| native.type_union != metadata.type_union),
            ),
            None => (Cow::Owned(get_mixed()), false),
        }
    }
}

/// Resolves which declaration governs an access to `$obj->prop` (or `Class::$prop` with
/// `instance_access` false) on `class_metadata` from `scope`, mirroring PHP's runtime rule for
/// magic properties: a real property applies whenever the access can reach it — for instance
/// access, when it is non-static and visible at the call site; static properties and
/// annotations are irrelevant to static access.  Everywhere else `__get`/`__set` fire, so a
/// magic `@property*` annotation (documenting exactly that interface) applies when present.  A
/// real property that governs no access path still resolves as `Real` so the caller's
/// visibility check reports the inaccessible access.  Returns `None` when the name has neither
/// a real declaration nor an annotation.
pub(crate) fn resolve_declared_property<'ctx>(
    codebase: &'ctx CodebaseMetadata,
    class_metadata: &'ctx ClassLikeMetadata,
    prop_name: Word,
    instance_access: bool,
    scope: Option<Word>,
) -> Option<DeclaredProperty<'ctx>> {
    let annotation = if instance_access {
        class_metadata.magic_property_ids.get(&prop_name).copied().and_then(|tag_class| {
            let tag_metadata = if tag_class == class_metadata.name {
                class_metadata
            } else {
                codebase.get_class_like_by_name(tag_class)?
            };

            Some((tag_metadata, tag_metadata.magic_properties.get(&prop_name)?))
        })
    } else {
        None
    };

    let Some((declaring_metadata, real_property)) = class_metadata
        .declaring_property_ids
        .get(&prop_name)
        .copied()
        .and_then(|declaring_class| {
            let declaring_metadata = codebase.get_class_like_by_name(declaring_class)?;
            let real_property = declaring_metadata.properties.get(&prop_name)?;

            Some((declaring_metadata, real_property))
        })
        .or_else(|| {
            let scope_metadata = private_member_scope(codebase, class_metadata.name, scope)?;
            let real_property = scope_metadata.properties.get(&prop_name)?;

            real_property.read_visibility.is_private().then_some((scope_metadata, real_property))
        })
    else {
        return annotation.map(|(tag_metadata, annotation)| DeclaredProperty {
            class: class_metadata,
            declaring_class: tag_metadata,
            property: annotation,
            kind: DeclaredPropertyKind::Magic,
        });
    };

    // `->` never reaches a static property, whatever its visibility; otherwise the real
    // property governs exactly where it is visible.  Visibility here means the main (get)
    // visibility for writes as well: PHP calls `__set()` only for a property that is entirely
    // inaccessible in the current scope — writing to one that is readable but not writable
    // (asymmetric visibility, e.g. `public private(set)`) throws instead of falling through.
    let real_property_reachable = || {
        !real_property.flags.is_static()
            && is_visible_from_scope(codebase, real_property.read_visibility, declaring_metadata.name.as_bytes(), scope)
    };

    if let Some((tag_metadata, annotation)) = annotation
        && !real_property_reachable()
    {
        return Some(DeclaredProperty {
            class: class_metadata,
            declaring_class: tag_metadata,
            property: annotation,
            kind: DeclaredPropertyKind::Magic,
        });
    }

    Some(DeclaredProperty {
        class: class_metadata,
        declaring_class: declaring_metadata,
        property: real_property,
        kind: DeclaredPropertyKind::Real { annotation },
    })
}

fn is_documented_magic_property(
    codebase: &CodebaseMetadata,
    resolved_property: &ResolvedProperty,
    for_assignment: bool,
) -> bool {
    resolved_property
        .declaring_class_id
        .and_then(|class| codebase.get_class_like_by_name(class))
        .and_then(|class| class.magic_properties.get(&resolved_property.property_name))
        .is_some_and(
            |property| {
                if for_assignment { !property.flags.is_readonly() } else { !property.flags.is_writeonly() }
            },
        )
}

/// Resolves external access to a property of `class_metadata` where the accessing scope is not
/// a class scope but is certainly outside the class (mixins, intersection members,
/// `array_column()`): a real property governs when it is publicly visible, a magic
/// `@property*` annotation otherwise.  Returns `None` when neither reaches a declaration.
fn get_resolved_declared_property(
    codebase: &CodebaseMetadata,
    resolution: &DeclaredProperty<'_>,
    prop_name: Word,
    for_assignment: bool,
) -> ResolvedProperty {
    let property_metadata = resolution.property;

    ResolvedProperty {
        lookup_class: None,
        property_span: property_metadata.name_span.or(property_metadata.span),
        property_name: prop_name,
        declaring_class_id: Some(resolution.declaring_class.name),
        property_type: resolution.declared_type_for(codebase, for_assignment),
        is_magic: resolution.is_magic(),
        read_type: if for_assignment && resolution.is_magic() {
            Some(resolution.declared_type(codebase))
        } else {
            None
        },
    }
}

pub(crate) fn resolve_property_for_external_access<'ctx>(
    codebase: &'ctx CodebaseMetadata,
    class_metadata: &'ctx ClassLikeMetadata,
    prop_name: Word,
) -> Option<DeclaredProperty<'ctx>> {
    let resolution = resolve_declared_property(codebase, class_metadata, prop_name, true, None)?;

    match resolution.kind {
        DeclaredPropertyKind::Magic => Some(resolution),
        DeclaredPropertyKind::Real { .. } if resolution.property.read_visibility.is_public() => Some(resolution),
        DeclaredPropertyKind::Real { .. } => None,
    }
}

/// Finds a property in a class, gets its type, and handles template localization.
fn find_property_in_class<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    class_id: Word,
    prop_name: Word,
    selector: &'ast ClassLikeMemberSelector<'arena>,
    object_expr: &'ast Expression<'arena>,
    object: &TObject,
    access_span: Span,
    for_assignment: bool,
    result: &mut PropertyResolutionResult,
    has_magic_method: bool,
) -> Option<ResolvedProperty>
where
    A: Arena,
{
    let check_deprecation =
        !for_assignment || artifacts.get_expression_type(&object_expr.span().join(selector.span())).is_none();

    let Some(class_metadata) = context.codebase.get_class_like(class_id.as_bytes()) else {
        report_non_existent_class_like(context, object_expr.span(), class_id);
        result.encountered_mixed = true;

        return None;
    };

    let resolution = resolve_declared_property(
        context.codebase,
        class_metadata,
        prop_name,
        true, // `instance_access`
        block_context.scope.get_class_like_name(),
    )
    .filter(|resolution| {
        !has_magic_method
            || resolution.is_magic()
            || resolution.property.flags.is_static()
            || is_visible_from_scope(
                context.codebase,
                resolution.property.read_visibility,
                resolution.declaring_class.name.as_bytes(),
                block_context.scope.get_class_like_name(),
            )
    });

    // A real property of another member of the intersection answers before this class's `@property`.
    let resolution = match resolution {
        Some(magic) if magic.is_magic() => Some(
            object
                .get_intersection_types()
                .into_iter()
                .flatten()
                .filter_map(|atomic| match atomic {
                    TAtomic::Object(TObject::Named(TNamedObject { name, .. })) => {
                        context.codebase.get_class_like(name.as_bytes())
                    }
                    _ => None,
                })
                .find_map(|member_metadata| {
                    resolve_property_for_external_access(context.codebase, member_metadata, prop_name)
                        .filter(|member_resolution| !member_resolution.is_magic())
                })
                .unwrap_or(magic),
        ),
        resolution => resolution,
    };

    let hook = word(if for_assignment { b"set" } else { b"get" });
    let resolution = resolution.map(|resolution| {
        let lacks_hook =
            |property: &PropertyMetadata| !property.hooks.is_empty() && !property.hooks.contains_key(&hook);
        if !resolution.declaring_class.kind.is_interface() || !lacks_hook(resolution.property) {
            return resolution;
        }

        let members = object.get_intersection_types().into_iter().flatten().filter_map(|atomic| match atomic {
            TAtomic::Object(TObject::Named(TNamedObject { name, .. })) => Some(name),
            _ => None,
        });

        class_metadata
            .all_parent_interfaces
            .iter()
            .chain(members)
            .filter_map(|name| context.codebase.get_class_like(name.as_bytes()))
            .filter_map(|member| resolve_property_for_external_access(context.codebase, member, prop_name))
            .filter(|member_resolution| !member_resolution.is_magic() && !lacks_hook(member_resolution.property))
            .min_by_key(|member_resolution| member_resolution.declaring_class.name)
            .unwrap_or(resolution)
    });

    let Some(resolution) = resolution else {
        for required_class in class_metadata.require_extends.iter().chain(class_metadata.require_implements.iter()) {
            let Some(required_metadata) = context.codebase.get_class_like(required_class.as_bytes()) else {
                continue;
            };

            // `$this` here is an instance of the required class-like, so the call-site rule
            // applies there.  The required class also provides `__get`/`__set` at runtime,
            // which cannot be checked from here — hence `is_magic: false`.
            if let Some(required_resolution) = resolve_declared_property(
                context.codebase,
                required_metadata,
                prop_name,
                true, // `instance_access`
                block_context.scope.get_class_like_name(),
            ) {
                let prop_meta = required_resolution.property;

                if check_deprecation && !block_context.is_enclosing_scope_deprecated() {
                    report_deprecated_property(
                        context,
                        &block_context.scope,
                        required_resolution.declaring_class,
                        prop_meta,
                        selector.span(),
                    );
                }

                return Some(ResolvedProperty {
                    lookup_class: None,
                    property_span: prop_meta.name_span.or(prop_meta.span),
                    property_name: prop_name,
                    declaring_class_id: Some(required_resolution.declaring_class.name),
                    property_type: required_resolution.declared_type_for(context.codebase, for_assignment),
                    is_magic: false,
                    read_type: if for_assignment && required_resolution.is_magic() {
                        Some(required_resolution.declared_type(context.codebase))
                    } else {
                        None
                    },
                });
            }
        }

        // Check mixins.
        if !class_metadata.mixins.is_empty() {
            // Try to find property in mixin types
            if let Some(resolution) =
                find_property_in_mixins(context.codebase, class_metadata, object, &class_metadata.mixins, prop_name)
            {
                if check_deprecation && !block_context.is_enclosing_scope_deprecated() {
                    report_deprecated_property(
                        context,
                        &block_context.scope,
                        resolution.declaring_class,
                        resolution.property,
                        selector.span(),
                    );
                }

                let mut resolved =
                    get_resolved_declared_property(context.codebase, &resolution, prop_name, for_assignment);

                if let Some((mixin_metadata, type_parameters)) =
                    collect_mixin_types(context.codebase, class_metadata, object, &class_metadata.mixins)
                        .into_iter()
                        .find_map(|(mixin_name, mixin_object, _)| {
                            let mixin_metadata = context.codebase.get_class_like_by_name(mixin_name)?;
                            if !mixin_metadata.declaring_property_ids.contains_key(&prop_name) {
                                return None;
                            }

                            let TObject::Named(mixin_object) = mixin_object else {
                                return None;
                            };

                            Some((mixin_metadata, mixin_object.type_parameters?))
                        })
                {
                    resolved.property_type = localize_property_type(
                        context,
                        &resolved.property_type,
                        &type_parameters,
                        mixin_metadata,
                        resolution.declaring_class,
                    );
                    expander::expand_union(
                        context.codebase,
                        &mut resolved.property_type,
                        &TypeExpansionOptions {
                            static_class_type: StaticClassType::Object(object.clone()),
                            ..Default::default()
                        },
                    );
                }

                // For an annotation-governed mixin property, the caller reports a missing
                // `__get`/`__set` on the accessed class; the mixin-specific warnings below
                // cover real mixin properties only.
                if has_magic_method || resolved.is_magic {
                    return Some(resolved);
                }

                let magic_method_name = if for_assignment { "__set" } else { "__get" };
                if class_metadata.flags.is_final() {
                    report_non_existent_mixin_property(
                        context,
                        object_expr.span(),
                        selector.span(),
                        class_id,
                        prop_name,
                        resolved.declaring_class_id.unwrap_or(class_id),
                        magic_method_name,
                    );
                    result.has_invalid_path = true;
                } else {
                    report_possibly_non_existent_mixin_property(
                        context,
                        object_expr.span(),
                        selector.span(),
                        class_id,
                        prop_name,
                        resolved.declaring_class_id.unwrap_or(class_id),
                        magic_method_name,
                    );
                }

                return Some(resolved);
            }
        }

        if let TObject::Named(named_object) = object
            && let Some(resolved) = find_property_in_intersection_types(
                context,
                block_context,
                named_object,
                prop_name,
                for_assignment,
                access_span,
                selector.span(),
                check_deprecation && !block_context.is_enclosing_scope_deprecated(),
                result,
            )
        {
            return resolved;
        }

        if has_magic_method {
            let magic_method_id = |name: &[u8]| {
                context
                    .codebase
                    .get_declaring_method_identifier(&MethodIdentifier::new(class_id, ascii_lowercase_word(name)))
            };
            let magic_method = |name: &[u8]| context.codebase.get_method_by_id(&magic_method_id(name));

            let mut magic_type = if for_assignment {
                magic_method(b"__set")
                    .and_then(|method| method.parameters.get(1))
                    .and_then(|parameter| parameter.type_metadata.as_ref())
            } else {
                magic_method(b"__get").and_then(|method| method.return_type_metadata.as_ref())
            }
            .map(|type_metadata| type_metadata.type_union.clone())
            .filter(|magic_type| !magic_type.is_void())
            .unwrap_or_else(get_mixed);

            let is_typed_by_template = magic_type.has_template_types();
            if is_typed_by_template {
                let declaring_class = context.codebase.get_class_like(
                    magic_method_id(if for_assignment { b"__set" } else { b"__get" }).get_class_name().as_bytes(),
                );

                if let (TObject::Named(named_object), Some(declaring_class)) = (object, declaring_class) {
                    magic_type = localize_property_type(
                        context,
                        &magic_type,
                        named_object.get_type_parameters().unwrap_or_default(),
                        class_metadata,
                        declaring_class,
                    );
                }

                if magic_type.has_template_types() {
                    magic_type = get_mixed();
                }
            }

            expander::expand_union(
                context.codebase,
                &mut magic_type,
                &TypeExpansionOptions {
                    self_class: Some(class_id),
                    static_class_type: StaticClassType::Object(object.clone()),
                    ..Default::default()
                },
            );

            if magic_type.is_mixed() && !is_typed_by_template {
                report_non_documented_property(
                    context,
                    object_expr.span(),
                    selector.span(),
                    class_id,
                    prop_name,
                    for_assignment,
                );
            }

            if !for_assignment
                && block_context.flags.inside_isset()
                && (!block_context.flags.inside_coalesce() || magic_method(b"__isset").is_some())
            {
                magic_type = magic_type.as_nullable();
            }

            return Some(ResolvedProperty {
                lookup_class: None,
                property_span: None,
                property_name: prop_name,
                declaring_class_id: Some(class_id),
                property_type: magic_type,
                is_magic: true,
                // Undocumented access on a class with `__get`/`__set` (e.g. `stdClass` dynamic
                // properties): the type is unknown, so the written value stays memoizable.
                read_type: None,
            });
        }

        let prop_name_without_dollar = word(trim_start_byte(prop_name.as_bytes(), b'$'));
        if let TObject::Named(named_object) = object
            && has_proven_property(block_context, named_object, prop_name_without_dollar)
        {
            record_asserted_descendant_property_references(
                context,
                block_context,
                artifacts,
                named_object,
                prop_name,
                for_assignment,
            );

            return Some(ResolvedProperty {
                lookup_class: None,
                property_span: None,
                property_name: prop_name,
                declaring_class_id: None,
                property_type: get_mixed(),
                is_magic: false,
                read_type: None,
            });
        }

        if has_incomplete_hierarchy(context.codebase, object) {
            result.has_ambiguous_path = true;
            return None;
        }

        if let TObject::Named(named_object) = object
            && named_object.get_intersection_types().is_some_and(|types| {
                types.iter().any(|atomic| {
                    matches!(atomic, TAtomic::GenericParameter(parameter) if parameter.constraint.types.iter().any(|constraint| matches!(constraint, TAtomic::Object(TObject::Any) | TAtomic::Mixed(_))))
                })
            })
        {
            result.has_ambiguous_path = true;
            if !block_context.flags.inside_isset() {
                report_ambiguous_access(context, selector.span(), object_expr.span(), word("object"));
            }

            return None;
        }

        if class_metadata.flags.allows_dynamic_properties() {
            if !for_assignment && !block_context.flags.inside_isset() {
                report_possibly_non_existent_property(
                    context,
                    object.get_id(),
                    prop_name,
                    selector.span(),
                    object_expr.span(),
                );
            }

            return Some(ResolvedProperty {
                lookup_class: None,
                property_span: None,
                property_name: prop_name,
                declaring_class_id: None,
                property_type: get_mixed(),
                is_magic: false,
                read_type: None,
            });
        }

        result.has_invalid_path = true;

        if !class_metadata.flags.is_final() || class_metadata.kind.is_interface() || class_metadata.kind.is_trait() {
            result.has_possibly_defined_property = true;
        }

        match result.missing_isset_properties.as_mut() {
            Some(missing_properties) => missing_properties.push((class_id, prop_name)),
            // `isset()` checks whether a property a subclass may declare is there.
            None if !for_assignment && block_context.flags.inside_isset() && result.has_possibly_defined_property => {}
            None => {
                report_non_existent_property(context, class_id, prop_name, selector.span(), object_expr.span(), false)
            }
        }

        return None;
    };

    let DeclaredProperty { declaring_class: declaring_class_metadata, property: property_metadata, .. } = resolution;
    let declaring_class_id = declaring_class_metadata.name;

    if check_deprecation && !block_context.is_enclosing_scope_deprecated() {
        report_deprecated_property(
            context,
            &block_context.scope,
            declaring_class_metadata,
            property_metadata,
            selector.span(),
        );
    }

    let property_display_name = format!("{}::{}", declaring_class_metadata.original_name, prop_name);
    crate::utils::availability::check_property_availability(
        context,
        property_metadata,
        &property_display_name,
        selector.span(),
    );

    // For assignment, use set hook parameter type when not accessing backing store directly
    let mut used_set_hook_param = false;
    let mut property_type = if for_assignment {
        if let Some(set_hook) = property_metadata.hooks.get(&word(b"set"))
            && let Some(param) = &set_hook.parameter
            && let Some(param_type) = param.get_type_metadata()
            && !is_backing_store_access(object_expr, prop_name, block_context)
        {
            used_set_hook_param = true;
            param_type.type_union.clone()
        } else {
            resolution.declared_write_type(context.codebase)
        }
    } else {
        resolution.declared_type(context.codebase)
    };

    // When writes diverge from reads — a magic property or a hook with a `set` parameter — the
    // type a read produces regardless of the written value. It is resolved (below) alongside
    // `property_type` so a generic or `self` read type is expanded and localized before it clamps
    // the memoized write value in `property_assignment`.
    let mut read_type = (for_assignment && (resolution.is_magic() || used_set_hook_param))
        .then(|| resolution.declared_type(context.codebase));

    let trait_user = get_trait_user(context.codebase, class_id, declaring_class_metadata);

    let trait_user_parent = trait_user
        .and_then(|trait_user| context.codebase.get_class_like(trait_user.as_bytes()))
        .and_then(|trait_user| trait_user.direct_parent_class)
        .and_then(|parent| context.codebase.get_class_like_by_name(parent))
        .map(|parent| parent.original_name);

    let expand_and_localize = |ty: &mut TUnion| {
        if let Some(trait_user) = trait_user {
            for atomic in ty.types.to_mut() {
                if let TAtomic::Object(TObject::Named(named_object)) = atomic {
                    if named_object.name.as_bytes().eq_ignore_ascii_case(declaring_class_metadata.name.as_bytes()) {
                        named_object.name = trait_user;
                    } else if let Some(trait_user_parent) = trait_user_parent
                        && named_object.name.as_bytes().eq_ignore_ascii_case(b"parent")
                    {
                        named_object.name = trait_user_parent;
                    }
                }
            }
        }

        let options = TypeExpansionOptions {
            self_class: Some(declaring_class_id),
            static_class_type: StaticClassType::Object(object.clone()),
            ..Default::default()
        };

        let TObject::Named(named_object) = object else {
            expander::expand_union(context.codebase, ty, &options);
            return;
        };

        if declaring_class_metadata.template_types.is_empty() {
            expander::expand_union(context.codebase, ty, &options);
            return;
        }

        expander::expand_union(
            context.codebase,
            ty,
            &TypeExpansionOptions { preserve_template_conditionals: true, ..options.clone() },
        );

        *ty = localize_property_type(
            context,
            ty,
            named_object.get_type_parameters().unwrap_or_default(),
            if class_id.as_bytes().eq_ignore_ascii_case(declaring_class_id.as_bytes()) {
                declaring_class_metadata
            } else {
                context.codebase.get_class_like(class_id.as_bytes()).unwrap_or(declaring_class_metadata)
            },
            declaring_class_metadata,
        );

        if ty.any_child_node(|node| matches!(node, TypeRef::Atomic(TAtomic::Conditional(_)))) {
            expander::expand_union(context.codebase, ty, &options);
        }
    };

    expand_and_localize(&mut property_type);
    if let Some(read_type) = read_type.as_mut() {
        expand_and_localize(read_type);
    }

    if !for_assignment
        && (resolution.is_magic()
            || (property_metadata.type_declaration_metadata.is_some()
                && !property_metadata.flags.has_default()
                && !property_metadata.flags.is_promoted_property()
                && (!property_metadata.flags.is_virtual_property() || declaring_class_metadata.kind.is_interface())))
    {
        property_type.set_possibly_undefined(true, None);
    }

    let is_visible = if for_assignment {
        check_resolved_property_write_visibility(
            context,
            block_context,
            &resolution,
            access_span,
            Some(selector.span()),
        )
    } else if block_context.flags.inside_isset()
        && !resolution.is_magic()
        && !is_resolved_property_visible(context.codebase, block_context, &resolution)
    {
        property_type = if class_metadata.flags.is_final() { get_null() } else { property_type.as_nullable() };
        read_type = None;
        result.has_hidden_property = true;

        true
    } else {
        check_resolved_property_read_visibility(context, block_context, &resolution, access_span, Some(selector.span()))
    };

    if !is_visible {
        result.has_error_path = true;

        return None;
    }

    Some(ResolvedProperty {
        lookup_class: None,
        property_span: property_metadata.name_span.or(property_metadata.span),
        property_name: prop_name,
        declaring_class_id: Some(declaring_class_id),
        property_type,
        is_magic: resolution.is_magic(),
        read_type,
    })
}

pub(crate) fn report_deprecated_property<A>(
    context: &mut Context<'_, '_, A>,
    scope: &ScopeContext<'_>,
    class_metadata: &ClassLikeMetadata,
    property_metadata: &PropertyMetadata,
    span: Span,
) where
    A: Arena,
{
    if !property_metadata.flags.is_deprecated()
        || scope.get_property_hook().is_some_and(|(hooked_property, _)| hooked_property == property_metadata.name.0)
            && scope.get_class_like_name().is_some_and(|class_name| class_name == class_metadata.name)
    {
        return;
    }

    let name = format!("{}::{}", class_metadata.original_name, property_metadata.name.0);
    context.collector.report_with_code(
        IssueCode::DeprecatedProperty,
        Issue::warning(format!("Use of deprecated property `{name}`."))
            .with_annotation(Annotation::primary(span).with_message("This property is deprecated"))
            .with_help(format!("Check the documentation for `{name}` for a replacement.")),
    );
}

/// Records references to child properties that can satisfy a `property_exists()` assertion.
fn record_asserted_descendant_property_references<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    object: &TNamedObject,
    property_name: Word,
    for_assignment: bool,
) where
    A: Arena,
{
    let property_name_without_dollar = word(trim_start_byte(property_name.as_bytes(), b'$'));
    if !has_proven_property(block_context, object, property_name_without_dollar) {
        return;
    }

    let mut declaring_classes = Vec::new();
    for descendant in context.codebase.get_all_descendants(object.name.as_bytes()) {
        let Some(declaring_class) =
            context.codebase.get_declaring_property_class(descendant.as_bytes(), property_name.as_bytes())
        else {
            continue;
        };

        if declaring_classes.contains(&declaring_class) {
            continue;
        }

        let Some(declaring_metadata) = context.codebase.get_class_like(declaring_class.as_bytes()) else {
            continue;
        };
        let Some(property_metadata) = declaring_metadata.properties.get(&property_name) else {
            continue;
        };

        if !is_asserted_descendant_property_accessible(
            context,
            block_context,
            declaring_metadata,
            property_metadata,
            for_assignment,
        ) {
            continue;
        }

        declaring_classes.push(declaring_class);
    }

    for declaring_class in declaring_classes {
        if for_assignment {
            artifacts.symbol_references.add_reference_for_property_write(
                &block_context.scope,
                declaring_class,
                property_name,
            );
        } else {
            artifacts.symbol_references.add_reference_for_property_read(
                &block_context.scope,
                declaring_class,
                property_name,
            );
        }
    }
}

/// Checks whether an asserted child property can be reached by the current instance access.
fn is_asserted_descendant_property_accessible<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    declaring_class: &ClassLikeMetadata,
    property: &PropertyMetadata,
    for_assignment: bool,
) -> bool
where
    A: Arena,
{
    if property.flags.is_static() {
        return false;
    }

    if for_assignment {
        if property.flags.is_virtual_property()
            && property.hooks.contains_key(&word(b"get"))
            && !property.hooks.contains_key(&word(b"set"))
        {
            return false;
        }

        let visibility = effective_write_visibility(property, property.flags, context.settings.version);

        return is_visible_from_scope(
            context.codebase,
            visibility,
            declaring_class.name.as_bytes(),
            block_context.scope.get_class_like_name(),
        );
    }

    if property.flags.is_virtual_property()
        && property.hooks.contains_key(&word(b"set"))
        && !property.hooks.contains_key(&word(b"get"))
    {
        return false;
    }

    is_visible_from_scope(
        context.codebase,
        property.read_visibility,
        declaring_class.name.as_bytes(),
        block_context.scope.get_class_like_name(),
    )
}

/// The class that uses `trait_metadata` for `class_id`: the class itself, or the nearest parent that uses it.
pub(crate) fn get_trait_user(
    codebase: &CodebaseMetadata,
    class_id: Word,
    trait_metadata: &ClassLikeMetadata,
) -> Option<Word> {
    if !trait_metadata.kind.is_trait() {
        return None;
    }

    let mut candidate = codebase.get_class_like(class_id.as_bytes());
    while let Some(candidate_metadata) = candidate {
        if candidate_metadata.direct_trait_names().any(|name| name == trait_metadata.name) {
            return Some(candidate_metadata.original_name);
        }

        candidate = candidate_metadata.direct_parent_class.and_then(|parent| codebase.get_class_like_by_name(parent));
    }

    None
}

pub fn localize_property_type<A>(
    context: &Context<'_, '_, A>,
    class_property_type: &TUnion,
    object_type_parameters: &[TUnion],
    property_class_metadata: &ClassLikeMetadata,
    property_declaring_class_metadata: &ClassLikeMetadata,
) -> TUnion
where
    A: Arena,
{
    let mut template_types = get_template_types_for_class_member(
        context,
        Some(property_declaring_class_metadata),
        Some(property_declaring_class_metadata.name),
        Some(property_class_metadata),
        &property_class_metadata.template_types,
        &IndexMap::default(),
    );

    update_template_types(
        context,
        &mut template_types,
        property_class_metadata,
        object_type_parameters,
        property_declaring_class_metadata,
    );

    let mut property_type = inferred_type_replacer::replace(
        class_property_type,
        &TemplateResult::new(IndexMap::default(), template_types),
        context.codebase,
    );
    resolve_unbound_generic_parameters(
        context.codebase,
        property_class_metadata,
        Some(object_type_parameters),
        &mut property_type,
    );

    property_type
}

fn update_template_types<A>(
    context: &Context<'_, '_, A>,
    template_types: &mut HashMap<Word, HashMap<GenericParent, TUnion>>,
    property_class_metadata: &ClassLikeMetadata,
    lhs_type_params: &[TUnion],
    property_declaring_class_metadata: &ClassLikeMetadata,
) where
    A: Arena,
{
    if !template_types.is_empty() && !property_class_metadata.template_types.is_empty() {
        for (param_offset, lhs_param_type) in lhs_type_params.iter().enumerate() {
            let mut i = -1;

            for (calling_param_name, _) in &property_class_metadata.template_types {
                i += 1;

                if i == (param_offset as i32) {
                    template_types.entry(*calling_param_name).or_default().insert(
                        GenericParent::ClassLike(property_class_metadata.name),
                        {
                            let mut lhs_param_type = lhs_param_type.clone();

                            expander::expand_union(
                                context.codebase,
                                &mut lhs_param_type,
                                &TypeExpansionOptions::default(),
                            );

                            lhs_param_type
                        },
                    );
                    break;
                }
            }
        }
    }

    let Some(extended_parameters) =
        property_class_metadata.template_extended_parameters.get(&property_declaring_class_metadata.name)
    else {
        return;
    };

    let own_parameters: HashMap<Word, HashMap<GenericParent, TUnion>> = property_class_metadata
        .template_types
        .iter()
        .zip(lhs_type_params)
        .map(|((name, _), parameter)| {
            (*name, HashMap::from_iter([(GenericParent::ClassLike(property_class_metadata.name), parameter.clone())]))
        })
        .collect();

    if own_parameters.is_empty() {
        return;
    }

    let own_parameters = TemplateResult::new(IndexMap::default(), own_parameters);
    for (type_name, v) in template_types.iter_mut() {
        if let Some(mapped_type) = extended_parameters.get(type_name)
            && mapped_type.has_template_types()
        {
            v.insert(
                GenericParent::ClassLike(property_declaring_class_metadata.name),
                inferred_type_replacer::replace(mapped_type, &own_parameters, context.codebase),
            );
        }
    }
}

/// Reports an error for a property access on a `null` or `void` value.
fn report_access_on_null<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    object_span: Span,
    operator_span: Span,
    is_always_null: bool,
    from_void: bool,
) where
    A: Arena,
{
    match (from_void, is_always_null) {
        (true, true) => {
            context.collector.report_with_code(
                IssueCode::NullPropertyAccess,
                Issue::error("Attempting to access a property on an expression of type `void`.")
                    .with_annotation(
                        Annotation::primary(object_span)
                            .with_message("This expression has type `void`, which is treated as `null` at runtime"),
                    )
                    .with_note("Expressions of type `void` do not produce a value. Accessing a property on this will always result in `null` and raise a warning.")
                    .with_help("This access should be removed. Check the origin of this expression to understand why it results in `void`."),
            );
        }
        (true, false) => {
            context.collector.report_with_code(
                IssueCode::PossiblyNullPropertyAccess,
                Issue::error("Attempting to access a property on an expression that can be `void`.")
                    .with_annotation(
                        Annotation::primary(object_span).with_message("This expression's type includes `void`"),
                    )
                    .with_note("If this expression resolves to `void` at runtime, accessing a property will result in `null` and raise a warning.")
                    .with_note("The `void` type often originates from a function or a method that does not return a value.")
                    .with_help("You must guard this access. Check if the value is an object before accessing the property."),
            );
        }
        (false, true) => {
            context.collector.report_with_code(
                IssueCode::NullPropertyAccess,
                Issue::error("Attempting to access a property on an expression that is always `null`.")
                    .with_annotation(
                        Annotation::primary(object_span)
                            .with_message("This expression is always `null` here"),
                    )
                    .with_note("In PHP, this will raise a warning and the expression will evaluate to `null`.")
                    .with_help("This code path appears to be an error. You should either ensure this expression can be a valid object or remove the property access entirely."),
            );
        }
        (false, false) => {
            if !block_context.flags.inside_isset() {
                if block_context.flags.inside_assignment() {
                    context.collector.report_with_code(
                        IssueCode::PossiblyNullPropertyAccess,
                        Issue::error("Attempting to access a property on a possibly `null` value.")
                            .with_annotation(
                                Annotation::primary(object_span)
                                    .with_message("This expression can be `null` here"),
                            )
                            .with_note("If this expression is `null` at runtime, PHP will raise a warning and the property access will result in `null`.")
                            .with_help("Add a check to ensure the value is not `null` (e.g., `if ($obj !== null)`).")
                    );
                } else {
                    context.collector.report_with_code(
                        IssueCode::PossiblyNullPropertyAccess,
                        Issue::error("Attempting to access a property on a possibly `null` value.")
                            .with_annotation(
                                Annotation::primary(object_span)
                                    .with_message("This expression can be `null` here"),
                            )
                            .with_note("If this expression is `null` at runtime, PHP will raise a warning and the property access will result in `null`.")
                            .with_help("Use the nullsafe operator (`?->`) to safely access the property, or add a check to ensure the value is not `null` (e.g., `if ($obj !== null)`).")
                            .with_edit(operator_span.file_id, TextEdit::replace(operator_span, "?->")),
                    );
                }
            }
        }
    }
}

pub(crate) fn report_redundant_nullsafe<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    operator_span: Span,
    object_expr: &Expression<'arena>,
    object_type: &TUnion,
    is_method_call: bool,
) where
    A: Arena,
{
    let object_type_str = object_type.get_id();

    let help = if is_method_call {
        "Consider using the direct method call operator (`->`) for clarity."
    } else {
        "Consider using the direct property access operator (`->`) for clarity."
    };

    context.collector.propose_with_code(
        IssueCode::RedundantNullsafeOperator,
        Issue::help("Redundant nullsafe operator (`?->`) used on an expression that is never `null`.")
            .with_annotation(
                Annotation::primary(operator_span).with_message("Nullsafe operator `?->` is unnecessary here"),
            )
            .with_annotation(
                Annotation::secondary(object_expr.span())
                    .with_message(format!("This expression (type `{object_type_str}`) is never `null`")),
            )
            .with_note("The nullsafe operator (`?->`) short-circuits the access if the object is `null`. Since this expression is guaranteed not to be `null`, this check is unnecessary.")
            .with_help(help),
        |edits| {
            edits.push(TextEdit::replace(operator_span.to_range(), "->"));
        },
    );
}

fn report_access_on_non_object<A>(
    context: &mut Context<'_, '_, A>,
    object_type: &TUnion,
    atomic_type: &TAtomic,
    selector: &ClassLikeMemberSelector,
    object_span: Span,
) where
    A: Arena,
{
    let type_str = atomic_type.get_id();
    let object_type_str = object_type.get_id();
    let target = if type_str == object_type_str {
        format!("a non-object type (`{type_str}`)")
    } else {
        format!("type `{object_type_str}`, which can be `{type_str}`")
    };

    let issue_msg = match selector {
        ClassLikeMemberSelector::Identifier(id) => {
            format!("Attempting to access property `${}` on {target}.", BytesDisplay(id.value))
        }
        _ => format!("Attempting to access a property on {target}."),
    };

    context.collector.report_with_code(
        if atomic_type.is_mixed() { IssueCode::MixedPropertyAccess } else { IssueCode::InvalidPropertyAccess },
        Issue::error(issue_msg)
            .with_annotation(Annotation::primary(selector.span()).with_message("Cannot access property here"))
            .with_annotation(
                Annotation::secondary(object_span)
                    .with_message(format!("This expression has type `{object_type_str}`")),
            ),
    );
}

fn report_ambiguous_access<A>(
    context: &mut Context<'_, '_, A>,
    selector_span: Span,
    object_span: Span,
    object_type: Word,
) where
    A: Arena,
{
    context.collector.report_with_code(
        IssueCode::AmbiguousObjectPropertyAccess,
        Issue::warning(format!("Cannot statically verify property access on a generic `{object_type}` type."))
            .with_annotation(Annotation::primary(selector_span).with_message("Accessing property here"))
            .with_annotation(
                Annotation::secondary(object_span).with_message(format!("This expression has type `{object_type}`")),
            )
            .with_help("Provide a more specific type hint for the object (e.g., `MyClass`) for robust analysis."),
    );
}

fn report_possibly_non_existent_property<A>(
    context: &mut Context<'_, '_, A>,
    object_id: Word,
    prop_name: Word,
    selector_span: Span,
    object_span: Span,
) where
    A: Arena,
{
    context.collector.report_with_code(
        IssueCode::PossiblyNonExistentProperty,
        Issue::error(format!("Property `{prop_name}` might not exist on object `{object_id}`."))
            .with_annotation(Annotation::primary(selector_span).with_message("Property might not exist here"))
            .with_annotation(Annotation::secondary(object_span).with_message(format!("On instance of `{object_id}`")))
            .with_note(
                "If this property does not exist at runtime, PHP will raise a warning and the expression will evaluate to `null`.",
            )
            .with_help(
                "To avoid this, ensure the property is defined on the object or check for its existence before accessing it.",
            ),
    );
}

fn report_non_existent_property<A>(
    context: &mut Context<'_, '_, A>,
    classname: Word,
    prop_name: Word,
    selector_span: Span,
    object_span: Span,
    is_sealed_object: bool, // `true` if we are accessing undefined prop on `object{foo: string}` type, not an actual class
) where
    A: Arena,
{
    let class_kind_str = context.codebase.get_class_like(classname.as_bytes()).map_or("class", |m| m.kind.as_str());
    let classname = display_class_like_name(context, classname);

    context.collector.report_with_code(
        IssueCode::NonExistentProperty,
        Issue::error(if is_sealed_object {
            format!("Property `{prop_name}` does not exist on sealed object type `{classname}`.")
        } else {
            format!("Property `{prop_name}` does not exist on {class_kind_str} `{classname}`.")
        })
        .with_annotation(Annotation::primary(selector_span).with_message("Property not found here"))
        .with_annotation(Annotation::secondary(object_span).with_message(format!("On instance of `{classname}`")))
        .with_note(if is_sealed_object {
            format!("The type `{classname}` is a sealed object type and does not define the property `{prop_name}`.")
        } else {
            format!("The {class_kind_str} `{classname}` does not define the property `{prop_name}`.")
        })
        .with_help("Define the property in the class or check for its existence before accessing it."),
    );
}

pub(super) fn report_non_documented_property<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
    selector_span: Span,
    classname: Word,
    property_name: Word,
    for_assignment: bool,
) where
    A: Arena,
{
    if context
        .codebase
        .get_class_like(classname.as_bytes())
        .is_some_and(|class| class.flags.allows_dynamic_properties())
    {
        return;
    }

    let magic_method = if for_assignment { "__set" } else { "__get" };
    let access_type = if for_assignment { "write to" } else { "read from" };
    let classname = display_class_like_name(context, classname);

    context.collector.report_with_code(
        IssueCode::NonDocumentedProperty,
        Issue::warning(format!("Ambiguous property access: {property_name} on class `{classname}`."))
        .with_annotation(
            Annotation::primary(selector_span).with_message("This property is not explicitly defined"),
        )
        .with_annotation(
            Annotation::secondary(obj_span).with_message(format!("On an object of type `{classname}`")),
        )
        .with_note(
            format!("While this {access_type} might be handled by `{magic_method}()`, Mago cannot determine its type without a corresponding `@property` docblock tag."),
        )
        .with_help(format!(
            "To enable type checking, add a `@property`, `@property-read`, or `@property-write` tag to the docblock of the `{classname}` class. For example: `/** @property string {property_name} */`",
        )),
    );
}

/// Reports a warning when a property is found in a mixin but the target class lacks __get/__set.
/// This is a warning because a subclass might implement __get/__set.
fn report_possibly_non_existent_mixin_property<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
    selector_span: Span,
    classname: Word,
    prop_name: Word,
    mixin_classname: Word,
    magic_method_name: &str,
) where
    A: Arena,
{
    let mixin_classname = display_class_like_name(context, mixin_classname);
    let classname = display_class_like_name(context, classname);
    context.collector.report_with_code(
        IssueCode::PossiblyNonExistentProperty,
        Issue::warning(format!(
            "Property `{prop_name}` might not exist on type `{classname}` at runtime."
        ))
        .with_annotation(
            Annotation::primary(selector_span).with_message("Property might not exist"),
        )
        .with_annotation(
            Annotation::secondary(obj_span).with_message(format!("On an instance of `{classname}`")),
        )
        .with_note(format!(
            "The property `{prop_name}` is defined in mixin class `{mixin_classname}`, but `{classname}` does not have a `{magic_method_name}` method to forward the access."
        ))
        .with_note(
            "A subclass of this class could implement the magic method to handle this, so the access might succeed at runtime."
        )
        .with_help(format!(
            "Add a `{magic_method_name}` method to `{classname}`, or make `{classname}` final if this should be an error."
        )),
    );
}

fn report_non_existent_mixin_property<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
    selector_span: Span,
    classname: Word,
    prop_name: Word,
    mixin_classname: Word,
    magic_method_name: &str,
) where
    A: Arena,
{
    let mixin_classname = display_class_like_name(context, mixin_classname);
    let classname = display_class_like_name(context, classname);
    context.collector.report_with_code(
        IssueCode::NonExistentProperty,
        Issue::error(format!(
            "Property `{prop_name}` does not exist on final type `{classname}`."
        ))
        .with_annotation(
            Annotation::primary(selector_span).with_message("Property does not exist"),
        )
        .with_annotation(
            Annotation::secondary(obj_span).with_message(format!("On an instance of final class `{classname}`")),
        )
        .with_note(format!(
            "The property `{prop_name}` is defined in mixin class `{mixin_classname}`, but `{classname}` is final and does not have a `{magic_method_name}` method to forward the access."
        ))
        .with_help(format!(
            "Add a `{magic_method_name}` method to `{classname}` to handle mixin property accesses."
        )),
    );
}

pub(super) fn report_magic_property_without_get_set_method<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
    selector_span: Span,
    classname: Word,
    property_name: Word,
    for_assignment: bool,
) where
    A: Arena,
{
    let class_metadata = context.codebase.get_class_like_by_name(classname);
    if class_metadata.is_some_and(|class_metadata| {
        class_metadata.kind.is_interface()
            || (class_metadata.kind.is_class()
                && !class_metadata.flags.is_readonly()
                && class_metadata.flags.allows_dynamic_properties()
                && !class_metadata.declaring_property_ids.contains_key(&property_name))
    }) {
        return;
    }

    let magic_method_name = if for_assignment { "__set" } else { "__get" };
    let access_type = if for_assignment { "write to" } else { "read from" };
    let classname = display_class_like_name(context, classname);

    context.collector.report_with_code(
        IssueCode::MissingMagicMethod,
        Issue::error(format!(
            "Access to documented magic property `{property_name}` on a class that cannot handle it.",
        ))
        .with_annotation(
            Annotation::primary(selector_span)
                .with_message("This magic property is documented but cannot be accessed"),
        )
        .with_annotation(
            Annotation::secondary(obj_span).with_message(format!("Class `{classname}` is missing the `{magic_method_name}` method")),
        )
        .with_note(
            format!("The class `{classname}` has a `@property` tag for `{property_name}` but is missing a `{magic_method_name}` method to handle the {access_type}. This will cause a fatal `Error` at runtime.")
        )
        .with_help(
            format!("Add a `public function {magic_method_name}()` to the `{classname}` class to handle magic property access.")
        ),
    );
}

fn has_proven_property(block_context: &BlockContext<'_>, object: &TNamedObject, property_name: Word) -> bool {
    type_has_property_assertion(object.get_intersection_types(), property_name)
        || (object.is_static && is_static_property_proven(block_context, property_name))
}

fn type_has_property_assertion(intersection_types: Option<&[TAtomic]>, property_name: Word) -> bool {
    intersection_types.is_some_and(|types| {
        types.iter().any(|atomic| match atomic {
            TAtomic::Object(TObject::HasProperty(has_property)) => {
                has_property.has_property(property_name)
                    || type_has_property_assertion(has_property.intersection_types.as_deref(), property_name)
            }
            TAtomic::Object(TObject::HasMethod(has_method)) => {
                type_has_property_assertion(has_method.intersection_types.as_deref(), property_name)
            }
            _ => false,
        })
    })
}

/// Searches for a property in mixin types.
/// Returns the declaration if the property exists in a mixin.
/// When the mixin type is a generic parameter (e.g., `@mixin T`), tries to resolve it
/// using the outer_object's type_parameters.
pub(crate) fn find_property_in_mixins<'ctx>(
    codebase: &'ctx CodebaseMetadata,
    class_metadata: &ClassLikeMetadata,
    outer_object: &TObject,
    mixins: &[TypeMetadata],
    prop_name: Word,
) -> Option<DeclaredProperty<'ctx>> {
    for mixin_type in mixins {
        for mixin_atomic in mixin_type.type_union.types.as_ref() {
            match mixin_atomic {
                TAtomic::Object(TObject::Named(named)) => {
                    if let Some(result) = find_property_in_single_mixin(codebase, named.name, prop_name) {
                        return Some(result);
                    }
                }
                TAtomic::Object(TObject::Enum(enum_type)) => {
                    if let Some(result) = find_property_in_single_mixin(codebase, enum_type.name, prop_name) {
                        return Some(result);
                    }
                }
                TAtomic::GenericParameter(TGenericParameter {
                    parameter_name, constraint, defining_entity, ..
                }) => {
                    let mut resolved = false;

                    if let TObject::Named(named_object) = outer_object
                        && let Some(type_params) = named_object.get_type_parameters()
                        && let GenericParent::ClassLike(defining_class) = defining_entity
                        && named_object.name.as_bytes().eq_ignore_ascii_case(defining_class.as_bytes())
                        && let Some(index) = class_metadata.get_template_index_for_name(*parameter_name)
                        && let Some(concrete_type) = type_params.get(index)
                    {
                        for atomic in concrete_type.types.as_ref() {
                            let class_name = match atomic {
                                TAtomic::Object(TObject::Named(named)) => named.name,
                                TAtomic::Object(TObject::Enum(enum_type)) => enum_type.name,
                                _ => continue,
                            };

                            if let Some(result) = find_property_in_single_mixin(codebase, class_name, prop_name) {
                                return Some(result);
                            }
                            resolved = true;
                        }
                    }

                    // Fallback to constraint if we couldn't resolve
                    if !resolved {
                        for constraint_atomic in constraint.types.as_ref() {
                            let constraint_class_name = match constraint_atomic {
                                TAtomic::Object(TObject::Named(named)) => named.name,
                                TAtomic::Object(TObject::Enum(enum_type)) => enum_type.name,
                                _ => continue,
                            };

                            if let Some(result) =
                                find_property_in_single_mixin(codebase, constraint_class_name, prop_name)
                            {
                                return Some(result);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    None
}

/// Searches for a property in a single mixin class.
fn find_property_in_single_mixin(
    codebase: &CodebaseMetadata,
    mixin_class_name: Word,
    prop_name: Word,
) -> Option<DeclaredProperty<'_>> {
    let mixin_metadata = codebase.get_class_like(mixin_class_name.as_bytes())?;
    // Mixin access is always external, so a non-public real property defers to a magic
    // `@property*` annotation when the mixin class documents one. A static or set-only property is
    // not an instance property the host can read, so the host's `__get()` answers for it.
    resolve_property_for_external_access(codebase, mixin_metadata, prop_name).filter(|resolution| {
        !matches!(resolution.kind, DeclaredPropertyKind::Real { .. })
            || !(resolution.property.flags.is_static()
                || (resolution.property.flags.is_virtual_property()
                    && !resolution.property.hooks.contains_key(&word("get"))))
    })
}

/// Searches for a property in intersection types of a named object.
/// For example, if the type is `Foo&Baz`, this will look for the property on `Baz`.
fn find_property_in_intersection_types<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    named_object: &TNamedObject,
    prop_name: Word,
    for_assignment: bool,
    access_span: Span,
    selector_span: Span,
    check_deprecation: bool,
    result: &mut PropertyResolutionResult,
) -> Option<Option<ResolvedProperty>>
where
    A: Arena,
{
    let intersection_types = named_object.get_intersection_types()?;

    for atomic in intersection_types {
        match atomic {
            TAtomic::Object(part @ (TObject::Named(TNamedObject { name, .. }) | TObject::Enum(TEnum { name, .. }))) => {
                let Some(class_metadata) = context.codebase.get_class_like(name.as_bytes()) else {
                    continue;
                };

                // Intersection-member access is external, so a non-public real property defers
                // to a magic `@property*` annotation when one is documented, unless a trait whose
                // `$this` is narrowed to the member reaches its protected properties.
                let Some(resolution) =
                    resolve_property_for_external_access(context.codebase, class_metadata, prop_name).or_else(|| {
                        resolve_declared_property(
                            context.codebase,
                            class_metadata,
                            prop_name,
                            true, // `instance_access`
                            block_context.scope.get_class_like_name(),
                        )
                        .filter(|resolution| {
                            !resolution.is_magic()
                                && is_reached_through_narrowed_this(
                                    context.codebase,
                                    block_context,
                                    resolution.property.read_visibility,
                                    resolution.declaring_class.name.as_bytes(),
                                )
                        })
                    })
                else {
                    continue;
                };

                if check_deprecation {
                    report_deprecated_property(
                        context,
                        &block_context.scope,
                        resolution.declaring_class,
                        resolution.property,
                        selector_span,
                    );
                }

                let is_visible = if for_assignment {
                    check_resolved_property_write_visibility(
                        context,
                        block_context,
                        &resolution,
                        access_span,
                        Some(selector_span),
                    )
                } else {
                    check_resolved_property_read_visibility(
                        context,
                        block_context,
                        &resolution,
                        access_span,
                        Some(selector_span),
                    )
                };

                if !is_visible {
                    result.has_error_path = true;

                    return Some(None);
                }

                let mut resolved =
                    get_resolved_declared_property(context.codebase, &resolution, prop_name, for_assignment);
                if !resolution.declaring_class.template_types.is_empty() {
                    resolved.property_type = localize_property_type(
                        context,
                        &resolved.property_type,
                        part.get_type_parameters().unwrap_or_default(),
                        class_metadata,
                        resolution.declaring_class,
                    );
                }

                return Some(Some(resolved));
            }
            TAtomic::Object(TObject::WithProperties(shaped)) => {
                let key = mago_word::word(trim_start_byte(prop_name.as_bytes(), b'$'));

                if let Some((_optional, property_type)) = shaped.known_properties.get(&key) {
                    return Some(Some(ResolvedProperty {
                        lookup_class: None,
                        property_span: None,
                        property_name: prop_name,
                        declaring_class_id: None,
                        property_type: property_type.clone(),
                        is_magic: false,
                        read_type: None,
                    }));
                }
            }
            _ => {}
        }
    }

    None
}
