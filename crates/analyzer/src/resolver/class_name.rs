use mago_allocator::Arena;
use mago_word::Word;
use mago_word::word;

use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::r#enum::TEnum;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeStringKind;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Access;
use mago_syntax::cst::Call;
use mago_syntax::cst::ClassConstantAccess;
use mago_syntax::cst::ClassLikeConstantSelector;
use mago_syntax::cst::Expression;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::resolver::function::is_builtin_function_call;
use crate::utils::expression::expression_is_nullsafe;
use crate::utils::names::display_class_like_name;

/// Describes the origin and nature of a class name resolution.
///
/// This enum provides a clear, type-safe alternative to using multiple boolean flags,
/// capturing all possible ways a class name can be identified.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ResolutionOrigin {
    /// The resolution is definitively invalid (e.g., from a numeric literal).
    Invalid,
    /// Resolved from a direct identifier (`Foo`), or the `self` or `parent` keywords.
    Named { is_parent: bool, is_self: bool },
    /// Resolved from the `static` keyword. `can_extend` is true if the class is not final.
    Static { can_extend: bool },
    /// Resolved from an object instance (e.g., `$obj` in `$obj::foo()`). `is_this` is true for `$this`.
    Object { is_this: bool, template: Option<Box<TGenericParameter>>, type_parameters: Option<Box<[TUnion]>> },
    /// Resolved from a literal string that is known to be a class name (e.g., `MyClass::class`).
    LiteralClassString,
    /// Resolved from a generic `class-string` type where the concrete class is unknown.
    AnyClassString,
    /// Resolved from a generic `string` type, which may or may not be a valid class name at runtime.
    AnyString,
    /// Resolved from `class-string<T>`.
    SpecificClassLikeString(TClassLikeString),
    /// Resolved from an `object` type where the specific class is not known.
    AnyObject,
    /// Resolved from a `mixed` type, which could potentially be a class name.
    Mixed,
}

/// Represents the result of resolving an expression that is expected to be a class name.
///
/// This struct is used to analyze expressions in contexts like `new <expr>`, `<expr>::method()`,
/// `<expr>::$property`, or `<expr>::CONSTANT`, where `<expr>` must resolve to a valid class identifier.
/// It carries the resolved fully-qualified class name (if known) and metadata about how the
/// resolution was performed via `ResolutionOrigin`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ResolvedClassname {
    /// The fully qualified class name (`Word`) if a specific class could be identified.
    /// This is `None` for ambiguous or generic types like `object`, `class-string`, or `mixed`.
    pub fqcn: Option<Word>,
    /// Describes how the class name was resolved.
    pub origin: ResolutionOrigin,
    /// A list of other `ResolvedClassname` instances that this class name intersects with.
    pub intersections: Vec<ResolvedClassname>,
    /// Indicates if the class name refers to a final class or an enum (which is implicitly final).
    pub is_final: bool,
}

impl ResolvedClassname {
    /// Creates a new `ResolvedClassname`.
    #[inline]
    const fn new(fq_class_id: Option<Word>, origin: ResolutionOrigin, is_final: bool) -> Self {
        Self { fqcn: fq_class_id, origin, intersections: Vec::new(), is_final }
    }

    /// Creates a `ResolvedClassname` that is definitively invalid.
    #[inline]
    const fn invalid() -> Self {
        Self { fqcn: None, origin: ResolutionOrigin::Invalid, intersections: Vec::new(), is_final: false }
    }

