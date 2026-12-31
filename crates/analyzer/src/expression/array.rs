use mago_allocator::Arena;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use foldhash::HashSet;

use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::mixed::TMixed;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::combiner::combine;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::comparator::union_comparator::is_contained_by;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_empty_keyed_array;
use mago_codex::ttype::get_int;
use mago_codex::ttype::get_iterable_parameters;
use mago_codex::ttype::get_literal_int;
use mago_codex::ttype::get_literal_string;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_string;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::widen_numeric_string_key;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Access;
use mago_syntax::cst::Array;
use mago_syntax::cst::ArrayElement;
use mago_syntax::cst::Expression;
use mago_syntax::cst::LegacyArray;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Variable;
use mago_syntax::cst::VariadicArrayElement;
use mago_word::WordSet;
use mago_word::ascii_lowercase_word;
use mago_word::empty_word;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::assignment::PropertyWriteKind;
use crate::expression::assignment::assign_to_expression;
use crate::expression::binary::arithmetic::report_fractional_float_operand;
use crate::resolver::method::collect_asserted_descendant_method_references;
use crate::resolver::method::type_has_method_assertion;
use crate::utils::expression::array::with_float_keys_as_ints;
use crate::utils::expression::get_block_expression_id;
use crate::utils::misc::unwrap_expression;
use crate::utils::symbol_existence::is_late_static;
use crate::utils::symbol_existence::is_static_method_proven;

/// Analyzes array literals and their elements.
///
/// Example:
///
/// ```php
/// $array = [
///    'key1' => 'value1',
///    'key2' => 'value2',
/// ];
/// ```
impl<'ast, 'arena> Analyzable<'ast, 'arena> for Array<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_array_elements(context, block_context, artifacts, self.span(), self.elements.as_slice())
    }
}

/// Analyzes a legacy array literal.
///
/// Example:
///
/// ```php
/// $array = array('key1' => 'value1', 'key2' => 'value2');
/// ```
impl<'ast, 'arena> Analyzable<'ast, 'arena> for LegacyArray<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_array_elements(context, block_context, artifacts, self.span(), self.elements.as_slice())
    }
}

#[derive(Debug)]
struct ArrayCreationInfo {
    item_key_atomic_types: Vec<TAtomic>,
    item_value_atomic_types: Vec<TAtomic>,
    property_types: BTreeMap<ArrayKey, (bool, TUnion)>,
    class_strings: WordSet,
    can_create_objectlike: bool,
    array_keys: HashSet<ArrayKey>,
    int_offset: i64,
    has_int_key: bool,
    is_list: bool,
    known_non_list: bool,
    can_be_empty: bool,
    known_int_offset: bool,
    unkeyed_known_elements: Vec<Vec<TAtomic>>,
    unkeyed_carry_atomics: Vec<TAtomic>,
    unknown_key_values: Vec<(TUnion, TUnion)>,
    from_docblock: bool,
    spreads_key_template: bool,
}

impl ArrayCreationInfo {
    /// Records an item whose integer key the literal cannot pin down.
    fn push_unkeyed_int(&mut self, value_type: &TUnion, optional: bool) {
        self.can_create_objectlike = false;
        self.item_key_atomic_types.push(TAtomic::Scalar(TScalar::int()));
        self.item_value_atomic_types.extend(value_type.types.iter().cloned());
        if optional {
            self.push_optional_unkeyed(value_type.types.iter().cloned());
        } else {
            self.push_guaranteed_unkeyed(value_type.types.iter().cloned());
        }
    }

    /// Records a guaranteed unkeyed item once the exact integer offset is no longer fixed.
    fn push_guaranteed_unkeyed<I>(&mut self, atomics: I)
    where
        I: IntoIterator<Item = TAtomic>,
    {
        self.known_int_offset = false;
        let item_atomics: Vec<TAtomic> = atomics.into_iter().collect();
        let mut position_atomics = self.unkeyed_carry_atomics.clone();
        position_atomics.extend(item_atomics.iter().cloned());
        self.unkeyed_known_elements.push(position_atomics);
        self.unkeyed_carry_atomics.extend(item_atomics);
    }

    /// Records a possibly-empty unkeyed spread or optional item that may shift later items right.
    fn push_optional_unkeyed<I>(&mut self, atomics: I)
    where
        I: IntoIterator<Item = TAtomic>,
    {
        self.known_int_offset = false;
        self.unkeyed_carry_atomics.extend(atomics);
    }
}

fn report_unpacked_int_key_overflow<A>(context: &mut Context<'_, '_, A>, element_span: Span)
where
    A: Arena,
{
    context.collector.report_with_code(
        IssueCode::InvalidArrayIndex,
        Issue::error("Cannot add an item with an offset beyond `PHP_INT_MAX`.")
            .with_annotation(Annotation::primary(element_span).with_message("Adding this item would result in an invalid integer key."))
            .with_note(format!("PHP automatically assigns integer keys starting from the highest previous integer key. The next key would exceed `PHP_INT_MAX` ({}).", i64::MAX))
            .with_note("This usually happens in very large arrays or after using an explicit integer key close to the maximum.")
            .with_help("Consider using an explicit string key for this item, restructuring the array, or ensuring previous explicit integer keys are smaller."),
    );
}