    /// Creates a `ResolvedClassname` that is definitively invalid.
    #[inline]
    pub const fn is_invalid(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::Invalid)
    }

    /// Checks if the resolution might result in an invalid class name at runtime.
    ///
    /// This is true for vague types like a generic `string`, `mixed`, or `any`, where the
    /// actual value is not guaranteed to be a valid class name. It is also true if the
    /// resolution is known to be `Invalid`.
    pub const fn is_possibly_invalid(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::Mixed | ResolutionOrigin::Invalid)
    }

    /// Checks if the class name is resolved from `mixed` or `any` type,
    /// which means it could potentially be any class name.
    #[inline]
    pub const fn is_from_mixed(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::Mixed)
    }

    /// Checks if the class name is resolved from the `static` keyword.
    pub const fn is_static(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::Static { .. })
    }

    /// Checks if the class name is resolved from the `self` keyword.
    pub const fn is_self(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::Named { is_self: true, .. })
    }

    /// Checks if the class name is resolved from the `static` keyword and the class is not final,
    pub const fn can_extend_static(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::Static { can_extend: true })
    }

    /// Checks if the resolution is from a generic `class-string` type,
    /// which means it could be any class name that is a valid `class-string`.
    pub const fn is_from_class_string(&self) -> bool {
        matches!(
            self.origin,
            ResolutionOrigin::AnyClassString
                | ResolutionOrigin::LiteralClassString
                | ResolutionOrigin::SpecificClassLikeString(_)
        )
    }

    pub const fn is_from_class_or_enum_string(&self) -> bool {
        matches!(
            &self.origin,
            ResolutionOrigin::SpecificClassLikeString(class_string)
                if matches!(
                    class_string.kind(),
                    Some(TClassLikeStringKind::Enum | TClassLikeStringKind::ClassOrEnum)
                )
        )
    }

    /// Checks if the resolution is from a literal `class-string` (e.g., `MyClass::class`).
    pub const fn is_from_literal_class_string(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::LiteralClassString)
    }

    /// Checks if the resolution is from a generic `object` type,
    /// which means it could be any object type.
    pub const fn is_from_any_object(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::AnyObject)
    }

    /// Checks if the resolution is a class instance (e.g., from an object).
    pub const fn is_object_instance(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::Object { .. })
    }

    /// Checks if the resolution is from an identifier or `self`, or `parent` keyword.
    #[inline]
    pub const fn is_named(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::Named { .. })
    }

    /// Checks if the resolution is from the `parent` keyword.
    #[inline]
    pub const fn is_parent(&self) -> bool {
        matches!(self.origin, ResolutionOrigin::Named { is_parent: true, .. })
    }

    /// Checks if the resolution is from a `self`, `static`, or `parent` keyword.
    #[inline]
    pub const fn is_relative(&self) -> bool {
        matches!(
            self.origin,
            ResolutionOrigin::Named { is_self: true, .. }
                | ResolutionOrigin::Named { is_parent: true, .. }
                | ResolutionOrigin::Static { .. }
        )
    }

    #[inline]
    pub fn get_object_type(&self, codebase: &CodebaseMetadata) -> TAtomic {
        if let ResolutionOrigin::SpecificClassLikeString(class_string) = &self.origin {
            return class_string.get_object_type(codebase);
        }

        let mut object_atomic = TAtomic::Object(match self.fqcn {
            Some(fqcn) => {
                let lowercase_fqcn = fqcn.to_ascii_lowercase();

                if codebase.symbols.contains_enum(lowercase_fqcn) {
                    TObject::Enum(TEnum::new(fqcn))
                } else if let ResolutionOrigin::Object { type_parameters: Some(type_parameters), .. } = &self.origin {
                    let named =
                        if self.can_extend_static() { TNamedObject::new_static(fqcn) } else { TNamedObject::new(fqcn) };

                    TObject::Named(named.with_type_parameters(Some(type_parameters.to_vec())))
                } else if self.can_extend_static() {
                    TObject::Named(TNamedObject::new_static(fqcn))
                } else {
                    TObject::Named(TNamedObject::new(fqcn))
                }
            }
            None => TObject::Any,
        });

        for intersection_class in &self.intersections {
            object_atomic.add_intersection_type(intersection_class.get_object_type(codebase));
        }

        object_atomic
    }
}