fn analyze_array_elements<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    expression_span: Span,
    elements: &[ArrayElement<'arena>],
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    if elements.is_empty() {
        artifacts.set_expression_type(&expression_span, get_empty_keyed_array());

        return Ok(());
    }

    let mut array_creation_info = ArrayCreationInfo {
        item_key_atomic_types: Vec::new(),
        item_value_atomic_types: Vec::new(),
        property_types: BTreeMap::default(),
        class_strings: WordSet::default(),
        can_create_objectlike: true,
        array_keys: HashSet::default(),
        int_offset: -1,
        has_int_key: false,
        is_list: true,
        known_non_list: false,
        can_be_empty: true,
        known_int_offset: true,
        unkeyed_known_elements: Vec::new(),
        unkeyed_carry_atomics: Vec::new(),
        unknown_key_values: Vec::new(),
        from_docblock: false,
        spreads_key_template: false,
    };

    for element in elements {
        let mut value_analyzed = false;
        let (item_key_value, key_type, item_is_list_item, value) = match element {
            ArrayElement::KeyValue(key_value_array_element) => {
                let was_inside_general_use = block_context.flags.inside_general_use();
                block_context.flags.set_inside_general_use(true);
                if let Expression::Variable(Variable::Direct(_)) = key_value_array_element.key {
                    key_value_array_element.value.analyze(context, block_context, artifacts)?;
                    value_analyzed = true;
                }
                key_value_array_element.key.analyze(context, block_context, artifacts)?;
                block_context.flags.set_inside_general_use(was_inside_general_use);

                let (item_key_value, key_type) = artifacts
                    .get_expression_type(key_value_array_element.key)
                    .map_or((None, get_mixed()), |item_key_type| {
                        let drop_null = item_key_type.ignore_nullable_issues() && item_key_type.is_nullable();
                        let drop_false = item_key_type.ignore_falsable_issues() && item_key_type.is_falsable();
                        let item_key_type = if drop_null || drop_false {
                            Cow::Owned(
                                item_key_type.clone_with_types(
                                    item_key_type
                                        .types
                                        .iter()
                                        .filter(|atomic| {
                                            !(drop_null && atomic.is_null() || drop_false && atomic.is_false())
                                        })
                                        .cloned()
                                        .collect(),
                                ),
                            )
                        } else {
                            Cow::Borrowed(item_key_type)
                        };

                        report_fractional_float_operand(
                            context,
                            key_value_array_element.key.span(),
                            &item_key_type,
                            "This array key",
                        );

                        let item_key_type = match with_float_keys_as_ints(&item_key_type) {
                            Cow::Owned(converted) => Cow::Owned(converted),
                            Cow::Borrowed(_) => item_key_type,
                        };

                        let key_type = if item_key_type.is_null() {
                            get_literal_string(empty_word())
                        } else if item_key_type.is_true() {
                            get_literal_int(1)
                        } else if item_key_type.is_false() {
                            get_literal_int(0)
                        } else if let Some(f) = item_key_type.get_single_literal_float_value() {
                            get_literal_int(f.trunc() as i64)
                        } else if item_key_type.is_float() {
                            get_int()
                        } else if item_key_type.is_mixed() {
                            let item_key_type_id = item_key_type.get_id();

                            context.collector.report_with_code(
                                IssueCode::MixedArrayIndex,
                                Issue::error("Possibly invalid array key type.")
                                    .with_annotation(
                                        Annotation::primary(key_value_array_element.key.span()).with_message(format!(
                                            "This has type `{item_key_type_id}`, which is not guaranteed to be a string or an integer.",
                                        )),
                                    )
                                    .with_note(
                                        "In PHP, array keys must be strings or integers. A `mixed` key may hold a value that cannot be used as an array key at runtime.",
                                    )
                                    .with_help("Ensure the array key is either a string or an integer."),
                            );

                            get_arraykey()
                        } else if !item_key_type.is_always_array_key(true) {
                            let item_key_type_id = item_key_type.get_id();

                            context.collector.report_with_code(
                                IssueCode::InvalidArrayElementKey,
                                Issue::error("Invalid array key type.")
                                    .with_annotation(
                                        Annotation::primary(key_value_array_element.key.span()).with_message(format!(
                                            "This has type `{item_key_type_id}`, which cannot be cast to a string or integer.",
                                        )),
                                    )
                                    .with_note(format!(
                                        "In PHP, array keys must be strings or integers. While types like `bool` or `float` are automatically cast, a value of type `{item_key_type_id}` cannot be.",
                                    ))
                                    .with_help("Ensure the array key is either a string or an integer."),
                            );

                            get_arraykey()
                        } else {
                            widen_numeric_string_key(&item_key_type).unwrap_or_else(|| item_key_type.into_owned())
                        };

                        let item_key_value =
                            if let Some(item_key_literal_type) = key_type.get_single_literal_string_value() {
                                Some(ArrayKey::from_string(word(item_key_literal_type)))
                            } else if let Some(literal_integer) = key_type.get_single_literal_int_value() {
                                array_creation_info.int_offset = if array_creation_info.has_int_key {
                                    array_creation_info.int_offset.max(literal_integer)
                                } else {
                                    literal_integer
                                };
                                array_creation_info.has_int_key = true;

                                Some(ArrayKey::Integer(literal_integer))
                            } else if let Some(class_string) = key_type.get_single_class_string_value() {
                                array_creation_info.class_strings.insert(class_string);

                                Some(ArrayKey::String(class_string))
                            } else {
                                None
                            };

                        (item_key_value, key_type)
                    });

                (item_key_value, key_type, false, key_value_array_element.value)
            }
            ArrayElement::Value(value_array_element) => {
                // check if we have reached PHP_INT_MAX
                if array_creation_info.int_offset == i64::MAX {
                    context.collector.report_with_code(
                        IssueCode::InvalidArrayIndex,
                        Issue::error(
                            "Cannot add array item implicitly; the next available integer key would exceed PHP_INT_MAX."
                        )
                        .with_annotation(
                            Annotation::primary(value_array_element.span())
                                .with_message("Adding this item would result in an invalid integer key.")
                        )
                        .with_note(
                            format!("PHP automatically assigns integer keys starting from the highest previous integer key. The next key would exceed `PHP_INT_MAX` ({}).", i64::MAX)
                        )
                        .with_note(
                            "This usually happens in very large arrays or after using an explicit integer key close to the maximum."
                        )
                        .with_help(
                            "Consider using an explicit string key for this item, restructuring the array, or ensuring previous explicit integer keys are smaller."
                        ),
                    );

                    break;
                }

                if array_creation_info.known_int_offset {
                    array_creation_info.int_offset += 1;
                    array_creation_info.has_int_key = true;

                    (
                        Some(ArrayKey::Integer(array_creation_info.int_offset)),
                        get_literal_int(array_creation_info.int_offset),
                        true,
                        value_array_element.value,
                    )
                } else {
                    (None, get_int(), true, value_array_element.value)
                }
            }
            ArrayElement::Variadic(variadic_array_element) => {
                let was_inside_general_use = block_context.flags.inside_general_use();
                block_context.flags.set_inside_general_use(true);
                variadic_array_element.value.analyze(context, block_context, artifacts)?;
                block_context.flags.set_inside_general_use(was_inside_general_use);

                if let Some(variadic_array_element_type) = artifacts.get_expression_type(&variadic_array_element.value)
                {
                    handle_variadic_array_element(
                        context,
                        &mut array_creation_info,
                        variadic_array_element,
                        variadic_array_element_type,
                    );
                } else {
                    array_creation_info.can_create_objectlike = false;
                    array_creation_info.push_optional_unkeyed(std::iter::once(TAtomic::Mixed(TMixed::new())));
                    array_creation_info.item_key_atomic_types.push(TAtomic::Scalar(TScalar::ArrayKey));
                    array_creation_info.item_value_atomic_types.push(TAtomic::Mixed(TMixed::new()));
                }

                continue;
            }
            ArrayElement::Missing(missing_array_element) => {
                context.collector.report_with_code(
                    IssueCode::InvalidArrayElement,
                    Issue::error(
                        "Missing array element: skipping elements is only allowed in list assignments (destructuring)."
                    )
                    .with_annotation(
                        Annotation::primary(missing_array_element.span())
                            .with_message("Element expected here.")
                    )
                    .with_note(
                        "Array literals require a value for each position (e.g., `[1, null, 3]`) unless used on the left side of an assignment (e.g., `[$a, , $c] = ...;`)."
                    )
                    .with_help("Provide a value for this element (e.g., `null`) or remove the extra comma."),
                );

                continue;
            }
        };

        if !value_analyzed {
            let was_inside_general_use = block_context.flags.inside_general_use();
            block_context.flags.set_inside_general_use(true);
            value.analyze(context, block_context, artifacts)?;
            block_context.flags.set_inside_general_use(was_inside_general_use);
        }

        // `[&$object->property]` binds a reference to the property, which PHP treats as a write, as for
        // `$reference = &$object->property`.
        if let Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::Reference(_), operand }) = value
            && let Expression::Access(Access::Property(property_access)) = operand
            && artifacts
                .get_expression_type(property_access.object)
                .is_some_and(|object_type| object_type.types.iter().all(TAtomic::is_object_type))
            && let Some(property_type) = artifacts.get_rc_expression_type(operand).cloned()
        {
            let property_id = get_block_expression_id(operand, context, block_context);
            assign_to_expression(
                context,
                block_context,
                artifacts,
                operand,
                property_id,
                None,
                property_type,
                false,
                PropertyWriteKind::Mutation,
            )?;
        }

        array_creation_info.can_be_empty = false;
        array_creation_info.is_list &= item_is_list_item;

        if let Some(item_key_value) = item_key_value {
            let is_duplicate = array_creation_info.array_keys.contains(&item_key_value);
            if !is_duplicate
                && !matches!(
                    item_key_value,
                    ArrayKey::Integer(index)
                        if usize::try_from(index).is_ok_and(|index| index == array_creation_info.array_keys.len())
                )
            {
                array_creation_info.known_non_list = true;
            }

            if is_duplicate {
                context.collector.report_with_code(
                    IssueCode::DuplicateArrayKey,
                    Issue::error(format!(
                        "Duplicate array key `{item_key_value}` detected."
                    ))
                    .with_annotation(
                        Annotation::primary(element.span())
                            .with_message(format!("This key `{item_key_value}` duplicates an earlier key"))
                    )
                    .with_note(
                        "Using the same key multiple times in an array literal will overwrite the previous value associated with that key."
                    )
                    .with_help(
                        "Remove the duplicate entry or use a unique key for this element."
                    ),
                );
            } else {
                array_creation_info.array_keys.insert(item_key_value);
            }
        }

        if let Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::Reference(_), operand }) =
            unwrap_expression(value)
        {
            let variable_id = get_block_expression_id(operand, context, block_context);
            if let Some(variable_id) = variable_id
                && variable_id.as_bytes() != b"$this"
            {
                if let Some(existing_type) = block_context.locals.remove(&variable_id) {
                    block_context.remove_descendants(context, variable_id, &existing_type, None);
                }

                block_context.locals.insert(variable_id, Rc::new(get_mixed()));
            }
        }

        match artifacts.get_expression_type(value) {
            Some(value_type) => {
                if let Some(item_key_value) = item_key_value {
                    array_creation_info.property_types.insert(item_key_value, (false, value_type.clone()));
                } else {
                    if !item_is_list_item {
                        if key_type
                            .types
                            .iter()
                            .any(|atomic| atomic.is_int() || atomic.is_array_key() || atomic.is_mixed())
                        {
                            array_creation_info.known_int_offset = false;
                        }

                        let key_may_be = |property_key_type: TUnion| {
                            union_comparator::can_be_identical(context.codebase, &property_key_type, &key_type)
                        };
                        let string_key = |value| {
                            TUnion::from_atomic(TAtomic::Scalar(TScalar::String(TString::known_literal(value))))
                        };

                        for (property_key, (_, property_type)) in &mut array_creation_info.property_types {
                            // A string key such as `"5"` is cast to the integer key `5`.
                            let may_overwrite = match property_key {
                                ArrayKey::Integer(integer) => {
                                    key_may_be(get_literal_int(*integer))
                                        || key_may_be(string_key(word(integer.to_string().as_bytes())))
                                }
                                ArrayKey::String(string) => key_may_be(string_key(*string)),
                                _ => continue,
                            };

                            if may_overwrite {
                                *property_type = combine_union_types(
                                    property_type,
                                    value_type,
                                    context.codebase,
                                    context.settings.combiner_options(),
                                );
                            }
                        }
                    }

                    if item_is_list_item {
                        array_creation_info.push_guaranteed_unkeyed(value_type.types.iter().cloned());
                    }

                    array_creation_info.can_create_objectlike = false;
                    array_creation_info.unknown_key_values.push((key_type.clone(), value_type.clone()));
                    array_creation_info.item_key_atomic_types.extend(key_type.types.into_owned());
                    array_creation_info.item_value_atomic_types.extend(value_type.types.iter().cloned());
                }
            }
            None => {
                if let Some(item_key_value) = item_key_value {
                    array_creation_info.property_types.insert(item_key_value, (false, get_mixed()));
                } else {
                    if item_is_list_item {
                        array_creation_info.push_guaranteed_unkeyed(std::iter::once(TAtomic::Mixed(TMixed::new())));
                    }

                    array_creation_info.can_create_objectlike = false;
                    array_creation_info.item_key_atomic_types.extend(key_type.types.into_owned());
                    array_creation_info.item_value_atomic_types.push(TAtomic::Mixed(TMixed::new()));
                }
            }
        }
    }

    if array_creation_info.is_list
        && array_creation_info.property_types.len() == 2
        && let (Some((_, first_type)), Some((_, second_type))) = (
            array_creation_info.property_types.get(&ArrayKey::Integer(0)),
            array_creation_info.property_types.get(&ArrayKey::Integer(1)),
        )
    {
        let class_names: Vec<_> = first_type
            .types
            .iter()
            .filter_map(|atomic| {
                if let Some(class_name) = atomic.get_class_string_value() {
                    Some(class_name)
                } else if let Some(literal_str) = atomic.get_literal_string_value() {
                    Some(word(literal_str))
                } else if let TAtomic::Object(obj) = atomic {
                    match obj {
                        TObject::Named(named) => Some(named.name),
                        TObject::Enum(r#enum) => Some(r#enum.name),
                        _ => None,
                    }
                } else {
                    None
                }
            })
            .collect();

        let method_names: Vec<_> = second_type
            .types
            .iter()
            .filter_map(|atomic| atomic.get_literal_string_value().map(ascii_lowercase_word))
            .collect();

        for class_name in &class_names {
            for method_name in &method_names {
                artifacts.symbol_references.add_reference_to_class_member(
                    &block_context.scope,
                    (ascii_lowercase_word(class_name.as_bytes()), *method_name),
                    false,
                );
            }
        }

        let mut asserted_descendant_method_references = Vec::new();
        for atomic in first_type.types.iter() {
            let object_type = match atomic {
                TAtomic::Object(object_type) => object_type,
                TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. })) => {
                    let TAtomic::Object(object_type) = constraint.as_ref() else {
                        continue;
                    };

                    object_type
                }
                _ => continue,
            };

            for method_name in &method_names {
                collect_asserted_descendant_method_references(
                    context,
                    block_context,
                    object_type,
                    *method_name,
                    &mut asserted_descendant_method_references,
                );
            }
        }

        for method_id in asserted_descendant_method_references {
            artifacts.symbol_references.add_reference_for_method_call(&block_context.scope, &method_id);
        }
    }

    if array_creation_info.is_list
        && array_creation_info.property_types.len() == 2
        && array_creation_info
            .property_types
            .get(&ArrayKey::Integer(0))
            .is_some_and(|(_, receiver_type)| receiver_type.types.iter().any(is_late_static))
        && let Some(method_name) = array_creation_info
            .property_types
            .get(&ArrayKey::Integer(1))
            .and_then(|(_, method_type)| method_type.get_single_literal_string_value())
            .map(word)
        && is_static_method_proven(block_context, method_name)
        && let Some((_, receiver_type)) = array_creation_info.property_types.get_mut(&ArrayKey::Integer(0))
    {
        for atomic in receiver_type.types.to_mut().iter_mut().filter(|atomic| is_late_static(atomic)) {
            let object = match atomic {
                TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. })) => {
                    Arc::make_mut(constraint)
                }
                atomic => atomic,
            };

            if let TAtomic::Object(object) = object
                && !type_has_method_assertion(object, method_name.as_bytes())
            {
                object.add_intersection_type(TAtomic::Object(TObject::new_has_method(method_name)));
            }
        }
    }

    if array_creation_info.spreads_key_template
        && let Some(map) = join_spread_key_templates(artifacts, elements, context.codebase)
    {
        artifacts.set_expression_type(&expression_span, TUnion::from_atomic(TAtomic::Array(map)));

        return Ok(());
    }

    let item_key_type = if array_creation_info.item_key_atomic_types.is_empty() {
        None
    } else {
        Some(TUnion::from_vec(combine(
            array_creation_info.item_key_atomic_types,
            context.codebase,
            context.settings.combiner_options(),
        )))
    };

    let item_value_type = if array_creation_info.item_value_atomic_types.is_empty() {
        None
    } else {
        Some(TUnion::from_vec(combine(
            array_creation_info.item_value_atomic_types,
            context.codebase,
            context.settings.combiner_options(),
        )))
    };

    let unkeyed_known_elements = array_creation_info.unkeyed_known_elements;
    let has_unkeyed_known_elements = !unkeyed_known_elements.is_empty();
    let combiner_options = context.settings.combiner_options();
    let codebase = context.codebase;
    let with_unkeyed_minimum = |mut elements: BTreeMap<usize, (bool, TUnion)>| {
        let known = elements.len();
        elements.extend(unkeyed_known_elements.into_iter().enumerate().map(|(offset, atomics)| {
            let position_type = if atomics.is_empty() {
                get_mixed()
            } else {
                TUnion::from_vec(combine(atomics, codebase, combiner_options))
            };

            (known + offset, (false, position_type))
        }));
        elements
    };

    let from_docblock = array_creation_info.from_docblock;
    let mut array_type = if !array_creation_info.property_types.is_empty() {
        if array_creation_info.is_list {
            let element_type = item_value_type.unwrap_or_else(get_never);
            let known_elements = array_creation_info
                .property_types
                .into_iter()
                .enumerate()
                .map(|(index, (_, value_tuple))| (index, (value_tuple.0, value_tuple.1)))
                .collect::<BTreeMap<_, _>>();

            TUnion::from_vec(vec![TAtomic::Array(TArray::List(TList {
                known_count: if array_creation_info.known_int_offset { Some(known_elements.len()) } else { None },
                known_elements: Some(with_unkeyed_minimum(known_elements).into()),
                element_type: Arc::new(element_type),
                non_empty: true,
            }))])
        } else {
            TUnion::from_vec(vec![TAtomic::Array(TArray::Keyed(TKeyedArray {
                known_items: Some(array_creation_info.property_types.into()),
                parameters: if array_creation_info.can_create_objectlike {
                    None
                } else {
                    match (item_key_type, item_value_type) {
                        (Some(key), Some(value)) => Some((Arc::new(key), Arc::new(value))),
                        (Some(key), None) => Some((Arc::new(key), Arc::new(get_mixed()))),
                        (None, Some(value)) => Some((Arc::new(get_arraykey()), Arc::new(value))),
                        _ => Some((Arc::new(get_arraykey()), Arc::new(get_mixed()))),
                    }
                },
                non_empty: true,
                known_non_list: array_creation_info.known_non_list,
            }))])
        }
    } else if item_key_type.is_none() && item_value_type.is_none() {
        get_empty_keyed_array()
    } else if array_creation_info.is_list {
        let element_type = item_value_type.unwrap_or_else(get_mixed);

        TUnion::from_vec(vec![TAtomic::Array(TArray::List(TList {
            known_elements: has_unkeyed_known_elements.then(|| with_unkeyed_minimum(BTreeMap::new()).into()),
            element_type: Arc::new(element_type),
            known_count: None,
            non_empty: !array_creation_info.can_be_empty,
        }))])
    } else {
        TUnion::from_vec(vec![TAtomic::Array(TArray::Keyed(TKeyedArray {
            known_items: None,
            parameters: match (item_key_type, item_value_type) {
                (Some(key), Some(value)) => Some((Arc::new(key), Arc::new(value))),
                (Some(key), None) => Some((Arc::new(key), Arc::new(get_mixed()))),
                (None, Some(value)) => Some((Arc::new(get_arraykey()), Arc::new(value))),
                _ => Some((Arc::new(get_arraykey()), Arc::new(get_mixed()))),
            },
            non_empty: !array_creation_info.can_be_empty,
            known_non_list: array_creation_info.known_non_list,
        }))])
    };

    array_type.set_from_docblock(from_docblock);
    artifacts.set_expression_type(&expression_span, array_type);

    Ok(())
}

fn join_spread_key_templates(
    artifacts: &AnalysisArtifacts,
    elements: &[ArrayElement<'_>],
    codebase: &CodebaseMetadata,
) -> Option<TArray> {
    let arrays = elements
        .iter()
        .map(|element| match element {
            ArrayElement::Variadic(spread) => match artifacts.get_expression_type(&spread.value)?.types.as_ref() {
                [TAtomic::Array(array)] => Some(Cow::Borrowed(array)),
                _ => None,
            },
            ArrayElement::KeyValue(element) => {
                let key_type = artifacts.get_expression_type(element.key)?;
                let value_type = artifacts.get_expression_type(element.value)?.clone();
                let array = match key_type.get_single_array_key() {
                    Some(key) => TKeyedArray::new().with_known_items(BTreeMap::from([(key, (false, value_type))])),
                    None => TKeyedArray::new_with_parameters(Arc::new(key_type.clone()), Arc::new(value_type)),
                };

                Some(Cow::Owned(TArray::Keyed(array.with_non_empty(true))))
            }
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;

    TArray::join_key_templates(&arrays.iter().map(Cow::as_ref).collect::<Vec<_>>(), true, codebase)
}

/// A union of shapes (or of list shapes) is spread as one shape: PHP spreads one member, so a key
/// not every member holds is optional and each key holds what any member gives it.
pub(crate) fn merge_spread_members(
    spread_type: &TUnion,
    codebase: &CodebaseMetadata,
    options: CombinerOptions,
) -> Option<TUnion> {
    if spread_type.types.len() < 2 {
        return None;
    }

    let combine = |left: &TUnion, right: &TUnion| combine_union_types(left, right, codebase, options);

    if spread_type
        .types
        .iter()
        .all(|atomic| matches!(atomic, TAtomic::Array(TArray::Keyed(keyed)) if keyed.parameters.is_none()))
    {
        let mut merged: BTreeMap<ArrayKey, (bool, TUnion)> = BTreeMap::new();
        for (member, atomic) in spread_type.types.iter().enumerate() {
            let TAtomic::Array(TArray::Keyed(keyed)) = atomic else {
                return None;
            };

            let items = keyed.known_items.as_deref();
            for (key, (optional, value)) in merged.iter_mut() {
                if items.is_none_or(|items| !items.contains_key(key)) {
                    *optional = true;
                }

                if let Some((item_optional, item_value)) = items.and_then(|items| items.get(key)) {
                    *optional |= *item_optional;
                    *value = combine(value, item_value);
                }
            }

            for (key, (item_optional, item_value)) in items.into_iter().flatten() {
                merged.entry(*key).or_insert_with(|| (*item_optional || member > 0, item_value.clone()));
            }
        }

        let mut keyed = TKeyedArray::new();
        keyed.non_empty = merged.values().any(|(optional, _)| !optional);
        keyed.known_items = (!merged.is_empty()).then(|| merged.into());

        return Some(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed))));
    }

    if spread_type.types.iter().all(|atomic| {
        matches!(atomic, TAtomic::Array(TArray::List(list)) if list.element_type.is_never()) || atomic.is_empty_array()
    }) {
        let mut merged: BTreeMap<usize, (bool, TUnion)> = BTreeMap::new();
        for (member, atomic) in spread_type.types.iter().enumerate() {
            let elements = match atomic {
                TAtomic::Array(TArray::List(list)) => list.known_elements.as_deref(),
                _ => None,
            };

            for (index, (optional, value)) in merged.iter_mut() {
                match elements.and_then(|elements| elements.get(index)) {
                    Some((element_optional, element_value)) => {
                        *optional |= *element_optional;
                        *value = combine(value, element_value);
                    }
                    None => *optional = true,
                }
            }

            for (index, (element_optional, element_value)) in elements.into_iter().flatten() {
                merged.entry(*index).or_insert_with(|| (*element_optional || member > 0, element_value.clone()));
            }
        }

        let mut list = TList::new(Arc::new(get_never()));
        list.non_empty = merged.values().any(|(optional, _)| !optional);
        list.known_elements = (!merged.is_empty()).then(|| merged.into());

        return Some(TUnion::from_atomic(TAtomic::Array(TArray::List(list))));
    }

    if spread_type
        .types
        .iter()
        .all(|atomic| matches!(atomic, TAtomic::Array(TArray::List(_))) || atomic.is_empty_array())
    {
        let mut element_type: Option<TUnion> = None;
        let mut non_empty = true;
        for atomic in spread_type.types.iter() {
            let TAtomic::Array(TArray::List(list)) = atomic else {
                non_empty = false;
                continue;
            };

            non_empty &= list.non_empty;
            let values = std::iter::once(list.element_type.as_ref())
                .chain(list.known_elements.iter().flat_map(|elements| elements.values().map(|(_, value)| value)));
            for value in values.filter(|value| !value.is_never()) {
                element_type = Some(match element_type {
                    Some(existing) => combine(&existing, value),
                    None => value.clone(),
                });
            }
        }

        let mut list = TList::new(Arc::new(element_type.unwrap_or_else(get_never)));
        list.non_empty = non_empty;

        return Some(TUnion::from_atomic(TAtomic::Array(TArray::List(list))));
    }

    None
}