/// Resolves a CST `Expression` to one or more `ResolvedClassname` instances.
///
/// This function analyzes various forms of expressions that can represent a class name
/// in PHP. For expressions that can resolve to a union of types (e.g., a variable
/// with type `class-string<A>|class-string<B>`), this function will return a vector
/// containing a `ResolvedClassname` for each possible resolution.
///
/// It reports errors for syntactically invalid uses (e.g., `self` outside a class)
/// or when an expression's type is fundamentally incompatible with being a class name.
pub fn resolve_classnames_from_expression<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    class_expression: &Expression<'arena>,
    class_is_analyzed: bool,
) -> Result<Vec<ResolvedClassname>, AnalysisError>
where
    A: Arena,
{
    let mut possible_types = vec![];
    match class_expression.unparenthesized() {
        Expression::Identifier(name_node) => {
            let fqcn = word(context.resolved_names.get(name_node));

            crate::utils::casing::check_class_like_casing(context, fqcn, name_node.span());
            crate::utils::experimental::check_experimental_class_like(context, block_context, fqcn, name_node.span());

            possible_types.push(ResolvedClassname::new(
                Some(fqcn),
                ResolutionOrigin::Named { is_parent: false, is_self: false },
                context
                    .codebase
                    .get_class_like_by_name(fqcn)
                    .is_some_and(|metadata| metadata.kind.is_enum() || metadata.flags.is_final()),
            ));
        }
        Expression::Self_(self_keyword) => {
            if let Some(self_class) = block_context.scope.get_class_like() {
                let origin = ResolutionOrigin::Named { is_parent: false, is_self: true };
                let mut class_name = ResolvedClassname::new(
                    Some(self_class.original_name),
                    origin,
                    self_class.kind.is_enum() || self_class.flags.is_final(),
                );

                class_name.intersections = get_intersections_from_metadata(context, self_class, &mut Vec::new());

                possible_types.push(class_name);
            } else {
                possible_types.push(ResolvedClassname::invalid());
                context.collector.report_with_code(
                    IssueCode::SelfOutsideClassScope,
                    Issue::error("Cannot use `self` keyword outside of a class context.")
                        .with_annotation(Annotation::primary(self_keyword.span()).with_message("`self` used here"))
                        .with_note("The `self` keyword refers to the current class and can only be used within a class method.")
                );
            }
        }
        Expression::Static(static_keyword) => {
            if let Some(self_class) = block_context.scope.get_class_like() {
                let origin = ResolutionOrigin::Static { can_extend: !self_class.flags.is_final() };
                let mut classname = ResolvedClassname::new(
                    Some(self_class.original_name),
                    origin,
                    self_class.kind.is_enum() || self_class.flags.is_final(),
                );
                classname.intersections = get_intersections_from_metadata(context, self_class, &mut Vec::new());

                possible_types.push(classname);
            } else {
                possible_types.push(ResolvedClassname::invalid());
                context.collector.report_with_code(
                    IssueCode::StaticOutsideClassScope,
                    Issue::error("Cannot use `static` keyword outside of a class scope.")
                        .with_annotation(Annotation::primary(static_keyword.span()).with_message("`static` used here"))
                        .with_note(
                            "The `static` keyword refers to the called class at runtime and requires a class scope.",
                        ),
                );
            }
        }
        Expression::Parent(parent_keyword) => {
            if let Some(self_meta) = block_context.scope.get_class_like() {
                let mut found_parent = false;

                if let Some(parent_metadata) =
                    self_meta.direct_parent_class.as_ref().and_then(|id| context.codebase.get_class_like(id.as_bytes()))
                {
                    let origin = ResolutionOrigin::Named { is_parent: true, is_self: false };
                    let mut classname = ResolvedClassname::new(Some(parent_metadata.original_name), origin, false);
                    classname.intersections = get_intersections_from_metadata(context, self_meta, &mut Vec::new());

                    possible_types.push(classname);
                    found_parent = true;
                }

                if !found_parent
                    && let Some(parent) = self_meta.direct_parent_class
                    && self_meta.invalid_dependencies.contains(&parent)
                {
                    let origin = ResolutionOrigin::Named { is_parent: true, is_self: false };
                    possible_types.push(ResolvedClassname::new(Some(parent), origin, false));
                    found_parent = true;
                }

                if !found_parent && self_meta.kind.is_trait() && !self_meta.require_extends.is_empty() {
                    let mut intersections = get_intersections_from_metadata(context, self_meta, &mut Vec::new());
                    if let Some(mut parent_classname) = intersections.pop() {
                        parent_classname.intersections = intersections;
                        possible_types.push(parent_classname);
                        found_parent = true;
                    }
                }

                if !found_parent && self_meta.kind.is_trait() {
                    possible_types.push(ResolvedClassname::new(None, ResolutionOrigin::Mixed, false));
                } else if !found_parent {
                    context.collector.report_with_code(
                        IssueCode::InvalidParentType,
                        Issue::error(format!(
                            "Cannot use `parent` as the current type (`{}`) does not have a parent class.",
                            self_meta.original_name
                        ))
                        .with_annotation(Annotation::primary(parent_keyword.span()).with_message("`parent` used here"))
                        .with_annotation(
                            Annotation::secondary(self_meta.name_span.unwrap_or(self_meta.span))
                                .with_message(format!("Class `{}` has no parent", self_meta.original_name)),
                        ),
                    );

                    possible_types.push(ResolvedClassname::invalid());
                }
            } else {
                context.collector.report_with_code(
                    IssueCode::ParentOutsideClassScope,
                    Issue::error("Cannot use `parent` keyword outside of a class context.")
                        .with_annotation(Annotation::primary(parent_keyword.span()).with_message("`parent` used here"))
                        .with_note("The `parent` keyword refers to the parent class and must be used inside a class."),
                );

                possible_types.push(ResolvedClassname::invalid());
            }
        }
        expression => {
            // If the expression is not already analyzed, we analyze it now.
            if !class_is_analyzed {
                let was_inside_call = block_context.flags.inside_call();
                block_context.flags.set_inside_call(true);
                expression.analyze(context, block_context, artifacts)?;
                block_context.flags.set_inside_call(was_inside_call);
            }

            let expression_type = get_runtime_class_object(context, expression)
                .and_then(|object| artifacts.get_expression_type(object))
                .filter(|object_type| object_type.types.iter().all(TAtomic::is_object_type))
                .or_else(|| artifacts.get_expression_type(expression));

            let is_directly_nullsafe = matches!(
                expression.unparenthesized(),
                Expression::Access(Access::NullSafeProperty(_)) | Expression::Call(Call::NullSafeMethod(_))
            );
            let null_is_short_circuit =
                expression_type.is_some_and(|expression_type| expression_type.has_nullsafe_null());

            for atomic in expression_type.map(|u| u.types.iter()).unwrap_or_default() {
                if let TAtomic::GenericParameter(parameter) = atomic
                    && parameter.constraint.types.len() > 1
                    && parameter.constraint.types.iter().all(|bound| {
                        bound.is_object_type() || matches!(bound, TAtomic::Scalar(TScalar::ClassLikeString(_)))
                    })
                {
                    for bound in parameter.constraint.types.iter() {
                        if let Some(mut resolved_classname) = get_class_name_from_atomic(context.codebase, bound) {
                            if let ResolutionOrigin::Object { template, .. } = &mut resolved_classname.origin {
                                *template = Some(Box::new(parameter.clone()));
                            }

                            possible_types.push(resolved_classname);
                        }
                    }
                } else if let Some(resolved_classname) = get_class_name_from_atomic(context.codebase, atomic) {
                    possible_types.push(resolved_classname);
                } else if atomic.is_null()
                    && expression_type.is_some_and(|expression_type| {
                        expression_type.ignore_nullable_issues() && !expression_type.is_null()
                    })
                {
                } else if atomic.is_null() && is_directly_nullsafe && !null_is_short_circuit {
                    context.collector.report_with_code(
                        IssueCode::PossiblyNullPropertyAccess,
                        Issue::error("Attempting static access on a possibly `null` value.")
                            .with_annotation(
                                Annotation::primary(expression.span())
                                    .with_message("This expression can be `null` here"),
                            )
                            .with_note("The nullsafe operator (`?->`) only skips the chain when its object is `null`; the member it reads can be `null` itself.")
                            .with_help(
                                "Add a null check before the static access, or ensure the expression is never null.",
                            ),
                    );
                } else if atomic.is_null() && (null_is_short_circuit || expression_is_nullsafe(expression)) {
                    // Nullsafe in chain short-circuits, skip error
                } else if atomic.is_null() {
                    context.collector.report_with_code(
                        IssueCode::PossiblyNullPropertyAccess,
                        Issue::error("Attempting static access on a possibly `null` value.")
                            .with_annotation(
                                Annotation::primary(expression.span())
                                    .with_message("This expression can be `null` here"),
                            )
                            .with_help(
                                "Add a null check before the static access, or ensure the expression is never null.",
                            ),
                    );
                } else {
                    possible_types.push(ResolvedClassname::invalid());
                    if atomic.is_never() {
                        continue;
                    }

                    context.collector.report_with_code(
                        IssueCode::InvalidClassStringExpression,
                        Issue::error(format!(
                            "Expression of type `{}` cannot be used as a class name.",
                            atomic.get_id()
                        ))
                        .with_annotation(Annotation::primary(expression.span()).with_message("This expression is used as a class name"))
                        .with_note("To use an expression as a class name, it must evaluate to a string that is a valid class name (e.g., a `class-string` type).")
                    );
                }
            }
        }
    }

    for resolved in &possible_types {
        if let Some(name) = resolved.fqcn {
            artifacts.symbol_references.add_reference_to_symbol(&block_context.scope, name.to_ascii_lowercase(), false);
        }
    }

    Ok(possible_types)
}