/// What spreading `atomic` reads: a template stands for its bound, or for the iterable it is intersected with.
fn collect_spread_atomics<'atomic>(
    atomic: &'atomic TAtomic,
    codebase: &CodebaseMetadata,
    spread_atomics: &mut Vec<&'atomic TAtomic>,
) {
    let TAtomic::GenericParameter(parameter) = atomic else {
        spread_atomics.push(atomic);
        return;
    };

    if let Some(iterable) = parameter
        .intersection_types
        .iter()
        .flatten()
        .find(|intersection| get_iterable_parameters(intersection, codebase).is_some())
    {
        spread_atomics.push(iterable);
        return;
    }

    for bound in parameter.constraint.types.iter() {
        collect_spread_atomics(bound, codebase, spread_atomics);
    }
}

fn handle_variadic_array_element<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    array_creation_info: &mut ArrayCreationInfo,
    variadic_array_element: &VariadicArrayElement<'arena>,
    variadic_array_element_type: &TUnion,
) where
    A: Arena,
{
    let mut all_non_empty = true;
    array_creation_info.from_docblock |= variadic_array_element_type.from_docblock();

    let merged_members =
        merge_spread_members(variadic_array_element_type, context.codebase, context.settings.combiner_options());
    let variadic_array_element_type = merged_members.as_ref().unwrap_or(variadic_array_element_type);

    let mut spread_atomics: Vec<&TAtomic> = Vec::with_capacity(variadic_array_element_type.types.len());
    for atomic in variadic_array_element_type.types.iter() {
        collect_spread_atomics(atomic, context.codebase, &mut spread_atomics);
    }

    // The members of a union are alternatives: an item one member has may be missing from what another gives.
    let is_alternative = spread_atomics.len() > 1;
    for atomic_type in spread_atomics {
        if atomic_type.is_null()
            && variadic_array_element_type.ignore_nullable_issues()
            && !variadic_array_element_type.is_null()
        {
            continue;
        }

        let mut rest_int_start = 0;
        let specialized;
        let (key_type, value_type) = match atomic_type {
            TAtomic::Array(array_type) => match array_type {
                TArray::Keyed(keyed_data) => {
                    array_creation_info.spreads_key_template |= keyed_data.get_key_template().is_some();
                    specialized = keyed_data.specialize(None, context.codebase);
                    let keyed_data = specialized.as_ref();
                    let has_required_known_item = keyed_data
                        .known_items
                        .as_ref()
                        .is_some_and(|items| items.values().any(|(optional, _)| !optional));
                    let rest_has_int_keys = keyed_data.parameters.as_ref().is_some_and(|(key_type, _)| {
                        key_type.has_int() || key_type.has_array_key() || key_type.is_mixed()
                    });
                    if let Some(known_items) = &keyed_data.known_items {
                        if rest_has_int_keys && let Some((_, parameter_value)) = &keyed_data.parameters {
                            array_creation_info.push_optional_unkeyed(parameter_value.types.iter().cloned());
                        }

                        let mut int_values =
                            known_items.iter().filter(|(key, _)| key.is_integer()).map(|(_, (_, value))| value);
                        let unordered_int_value = match (int_values.next(), int_values.next()) {
                            (Some(first), Some(second)) => Some(int_values.fold(
                                combine_union_types(
                                    first,
                                    second,
                                    context.codebase,
                                    context.settings.combiner_options(),
                                ),
                                |values, value| {
                                    combine_union_types(
                                        &values,
                                        value,
                                        context.codebase,
                                        context.settings.combiner_options(),
                                    )
                                },
                            )),
                            _ => None,
                        };

                        for (key, (possibly_undefined, value_type)) in known_items.iter() {
                            let possibly_undefined = &(*possibly_undefined || is_alternative);
                            let value_type = match &unordered_int_value {
                                Some(int_value) if key.is_integer() => int_value,
                                _ => value_type,
                            };

                            let new_offset_key = match key {
                                ArrayKey::Integer(_)
                                    if *possibly_undefined
                                        || rest_has_int_keys
                                        || !array_creation_info.known_int_offset =>
                                {
                                    array_creation_info.push_unkeyed_int(value_type, *possibly_undefined);

                                    continue;
                                }
                                ArrayKey::Integer(_) => {
                                    if array_creation_info.int_offset == i64::MAX {
                                        report_unpacked_int_key_overflow(context, variadic_array_element.span());

                                        continue;
                                    }

                                    array_creation_info.int_offset += 1;
                                    array_creation_info
                                        .item_key_atomic_types
                                        .push(TAtomic::Scalar(TScalar::literal_int(array_creation_info.int_offset)));

                                    ArrayKey::Integer(array_creation_info.int_offset)
                                }
                                ArrayKey::String(string_key) => {
                                    array_creation_info.is_list = false;
                                    array_creation_info
                                        .item_key_atomic_types
                                        .push(TAtomic::Scalar(TScalar::String(TString::known_literal(*string_key))));
                                    ArrayKey::String(*string_key)
                                }
                                ArrayKey::ClassLikeConstant { .. } if *possibly_undefined => continue,
                                ArrayKey::ClassLikeConstant { .. } => {
                                    // unresolved class-like constant key; treat as opaque
                                    array_creation_info.is_list = false;
                                    *key
                                }
                            };

                            match array_creation_info.property_types.get_mut(&new_offset_key) {
                                Some((_, existing)) if *possibly_undefined => {
                                    *existing = combine_union_types(
                                        existing,
                                        value_type,
                                        context.codebase,
                                        context.settings.combiner_options(),
                                    );
                                }
                                _ => {
                                    let mut value_type = value_type.clone();
                                    if *possibly_undefined && let ArrayKey::String(string_key) = new_offset_key {
                                        let key = TUnion::from_atomic(TAtomic::Scalar(TScalar::String(
                                            TString::known_literal(string_key),
                                        )));

                                        for (key_bound, earlier_value) in &array_creation_info.unknown_key_values {
                                            if union_comparator::can_be_identical(context.codebase, &key, key_bound) {
                                                value_type = combine_union_types(
                                                    &value_type,
                                                    earlier_value,
                                                    context.codebase,
                                                    context.settings.combiner_options(),
                                                );
                                            }
                                        }
                                    }

                                    array_creation_info
                                        .property_types
                                        .insert(new_offset_key, (*possibly_undefined, value_type));
                                }
                            }

                            if new_offset_key.is_integer() {
                                array_creation_info.array_keys.insert(new_offset_key);
                            } else {
                                array_creation_info.known_non_list = true;
                            }
                        }
                    }

                    if let Some((parameter_key, parameter_value)) = &keyed_data.parameters {
                        array_creation_info.can_create_objectlike = false;
                        if array_creation_info.known_int_offset {
                            rest_int_start = array_creation_info.int_offset.saturating_add(1);
                        }

                        if rest_has_int_keys {
                            if !is_alternative && keyed_data.non_empty && !has_required_known_item {
                                array_creation_info.push_guaranteed_unkeyed(parameter_value.types.iter().cloned());
                            } else {
                                array_creation_info.push_optional_unkeyed(parameter_value.types.iter().cloned());
                            }
                        }

                        let key_bound = TUnion::from_vec(
                            parameter_key
                                .types
                                .iter()
                                .flat_map(|atomic| match atomic {
                                    TAtomic::GenericParameter(parameter) => parameter.constraint.types.to_vec(),
                                    atomic => vec![atomic.clone()],
                                })
                                .collect(),
                        );

                        array_creation_info.unknown_key_values.push((key_bound.clone(), (**parameter_value).clone()));

                        for (property_key, (_, property_type)) in &mut array_creation_info.property_types {
                            let ArrayKey::String(string_key) = property_key else {
                                continue;
                            };

                            if union_comparator::can_expression_types_be_identical(
                                context.codebase,
                                &TUnion::from_atomic(TAtomic::Scalar(TScalar::String(TString::known_literal(
                                    *string_key,
                                )))),
                                &key_bound,
                                false,
                                false,
                            ) {
                                *property_type = combine_union_types(
                                    property_type,
                                    parameter_value,
                                    context.codebase,
                                    context.settings.combiner_options(),
                                );
                            }
                        }
                    }

                    // Update non-empty status
                    if !keyed_data.non_empty {
                        all_non_empty = false;
                    }

                    match keyed_data.get_generic_parameters() {
                        Some(parameters) => (Some(Cow::Borrowed(parameters.0)), Cow::Borrowed(parameters.1)),
                        None => {
                            continue;
                        }
                    }
                }
                TArray::List(list_data) => {
                    let has_required_known_element = list_data
                        .known_elements
                        .as_ref()
                        .is_some_and(|elements| elements.values().any(|(optional, _)| !optional));

                    if let Some(known_elements) = &list_data.known_elements {
                        for (possibly_undefined, value_type) in known_elements.values() {
                            let possibly_undefined = &(*possibly_undefined || is_alternative);
                            if *possibly_undefined || !array_creation_info.known_int_offset {
                                array_creation_info.push_unkeyed_int(value_type, *possibly_undefined);

                                continue;
                            }

                            if array_creation_info.int_offset == i64::MAX {
                                report_unpacked_int_key_overflow(context, variadic_array_element.span());

                                continue;
                            }

                            array_creation_info.int_offset += 1;
                            let new_key = ArrayKey::Integer(array_creation_info.int_offset);
                            array_creation_info.array_keys.insert(new_key);
                            array_creation_info
                                .item_key_atomic_types
                                .push(TAtomic::Scalar(TScalar::literal_int(array_creation_info.int_offset)));
                            array_creation_info.property_types.insert(new_key, (false, value_type.clone()));
                        }
                    }

                    if list_data.known_count.is_none() {
                        let element_type = list_data.get_element_type();
                        if !is_alternative && list_data.non_empty && !has_required_known_element {
                            array_creation_info.push_guaranteed_unkeyed(element_type.types.iter().cloned());
                        } else if !element_type.is_never() {
                            array_creation_info.push_optional_unkeyed(element_type.types.iter().cloned());
                        } else {
                            array_creation_info.known_int_offset = false;
                        }
                    }

                    if !list_data.non_empty {
                        all_non_empty = false;
                    }

                    (None, Cow::Borrowed(list_data.get_element_type()))
                }
            },
            atomic => {
                all_non_empty = false;

                let Some((iterable_key, iterable_value)) = get_iterable_parameters(atomic, context.codebase) else {
                    array_creation_info.can_create_objectlike = false;
                    array_creation_info.is_list = false;
                    array_creation_info.push_optional_unkeyed(std::iter::once(TAtomic::Mixed(TMixed::new())));
                    array_creation_info.item_key_atomic_types.push(TAtomic::Scalar(TScalar::ArrayKey));
                    array_creation_info.item_value_atomic_types.push(TAtomic::Mixed(TMixed::new()));

                    context.collector.report_with_code(
                        IssueCode::InvalidArrayElement,
                        Issue::error(format!(
                            "Cannot use spread operator on non-iterable type `{}`.",
                            atomic.get_id()
                        ))
                        .with_annotation(
                            Annotation::primary(variadic_array_element.span())
                                .with_message("Spread operator requires an iterable type.")
                        )
                        .with_note(
                            "The spread operator (`...`) can only be used with arrays or objects implementing the `Traversable` interface."
                        )
                        .with_help("Consider using an array or a traversable object."),
                    );

                    continue;
                };

                if iterable_value.is_never() {
                    continue;
                }

                array_creation_info.can_create_objectlike = false;
                if array_creation_info.known_int_offset {
                    rest_int_start = array_creation_info.int_offset.saturating_add(1);
                }

                array_creation_info.push_optional_unkeyed(iterable_value.types.iter().cloned());

                (Some(Cow::Owned(iterable_key)), Cow::Owned(iterable_value))
            }
        };

        if value_type.is_never() {
            continue;
        }

        if let Some(mut key_type) = key_type {
            if key_type.is_never() {
                continue;
            }

            let is_string_key = union_comparator::is_contained(context.codebase, &key_type, &get_string());

            let is_array_key_key =
                is_string_key || union_comparator::is_contained(context.codebase, &key_type, &get_arraykey());

            if is_string_key {
                array_creation_info.is_list = false;
            }

            if !is_array_key_key {
                context.collector.report_with_code(
                    IssueCode::InvalidArrayElementKey,
                    Issue::error(format!(
                        "Cannot use spread operator on an iterable with key type `{}`.",
                        key_type.get_id()
                    ))
                    .with_annotation(
                        Annotation::primary(variadic_array_element.span())
                            .with_message("Spread operator requires an iterable type with array-key keys.")
                    )
                    .with_note(
                        "The spread operator (`...`) can only be used with arrays or objects implementing the `Traversable` interface that have keys of type `array-key`."
                    )
                    .with_help("Consider using an array or a traversable object with appropriate key types.")
                );

                let accepted_keys: Vec<TAtomic> = key_type
                    .types
                    .iter()
                    .filter_map(|atomic| match atomic {
                        TAtomic::Scalar(
                            TScalar::ArrayKey | TScalar::Integer(_) | TScalar::String(_) | TScalar::ClassLikeString(_),
                        ) => Some(atomic.clone()),
                        TAtomic::Mixed(_) | TAtomic::Scalar(TScalar::Generic) => {
                            Some(TAtomic::Scalar(TScalar::ArrayKey))
                        }
                        _ => None,
                    })
                    .collect();

                if accepted_keys.is_empty() {
                    continue;
                }

                if !accepted_keys.iter().all(TAtomic::is_int) {
                    array_creation_info.is_list = false;
                }

                key_type = Cow::Owned(TUnion::from_vec(accepted_keys));
            }

            for (k, v) in &mut array_creation_info.property_types {
                if k.is_integer() {
                    continue;
                }

                let prop_key = k.to_union();

                if is_contained_by(
                    context.codebase,
                    &prop_key,
                    &key_type,
                    false,
                    false,
                    false,
                    &mut ComparisonResult::new(),
                ) {
                    let new_prop_val =
                        combine_union_types(&v.1, &value_type, context.codebase, context.settings.combiner_options());

                    *v = (v.0, new_prop_val);
                }
            }

            let renumbered_int = TAtomic::Scalar(TScalar::Integer(TInteger::From(rest_int_start)));
            for atomic in key_type.types.iter() {
                match atomic {
                    TAtomic::Scalar(TScalar::Integer(_)) => {
                        array_creation_info.item_key_atomic_types.push(renumbered_int.clone());
                    }
                    TAtomic::Scalar(TScalar::ArrayKey) => {
                        array_creation_info.item_key_atomic_types.push(TAtomic::Scalar(TScalar::string()));
                        array_creation_info.item_key_atomic_types.push(renumbered_int.clone());
                    }
                    _ => array_creation_info.item_key_atomic_types.push(atomic.clone()),
                }
            }
        }

        array_creation_info.item_value_atomic_types.extend(value_type.into_owned().types.into_owned());
    }

    if all_non_empty {
        array_creation_info.can_be_empty = false;
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = array_literal_empty_square_brackets,
        code = indoc! {"
            <?php

            /**
             * @param array{} $_arr
             */
            function expect_empty_array(array $_arr): void {}

            $empty1 = [];
            expect_empty_array($empty1);
        "}
    }

    test_analysis! {
        name = array_literal_empty_array_keyword,
        code = indoc! {"
            <?php

            /**
             * @param array{} $_arr
             */
            function expect_empty_array(array $_arr): void {}

            $empty2 = array();
            expect_empty_array($empty2);
        "}
    }

    test_analysis! {
        name = array_literal_literal_int_keys_as_list,
        code = indoc! {r#"
            <?php

            /**
             * @param list<string> $_arr
             */
            function expect_list_of_strings(array $_arr): void {}

            $arr = [0 => "a", 1 => "b"];
            expect_list_of_strings($arr);
        "#}
    }

    test_analysis! {
        name = array_literal_literal_string_keys,
        code = indoc! {r#"
            <?php

            /**
             * @param array{"name": string, "age": int} $_arr
             */
            function expect_shape_person(array $_arr): void {}

            $arr = ["name" => "Alice", "age" => 30];
            expect_shape_person($arr);
        "#}
    }

    test_analysis! {
        name = array_literal_numeric_string_keys_coerced_to_int,
        code = indoc! {r#"
            <?php

            /**
             * @param array{123: bool, 456: bool} $_arr
             */
            function expect_numeric_string_keys(array $_arr): void {}

            $arr = ["123" => true, "456" => false];
            expect_numeric_string_keys($arr);
        "#}
    }

    test_analysis! {
        name = array_literal_null_key_becomes_empty_string,
        code = indoc! {r#"
            <?php

            /**
             * @param array{"": string} $_arr
             */
            function expect_null_key(array $_arr): void {}

            $arr = [null => "val_for_empty_string_key"];
            expect_null_key($arr);
        "#}
    }

    test_analysis! {
        name = array_literal_bool_keys_coerced_to_int,
        code = indoc! {r#"
            <?php

            /**
             * @param array{1: string, 0: string} $_arr
             */
            function expect_bool_keys(array $_arr): void {}

            $arr = [true => "is_true", false => "is_false"];
            expect_bool_keys($arr);
        "#}
    }

    test_analysis! {
        name = array_literal_float_keys_truncated_to_int,
        code = indoc! {r#"
            <?php

            /**
             * @param array{1: string, 2: string} $_arr
             */
            function expect_float_keys(array $_arr): void {}

            $arr = [1.7 => "val1", 2.0 => "val2"];
            expect_float_keys($arr);
        "#},
        issues = [IssueCode::ImplicitFloatToIntCast]
    }

    test_analysis! {
        name = array_literal_duplicate_literal_int_key,
        code = indoc! {"
            <?php

            /**
             * @param array{0: string} $_arr
             */
            function expect_single_string_at_0(array $_arr):void{}

            $arr = [0 => 'a', 0 => 'b'];
            expect_single_string_at_0($arr);
        "},
        issues = [IssueCode::DuplicateArrayKey]
    }

    test_analysis! {
        name = array_literal_duplicate_literal_string_key,
        code = indoc! {r#"
            <?php

            /**
             * @param array{"k":string} $_arr
             */
            function expect_k_string(array $_arr):void{}

            $arr = ["k" => 'a', "k" => 'b'];
            expect_k_string($arr);
        "#},
        issues = [IssueCode::DuplicateArrayKey]
    }

    test_analysis! {
        name = array_literal_duplicate_coerced_key,
        code = indoc! {"
            <?php

            /**
             * @param array{1:string} $_arr
             */
            function expect_one_string(array $_arr):void{}

            $arr = [true => 'a', 1 => 'b']; // true becomes 1, so '1' is duplicated
            expect_one_string($arr);
        "},
        issues = [IssueCode::DuplicateArrayKey]
    }

    test_analysis! {
        name = array_literal_simple_list_implicit_keys,
        code = indoc! {r#"
            <?php

            /** @param list<string> $_arr */
            function expect_list_of_strings(array $_arr): void {}

            $arr = ["alpha", "beta", "gamma"];
            expect_list_of_strings($arr);
        "#}
    }

    test_analysis! {
        name = array_literal_mixed_implicit_explicit_keys_maintaining_list,
        code = indoc! {r#"
            <?php

            /** @param array{0: string, 1: string, 2: string} $_arr */
            function expect_shape_list_three_strings(array $_arr): void {}

            $arr = [0 => "a", "b", 2 => "c"];
            expect_shape_list_three_strings($arr);
        "#}
    }

    test_analysis! {
        name = array_literal_mixed_implicit_explicit_keys_breaking_list,
        code = indoc! {r#"
            <?php

            /** @param array<array-key, string> $_arr */
            function expect_general_keyed_array_string_values(array $_arr): void {}

            $arr = ["key" => "a", "b"]; // "b" gets key 0, becomes keyed array
            expect_general_keyed_array_string_values($arr);
        "#}
    }

    test_analysis! {
        name = array_literal_spread_empty_array,
        code = indoc! {"
            <?php

            /** @param array{} $_arr */
            function expect_empty_array(array $_arr): void {}

            $empty = [];
            $arr = [...$empty];
            expect_empty_array($arr);
        "}
    }

    test_analysis! {
        name = array_literal_spread_list,
        code = indoc! {r#"
            <?php

            /** @param list<string> $_arr */
            function expect_list_of_strings(array $_arr): void {}

            $list = ["a", "b"];
            $arr = [...$list, "c"];
            expect_list_of_strings($arr); // Expects list<string>
        "#}
    }

    test_analysis! {
        name = array_literal_spread_keyed_array,
        code = indoc! {r#"
            <?php

            /** @param array<string, int> $_arr */
            function expect_map_string_to_int(array $_arr): void {}

            $keyed = ["x" => 1, "y" => 2];
            $arr = [...$keyed, "z" => 3];
            expect_map_string_to_int($arr);
        "#}
    }

    test_analysis! {
        name = array_literal_spread_non_iterable_int,
        code = indoc! {"
            <?php

            /** @param array<array-key, mixed> $_arr */
            function expect_empty_array(array $_arr): void {}

            $num = 123;
            $arr = [...$num];
            expect_empty_array($arr);
        "},
        issues = [IssueCode::InvalidArrayElement]
    }

    test_analysis! {
        name = array_literal_missing_element,
        code = indoc! {"
            <?php

            $arr = [1, , 3];
        "},
        issues = [IssueCode::InvalidArrayElement]
    }

    test_analysis! {
        name = array_literal_results_in_list_type,
        code = indoc! {"
            <?php

            /** @param list<int> $_arr */
            function expect_list_of_ints(array $_arr): void {}

            $arr = [10, 20, 30];
            expect_list_of_ints($arr);
        "}
    }

    test_analysis! {
        name = array_literal_results_in_keyed_array_string_keys,
        code = indoc! {r#"
            <?php

            /** @param array<string, bool> $_arr */
            function expect_map_string_to_bool(array $_arr): void {}

            $arr = ["a" => true, "b" => false];
            expect_map_string_to_bool($arr);
        "#}
    }

    test_analysis! {
        name = array_literal_results_in_keyed_array_mixed_keys,
        code = indoc! {r#"
            <?php

            /** @param array<array-key, int> $_arr */
            function expect_general_keyed_array_int_values(array $_arr): void {}

            $arr = [0 => 1, "a" => 2, 1 => 3];
            expect_general_keyed_array_int_values($arr);
        "#}
    }

    test_analysis! {
        name = list_array_comparison,
        code = indoc! {"
            <?php

            /**
             * @return array{0: 1, 1: 2, 2: 3, 3: 4, 4: 5}
             */
            function x(): array {
               exit();
            }

            /**
             * @param list<1|2|3|4|5> $_list
             */
            function take_list_ints(array $_list): void {
            }

            $list = x();
            take_list_ints($list);
        "}
    }

    test_analysis! {
        name = create_array_using_generic_key,
        code = indoc! {"
            <?php

            /**
             * @template K of array-key
             * @template V
             *
             * @param K $k
             * @param V $v
             *
             * @return non-empty-array<K, V>
             */
            function create_array($k, $v): array {
                return [$k => $v];
            }
        "},
    }
}