/// Resolves a `TAtomic` type to a `ResolvedClassname` if it can represent a class identifier.
///
/// This function handles various atomic types:
/// - `class-string` types: Extracts the specific class or marks as generic.
/// - Object types: Uses the object's own class name.
/// - String types: Marks as a generic string, as the value is unknown.
/// - `mixed`, `any`, `object`: Resolved with a corresponding generic origin.
///
/// Returns `None` for atomic types that can never be a class name (e.g., int, bool, array).
fn get_runtime_class_object<'ast, 'arena, A>(
    context: &Context<'_, 'arena, A>,
    expression: &'ast Expression<'arena>,
) -> Option<&'ast Expression<'arena>>
where
    A: Arena,
{
    match expression {
        Expression::Access(Access::ClassConstant(ClassConstantAccess {
            class,
            constant: ClassLikeConstantSelector::Identifier(constant),
            ..
        })) if constant.value.eq_ignore_ascii_case(b"class") => Some(class),
        Expression::Call(Call::Function(call))
            if call.argument_list.arguments.len() == 1
                && is_builtin_function_call(call, b"get_class", context.resolved_names, context.codebase) =>
        {
            call.argument_list.arguments.first().map(|argument| argument.value())
        }
        _ => None,
    }
}

pub fn get_class_name_from_atomic(codebase: &CodebaseMetadata, atomic: &TAtomic) -> Option<ResolvedClassname> {
    #[inline]
    fn get_class_name_from_atomic_impl(
        codebase: &CodebaseMetadata,
        atomic: &TAtomic,
        active_class_string: Option<&TClassLikeString>,
    ) -> Option<ResolvedClassname> {
        let mut class_name = match atomic {
            TAtomic::GenericParameter(parameter) => {
                let mut class_name = parameter
                    .constraint
                    .types
                    .iter()
                    .find_map(|constraint_atomic| {
                        get_class_name_from_atomic_impl(codebase, constraint_atomic, active_class_string)
                    })
                    .unwrap_or_else(ResolvedClassname::invalid);

                if let ResolutionOrigin::Object { template, .. } = &mut class_name.origin {
                    *template = Some(Box::new(parameter.clone()));
                }

                class_name
            }
            TAtomic::Object(object) => match object {
                TObject::Any => {
                    let origin = if let Some(class_string) = active_class_string {
                        ResolutionOrigin::SpecificClassLikeString(class_string.clone())
                    } else {
                        ResolutionOrigin::AnyObject
                    };

                    ResolvedClassname::new(None, origin, false)
                }
                TObject::Enum(enum_object) => {
                    let origin = if let Some(class_string) = active_class_string {
                        ResolutionOrigin::SpecificClassLikeString(class_string.clone())
                    } else {
                        ResolutionOrigin::Object { is_this: atomic.is_this(), template: None, type_parameters: None }
                    };

                    ResolvedClassname::new(Some(enum_object.name), origin, true)
                }
                TObject::Named(named_object) => {
                    let origin = if let Some(class_string) = active_class_string {
                        ResolutionOrigin::SpecificClassLikeString(class_string.clone())
                    } else {
                        ResolutionOrigin::Object {
                            is_this: atomic.is_this(),
                            template: None,
                            type_parameters: named_object.type_parameters.clone(),
                        }
                    };

                    ResolvedClassname::new(
                        Some(named_object.name),
                        origin,
                        codebase.is_enum_or_final_class(named_object.name.as_bytes()),
                    )
                }
                TObject::WithProperties(_) | TObject::HasMethod(_) | TObject::HasProperty(_) => {
                    let origin = if let Some(class_string) = active_class_string {
                        ResolutionOrigin::SpecificClassLikeString(class_string.clone())
                    } else {
                        ResolutionOrigin::AnyObject
                    };

                    ResolvedClassname::new(None, origin, false)
                }
            },
            TAtomic::Scalar(TScalar::ClassLikeString(class_string)) => {
                match class_string {
                    TClassLikeString::Any { kind: TClassLikeStringKind::Enum } => {
                        let unit_enum = TAtomic::Object(TObject::Named(TNamedObject::new(word("UnitEnum"))));
                        let class_string = TClassLikeString::of_type(TClassLikeStringKind::Enum, unit_enum.clone());

                        get_class_name_from_atomic_impl(codebase, &unit_enum, Some(&class_string))?
                    }
                    TClassLikeString::Any { .. } => {
                        ResolvedClassname::new(None, ResolutionOrigin::AnyClassString, false)
                    }
                    TClassLikeString::OfType { constraint, .. } | TClassLikeString::Generic { constraint, .. } => {
                        // This is a `class-string<T>`. We resolve `T` to get the class name.
                        get_class_name_from_atomic_impl(codebase, constraint.as_ref(), Some(class_string))?
                    }
                    TClassLikeString::Literal { value } => ResolvedClassname::new(
                        Some(*value),
                        ResolutionOrigin::LiteralClassString,
                        codebase.is_enum_or_final_class(value.as_bytes()),
                    ),
                }
            }
            TAtomic::Scalar(scalar) => {
                if let Some(literal_string) = atomic.get_literal_string_value() {
                    // A literal string value is treated as a generic string because, while its value
                    // is known, it's not guaranteed to be a class name without further checks.
                    // It's different from `MyClass::class` which is guaranteed.
                    let class_id = word(literal_string);

                    ResolvedClassname::new(Some(class_id), ResolutionOrigin::AnyString, false)
                } else if scalar.is_string() || matches!(scalar, TScalar::ArrayKey | TScalar::Generic) {
                    ResolvedClassname::new(None, ResolutionOrigin::AnyString, false)
                } else {
                    return None; // This type cannot be interpreted as a class name.
                }
            }
            TAtomic::Callable(callable) if callable.is_closure() => ResolvedClassname::new(
                Some(word("Closure")),
                ResolutionOrigin::Object { is_this: false, template: None, type_parameters: None },
                true,
            ),
            TAtomic::Mixed(_) => ResolvedClassname::new(
                None,
                active_class_string.map_or(ResolutionOrigin::Mixed, |class_string| {
                    ResolutionOrigin::SpecificClassLikeString(class_string.clone())
                }),
                false,
            ),
            _ => {
                // This type cannot be interpreted as a class name.
                return None;
            }
        };

        if let Some(intersections) = atomic.get_intersection_types() {
            let intersection_class_names = intersections
                .iter()
                .filter_map(|intersection| get_class_name_from_atomic_impl(codebase, intersection, None))
                .collect::<Vec<_>>();

            class_name.intersections = intersection_class_names;
        }

        Some(class_name)
    }

    get_class_name_from_atomic_impl(codebase, atomic, None)
}

fn get_intersections_from_metadata<A>(
    context: &Context<'_, '_, A>,
    metadata: &ClassLikeMetadata,
    requiring: &mut Vec<Word>,
) -> Vec<ResolvedClassname>
where
    A: Arena,
{
    if metadata.kind.is_enum() {
        return vec![];
    }

    let mut intersections = vec![];
    requiring.push(metadata.name);
    for required_interface in &metadata.require_implements {
        let Some(interface_metadata) = context.codebase.get_interface(required_interface.as_bytes()) else {
            continue;
        };

        if requiring.contains(&interface_metadata.name) {
            continue;
        }

        intersections.extend(get_intersections_from_metadata(context, interface_metadata, requiring));
        intersections.push(ResolvedClassname::new(
            Some(interface_metadata.original_name),
            ResolutionOrigin::Named { is_parent: false, is_self: false },
            false,
        ));
    }

    for required_class in &metadata.require_extends {
        let Some(parent_class_metadata) = context.codebase.get_class_like(required_class.as_bytes()) else {
            continue;
        };

        if requiring.contains(&parent_class_metadata.name) {
            continue;
        }

        intersections.extend(get_intersections_from_metadata(context, parent_class_metadata, requiring));
        intersections.push(ResolvedClassname::new(
            Some(parent_class_metadata.original_name),
            ResolutionOrigin::Named { is_parent: true, is_self: false },
            false,
        ));
    }
    requiring.pop();

    intersections
}

pub fn report_non_existent_class_like<A>(context: &mut Context<'_, '_, A>, span: Span, classname: Word)
where
    A: Arena,
{
    let classname = display_class_like_name(context, classname);
    context.collector.report_with_code(
        IssueCode::NonExistentClassLike,
        Issue::error(format!("Class, Interface, or Trait `{classname}` does not exist."))
            .with_annotation(
                Annotation::primary(span).with_message("This expression refers to a non-existent class-like type"),
            )
            .with_help(format!("Ensure the `{classname}` is defined in the codebase.")),
    );
}

pub fn report_deprecated_class_reference<A>(
    context: &mut Context<'_, '_, A>,
    block_context: &BlockContext<'_>,
    class_expression: &Expression<'_>,
) where
    A: Arena,
{
    let Expression::Identifier(name_node) = class_expression.unparenthesized() else {
        return;
    };

    let Some(metadata) = context.codebase.get_class_like(context.resolved_names.get(name_node)) else {
        return;
    };

    if !metadata.flags.is_deprecated()
        || block_context.is_enclosing_scope_deprecated()
        || block_context.scope.get_class_like_name().is_some_and(|self_id| self_id == metadata.original_name)
    {
        return;
    }

    let name = metadata.original_name;
    context.collector.report_with_code(
        IssueCode::DeprecatedClass,
        Issue::warning(format!("Class `{name}` is deprecated and should no longer be used."))
            .with_annotation(Annotation::primary(name_node.span()).with_message("Reference to deprecated class"))
            .with_help("Consult the documentation for this class to find its replacement or an alternative approach."),
    );
}
