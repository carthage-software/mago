use mago_allocator::Arena;
use mago_php_version::PHPVersion;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::LazyLock;

use mago_names::ResolvedNames;
use mago_names::scope::NamespaceScope;
use mago_span::HasPosition;
use mago_span::HasSpan;
use mago_syntax::cst::Access;
use mago_syntax::cst::Array;
use mago_syntax::cst::ArrayElement;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::ClassConstantAccess;
use mago_syntax::cst::ClassLikeConstantSelector;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Conditional;
use mago_syntax::cst::Construct;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Identifier;
use mago_syntax::cst::LegacyArray;
use mago_syntax::cst::Literal;
use mago_syntax::cst::MagicConstant;
use mago_syntax::cst::StringPart;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax_core::utils::parse_literal_integer_as_float;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::ascii_lowercase_constant_name_word;
use mago_word::concat_word;
use mago_word::word;

use crate::flags::attribute::AttributeFlags;
use crate::identifier::function_like::FunctionLikeIdentifier;
use crate::metadata::class_like_constant::ClassLikeConstantMetadata;
use crate::metadata::constant::ConstantMetadata;
use crate::scanner::Context;
use crate::ttype::TType;
use crate::ttype::TypeRef;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::array::key::ArrayKey;
use crate::ttype::atomic::array::keyed::TKeyedArray;
use crate::ttype::atomic::array::list::TList;
use crate::ttype::atomic::callable::TCallable;
use crate::ttype::atomic::derived::TDerived;
use crate::ttype::atomic::derived::index_access::TIndexAccess;
use crate::ttype::atomic::derived::value_of::TValueOf;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::named::TNamedObject;
use crate::ttype::atomic::reference::TGlobalReferenceSelector;
use crate::ttype::atomic::reference::TReference;
use crate::ttype::atomic::reference::TReferenceMemberSelector;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
use crate::ttype::atomic::scalar::float::TFloat;
use crate::ttype::atomic::scalar::int::TInteger;
use crate::ttype::atomic::scalar::string::TString;
use crate::ttype::atomic::scalar::string::TStringCasing;
use crate::ttype::atomic::scalar::string::TStringLiteral;
use crate::ttype::get_arraykey;
use crate::ttype::get_bool;
use crate::ttype::get_empty_string;
use crate::ttype::get_false;
use crate::ttype::get_float;
use crate::ttype::get_int;
use crate::ttype::get_int_or_float;
use crate::ttype::get_int_range;
use crate::ttype::get_literal_float;
use crate::ttype::get_literal_int;
use crate::ttype::get_literal_string;
use crate::ttype::get_mixed;
use crate::ttype::get_mixed_keyed_array;
use crate::ttype::get_never;
use crate::ttype::get_non_empty_string;
use crate::ttype::get_non_negative_int;
use crate::ttype::get_null;
use crate::ttype::get_object;
use crate::ttype::get_open_resource;
use crate::ttype::get_positive_int;
use crate::ttype::get_string;
use crate::ttype::get_true;
use crate::ttype::get_void;
use crate::ttype::union::TUnion;
use crate::ttype::wrap_atomic;
use crate::utils::php_integer_power;
use crate::utils::str_is_numeric;

/// Returns the type for a predefined literal constant, if known.
///
/// These constants (`true`, `false`, `null`) are parsed as `Literal` nodes when bare,
/// but become `ConstantAccess` nodes when accessed via FQN (e.g. `\true`).
#[inline]
#[must_use]
pub fn get_literal_constant_type(name: &[u8]) -> Option<TUnion> {
    let name = name.trim_prefix(b"\\");

    if name.eq_ignore_ascii_case(b"true") {
        Some(get_true())
    } else if name.eq_ignore_ascii_case(b"false") {
        Some(get_false())
    } else if name.eq_ignore_ascii_case(b"null") {
        Some(get_null())
    } else {
        None
    }
}

/// Returns the expression inside any number of parentheses.
#[inline]
#[must_use]
pub(crate) fn unwrap_parens<'expr, 'arena>(mut expression: &'expr Expression<'arena>) -> &'expr Expression<'arena> {
    while let Expression::Parenthesized(p) = expression {
        expression = p.expression;
    }
    expression
}

/// Checks whether an expression is the `null` literal, also when written as `\null` or in parentheses.
#[inline]
#[must_use]
pub(crate) fn is_null_literal(expression: &Expression<'_>) -> bool {
    match unwrap_parens(expression) {
        Expression::Literal(Literal::Null(_)) => true,
        Expression::ConstantAccess(access) => {
            get_literal_constant_type(access.name.value()).is_some_and(|constant_type| constant_type.is_null())
        }
        _ => false,
    }
}

/// Returns the platform-aware type for a predefined constant, if known.
///
/// These constants have values that vary across platforms (e.g. 32-bit vs 64-bit),
/// so their types should be ranges or unions rather than host-specific literals.
#[inline]
pub fn get_platform_constant_type(name: &[u8], php_version: PHPVersion) -> Option<TUnion> {
    static DIR_SEPARATOR_SLICE: LazyLock<[TAtomic; 2]> = LazyLock::new(|| {
        [
            TAtomic::Scalar(TScalar::String(TString {
                literal: Some(TStringLiteral::Value(word("/"))),
                is_numeric: false,
                is_truthy: true,
                is_non_empty: true,
                is_callable: false,
                casing: TStringCasing::Lowercase,
                is_decimal_int: None,
            })),
            TAtomic::Scalar(TScalar::String(TString {
                literal: Some(TStringLiteral::Value(word("\\"))),
                is_numeric: false,
                is_truthy: true,
                is_non_empty: true,
                is_callable: false,
                casing: TStringCasing::Lowercase,
                is_decimal_int: None,
            })),
        ]
    });

    const PHP_INT_MAX_SLICE: &[TAtomic] = &[
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(i64::MAX))),
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(i32::MAX as i64))),
    ];

    const PHP_INT_MIN_SLICE: &[TAtomic] = &[
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(i64::MIN))),
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(i32::MIN as i64))),
    ];

    const PHP_MAJOR_VERSION_ATOMIC: &TAtomic = &TAtomic::Scalar(TScalar::Integer(TInteger::Range(8, 9)));
    const PHP_ZTS_ATOMIC: &TAtomic = &TAtomic::Scalar(TScalar::Integer(TInteger::Range(0, 1)));
    const PHP_DEBUG_ATOMIC: &TAtomic = &TAtomic::Scalar(TScalar::Integer(TInteger::Range(0, 1)));
    const PHP_INT_SIZE_SLICE: &[TAtomic] = &[
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(4))),
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(8))),
    ];
    const PHP_WINDOWS_VERSION_MAJOR_ATOMIC: &TAtomic = &TAtomic::Scalar(TScalar::Integer(TInteger::Range(4, 6)));
    const PHP_WINDOWS_VERSION_MINOR_SLICE: &[TAtomic] = &[
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(0))),
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(1))),
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(2))),
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(10))),
        TAtomic::Scalar(TScalar::Integer(TInteger::Literal(90))),
    ];

    let name = name.trim_prefix(b"\\");

    match name {
        b"PHP_MAXPATHLEN"
        | b"PHP_WINDOWS_VERSION_BUILD"
        | b"LIBXML_VERSION"
        | b"OPENSSL_VERSION_NUMBER"
        | b"PHP_FLOAT_DIG" => Some(get_int()),
        b"PHP_EXTRA_VERSION" => Some(get_string()),
        b"PHP_BUILD_DATE"
        | b"PEAR_EXTENSION_DIR"
        | b"PEAR_INSTALL_DIR"
        | b"PHP_BINARY"
        | b"PHP_BINDIR"
        | b"PHP_CONFIG_FILE_PATH"
        | b"PHP_CONFIG_FILE_SCAN_DIR"
        | b"PHP_DATADIR"
        | b"PHP_EXTENSION_DIR"
        | b"PHP_LIBDIR"
        | b"PHP_LOCALSTATEDIR"
        | b"PHP_MANDIR"
        | b"PHP_OS"
        | b"PHP_OS_FAMILY"
        | b"PHP_PREFIX"
        | b"PHP_EOL"
        | b"PATH_SEPARATOR"
        | b"PHP_VERSION"
        | b"PHP_SAPI"
        | b"PHP_SYSCONFDIR"
        | b"PASSWORD_ARGON2_PROVIDER"
        | b"ICONV_IMPL"
        | b"LIBXML_DOTTED_VERSION"
        | b"LIBXML_LOADED_VERSION"
        | b"ICONV_VERSION"
        | b"OPENSSL_VERSION_TEXT"
        | b"GD_VERSION"
        | b"INTL_ICU_VERSION"
        | b"LIBZIP_VERSION"
        | b"MB_ONIGURUMA_VERSION"
        | b"SODIUM_LIBRARY_VERSION"
        | b"PCRE_VERSION" => Some(get_non_empty_string()),
        b"STDIN" | b"STDOUT" | b"STDERR" => Some(get_open_resource()),
        b"INF" => Some(get_literal_float(f64::INFINITY)),
        b"NAN" => Some(get_literal_float(f64::NAN)),
        b"PHP_VERSION_ID" => Some(get_positive_int()),
        b"PHP_RELEASE_VERSION" | b"PHP_MINOR_VERSION" => Some(get_non_negative_int()),
        b"PHP_MAJOR_VERSION" => Some(TUnion::from_single(Cow::Borrowed(PHP_MAJOR_VERSION_ATOMIC))),
        b"PHP_ZTS" | b"PHP_DEBUG" if php_version >= PHPVersion::PHP84 => Some(get_bool()),
        b"PHP_ZTS" => Some(TUnion::from_single(Cow::Borrowed(PHP_ZTS_ATOMIC))),
        b"PHP_DEBUG" => Some(TUnion::from_single(Cow::Borrowed(PHP_DEBUG_ATOMIC))),
        b"PHP_INT_SIZE" => Some(TUnion::new(Cow::Borrowed(PHP_INT_SIZE_SLICE))),
        b"PHP_WINDOWS_VERSION_MAJOR" => Some(TUnion::from_single(Cow::Borrowed(PHP_WINDOWS_VERSION_MAJOR_ATOMIC))),
        b"DIRECTORY_SEPARATOR" => Some(TUnion::new(Cow::Borrowed(DIR_SEPARATOR_SLICE.as_slice()))),
        b"PHP_INT_MAX" => Some(TUnion::new(Cow::Borrowed(PHP_INT_MAX_SLICE))),
        b"PHP_INT_MIN" => Some(TUnion::new(Cow::Borrowed(PHP_INT_MIN_SLICE))),
        b"PHP_WINDOWS_VERSION_MINOR" => Some(TUnion::new(Cow::Borrowed(PHP_WINDOWS_VERSION_MINOR_SLICE))),
        _ => None,
    }
}

#[inline]
pub(super) fn infer<'arena, A>(
    context: &Context<'_, 'arena, A>,
    scope: &NamespaceScope,
    expression: &'arena Expression<'arena>,
    enclosing_class: Option<Word>,
) -> Option<TUnion>
where
    A: Arena,
{
    infer_with_constant_sources(context, scope, expression, enclosing_class, None, None)
}

#[inline]
pub(super) fn infer_with_constants<'arena, A>(
    context: &Context<'_, 'arena, A>,
    scope: &NamespaceScope,
    expression: &'arena Expression<'arena>,
    enclosing_class: Option<Word>,
    constants: Option<&WordMap<ConstantMetadata>>,
) -> Option<TUnion>
where
    A: Arena,
{
    infer_with_constant_sources(context, scope, expression, enclosing_class, constants, None)
}

#[inline]
pub(super) fn infer_with_class_constants<'arena, A>(
    context: &Context<'_, 'arena, A>,
    scope: &NamespaceScope,
    expression: &'arena Expression<'arena>,
    enclosing_class: Option<Word>,
    constants: Option<&WordMap<ConstantMetadata>>,
    class_constants: &WordMap<ClassLikeConstantMetadata>,
) -> Option<TUnion>
where
    A: Arena,
{
    infer_with_constant_sources(context, scope, expression, enclosing_class, constants, Some(class_constants))
}

#[inline]
fn infer_with_constant_sources<'arena, A>(
    context: &Context<'_, 'arena, A>,
    scope: &NamespaceScope,
    expression: &'arena Expression<'arena>,
    enclosing_class: Option<Word>,
    constants: Option<&WordMap<ConstantMetadata>>,
    class_constants: Option<&WordMap<ClassLikeConstantMetadata>>,
) -> Option<TUnion>
where
    A: Arena,
{
    match expression {
        Expression::MagicConstant(magic_constant) => Some(match magic_constant {
            MagicConstant::Line(_) => {
                get_literal_int(i64::from(context.file.line_number(magic_constant.start_position().offset())) + 1)
            }
            MagicConstant::File(_) => {
                if let Some(path) = context.file.path.as_deref().and_then(|p| p.to_str()) {
                    get_literal_string(word(path))
                } else {
                    get_non_empty_string()
                }
            }
            MagicConstant::Directory(_) => {
                if let Some(path) = context.file.path.as_deref().and_then(|p| p.parent()).and_then(|p| p.to_str()) {
                    get_literal_string(word(path))
                } else {
                    get_non_empty_string()
                }
            }
            MagicConstant::Namespace(_) => {
                if let Some(namespace_name) = scope.namespace_name() {
                    get_literal_string(word(namespace_name))
                } else {
                    get_empty_string()
                }
            }
            MagicConstant::Trait(_) => get_string(),
            MagicConstant::Class(_) => get_string(),
            MagicConstant::Function(_) | MagicConstant::Method(_) => get_string(),
            MagicConstant::Property(_) => get_string(),
        }),
        Expression::Literal(literal) => match literal {
            Literal::String(literal_string) => {
                Some(match literal_string.value {
                    Some(value) => {
                        if value.is_empty() {
                            get_empty_string()
                        } else if value.len() < 1000 {
                            wrap_atomic(TAtomic::Scalar(TScalar::String(TString::known_literal(word(value)))))
                        } else {
                            wrap_atomic(TAtomic::Scalar(TScalar::String(TString::unspecified_literal_with_props(
                                str_is_numeric(value),
                                true,  // truthy
                                true,  // not empty
                                false, // callable, we can't tell here.
                                if value.iter().all(|b| b.is_ascii_lowercase() || !b.is_ascii_alphabetic()) {
                                    TStringCasing::Lowercase
                                } else if value.iter().all(|b| b.is_ascii_uppercase() || !b.is_ascii_alphabetic()) {
                                    TStringCasing::Uppercase
                                } else {
                                    TStringCasing::Unspecified
                                },
                            ))))
                        }
                    }
                    None => get_string(),
                })
            }
            Literal::Integer(literal_integer) => Some(match literal_integer.value {
                Some(value) => match i64::try_from(value) {
                    Ok(value) => get_literal_int(value),
                    Err(_) => {
                        get_literal_float(parse_literal_integer_as_float(literal_integer.raw).unwrap_or(value as f64))
                    }
                },
                None => get_int_or_float(),
            }),
            Literal::Float(literal_float) => Some(TUnion::from_single(Cow::Owned(TAtomic::Scalar(TScalar::Float(
                TFloat::literal(*literal_float.value),
            ))))),
            Literal::True(_) => Some(get_true()),
            Literal::False(_) => Some(get_false()),
            Literal::Null(_) => Some(get_null()),
        },
        Expression::CompositeString(composite_string) => {
            let mut contains_content = false;
            for part in composite_string.parts() {
                if let StringPart::Literal(literal_string_part) = part
                    && !literal_string_part.raw.is_empty()
                {
                    contains_content = true;
                    break;
                }
            }

            if contains_content { Some(get_non_empty_string()) } else { Some(get_string()) }
        }
        Expression::UnaryPrefix(UnaryPrefix { operator, operand }) => {
            let operand_type =
                infer_with_constant_sources(context, scope, operand, enclosing_class, constants, class_constants)
                    .unwrap_or_else(get_mixed);

            match operator {
                UnaryPrefixOperator::Plus(_) => {
                    Some(if let Some(operand_value) = operand_type.get_single_literal_int_value() {
                        get_literal_int(operand_value)
                    } else if let Some(operand_value) = operand_type.get_single_literal_float_value() {
                        TUnion::from_single(Cow::Owned(TAtomic::Scalar(TScalar::Float(TFloat::literal(operand_value)))))
                    } else if operand_type.is_numeric() {
                        get_int_or_float()
                    } else {
                        operand_type
                    })
                }
                UnaryPrefixOperator::Negation(_) => {
                    Some(if let Some(operand_value) = operand_type.get_single_literal_int_value() {
                        operand_value
                            .checked_neg()
                            .map_or_else(|| get_literal_float(-(operand_value as f64)), get_literal_int)
                    } else if let Some(operand_value) = operand_type.get_single_literal_float_value() {
                        TUnion::from_single(Cow::Owned(TAtomic::Scalar(TScalar::Float(TFloat::literal(
                            -operand_value,
                        )))))
                    } else {
                        get_int_or_float()
                    })
                }
                UnaryPrefixOperator::BitwiseNot(_) => Some(
                    if operand_type.types.iter().all(|atomic| {
                        matches!(
                            atomic,
                            TAtomic::Scalar(
                                TScalar::Integer(_)
                                    | TScalar::Float(_)
                                    | TScalar::String(_)
                                    | TScalar::ClassLikeString(_)
                                    | TScalar::Numeric
                                    | TScalar::ArrayKey
                            )
                        )
                    }) {
                        let mut results = Vec::with_capacity(operand_type.types.len());
                        crate::ttype::bitwise_not_atomics(&operand_type.types, &mut results);
                        TUnion::from_vec(results)
                    } else {
                        get_int()
                    },
                ),
                UnaryPrefixOperator::ArrayCast(_, _) => Some(get_mixed_keyed_array()),
                UnaryPrefixOperator::BoolCast(_, _) => Some(get_bool()),
                UnaryPrefixOperator::BooleanCast(_, _) => Some(get_bool()),
                UnaryPrefixOperator::DoubleCast(_, _) => Some(get_float()),
                UnaryPrefixOperator::RealCast(_, _) => Some(get_float()),
                UnaryPrefixOperator::FloatCast(_, _) => Some(get_float()),
                UnaryPrefixOperator::IntCast(_, _) => Some(get_int()),
                UnaryPrefixOperator::IntegerCast(_, _) => Some(get_int()),
                UnaryPrefixOperator::ObjectCast(_, _) => Some(get_object()),
                UnaryPrefixOperator::UnsetCast(_, _) => Some(get_null()),
                UnaryPrefixOperator::StringCast(_, _) => Some(get_string()),
                UnaryPrefixOperator::BinaryCast(_, _) => Some(get_string()),
                UnaryPrefixOperator::VoidCast(_, _) => Some(get_void()),
                UnaryPrefixOperator::Not(_) => Some(get_bool()),
                _ => None,
            }
        }
        Expression::Binary(Binary { operator: BinaryOperator::StringConcat(_), lhs, rhs }) => {
            let Some(lhs_type) =
                infer_with_constant_sources(context, scope, lhs, enclosing_class, constants, class_constants)
            else {
                return Some(get_string());
            };
            let Some(rhs_type) =
                infer_with_constant_sources(context, scope, rhs, enclosing_class, constants, class_constants)
            else {
                return Some(get_string());
            };

            let TAtomic::Scalar(TScalar::String(lhs_string)) = lhs_type.get_single_owned() else {
                return Some(get_string());
            };

            let TAtomic::Scalar(TScalar::String(rhs_string)) = rhs_type.get_single_owned() else {
                return Some(get_string());
            };

            if let (Some(left_val), Some(right_val)) =
                (lhs_string.get_known_literal_value(), rhs_string.get_known_literal_value())
            {
                return Some(wrap_atomic(TAtomic::Scalar(TScalar::String(TString::known_literal(concat_word!(
                    left_val, right_val
                ))))));
            }

            let is_non_empty = lhs_string.is_non_empty() || rhs_string.is_non_empty();
            let is_truthy = lhs_string.is_truthy() || rhs_string.is_truthy();
            let is_literal_origin = lhs_string.is_literal_origin() && rhs_string.is_literal_origin();
            let casing = match (lhs_string.casing, rhs_string.casing) {
                (TStringCasing::Lowercase, TStringCasing::Lowercase) => TStringCasing::Lowercase,
                (TStringCasing::Uppercase, TStringCasing::Uppercase) => TStringCasing::Uppercase,
                _ => TStringCasing::Unspecified,
            };

            let final_string_type = if is_literal_origin {
                TString::unspecified_literal_with_props(false, is_truthy, is_non_empty, false, casing)
            } else {
                TString::general_with_props(false, is_truthy, is_non_empty, false, casing)
            };

            Some(wrap_atomic(TAtomic::Scalar(TScalar::String(final_string_type))))
        }
        Expression::Binary(Binary { operator, lhs, rhs }) if operator.is_bitwise() => {
            let lhs = infer_with_constant_sources(context, scope, lhs, enclosing_class, constants, class_constants);
            let rhs = infer_with_constant_sources(context, scope, rhs, enclosing_class, constants, class_constants);

            Some(wrap_atomic(
                match (
                    lhs.and_then(|v| v.get_single_literal_int_value()),
                    rhs.and_then(|v| v.get_single_literal_int_value()),
                ) {
                    (Some(lhs), Some(rhs)) => {
                        let value = match operator {
                            BinaryOperator::BitwiseAnd(_) => lhs & rhs,
                            BinaryOperator::BitwiseOr(_) => lhs | rhs,
                            BinaryOperator::BitwiseXor(_) => lhs ^ rhs,
                            BinaryOperator::LeftShift(_) => {
                                if rhs < 0 {
                                    return Some(get_int());
                                }

                                u32::try_from(rhs).ok().and_then(|s| lhs.checked_shl(s)).unwrap_or_default()
                            }
                            BinaryOperator::RightShift(_) => {
                                if rhs < 0 {
                                    return Some(get_int());
                                }

                                match u32::try_from(rhs).ok().and_then(|s| lhs.checked_shr(s)) {
                                    Some(v) => v,
                                    None => {
                                        if lhs >= 0 {
                                            0
                                        } else {
                                            -1
                                        }
                                    }
                                }
                            }
                            #[allow(clippy::unreachable)]
                            _ => {
                                unreachable!("unexpected bitwise operator: {:?}", operator);
                            }
                        };

                        TAtomic::Scalar(TScalar::literal_int(value))
                    }
                    _ => TAtomic::Scalar(TScalar::int()),
                },
            ))
        }
        Expression::Binary(Binary { operator, lhs, rhs }) if operator.is_arithmetic() => {
            let lhs = infer_with_constant_sources(context, scope, lhs, enclosing_class, constants, class_constants);
            let rhs = infer_with_constant_sources(context, scope, rhs, enclosing_class, constants, class_constants);

            let is_array = |side: &Option<TUnion>| {
                side.as_ref().is_some_and(|side| side.types.iter().all(|atomic| matches!(atomic, TAtomic::Array(_))))
            };
            if matches!(operator, BinaryOperator::Addition(_)) && (is_array(&lhs) || is_array(&rhs)) {
                return Some(add_constant_arrays(lhs.as_ref(), rhs.as_ref()).unwrap_or_else(get_mixed_keyed_array));
            }

            let literals = (
                lhs.as_ref().and_then(TUnion::get_single_literal_int_value),
                rhs.as_ref().and_then(TUnion::get_single_literal_int_value),
            );
            let literal_result = match literals {
                (Some(lhs_val), Some(rhs_val)) => match operator {
                    BinaryOperator::Addition(_) => lhs_val.checked_add(rhs_val),
                    BinaryOperator::Subtraction(_) => lhs_val.checked_sub(rhs_val),
                    BinaryOperator::Multiplication(_) => lhs_val.checked_mul(rhs_val),
                    BinaryOperator::Modulo(_) if rhs_val != 0 => Some(lhs_val.wrapping_rem(rhs_val)),
                    BinaryOperator::Exponentiation(_) if rhs_val >= 0 => {
                        u32::try_from(rhs_val).ok().and_then(|exponent| lhs_val.checked_pow(exponent))
                    }
                    BinaryOperator::Division(_) if lhs_val.checked_rem(rhs_val) == Some(0) => {
                        lhs_val.checked_div(rhs_val)
                    }
                    _ => None,
                },
                _ => None,
            };

            let both_int = lhs.as_ref().is_some_and(TUnion::is_int)
                && rhs.as_ref().is_some_and(TUnion::is_int)
                && !matches!(literals, (Some(_), Some(_)));

            let number = |union: &Option<TUnion>| {
                let union = union.as_ref()?;
                union
                    .get_single_literal_int_value()
                    .map(|value| value as f64)
                    .or_else(|| union.get_single_literal_float_value())
            };

            // A float operand, an inexact division or an int overflow gives the float PHP computes.
            let integer_power = match (operator, literals) {
                (BinaryOperator::Exponentiation(_), (Some(base), Some(exponent))) => {
                    u64::try_from(exponent).ok().and_then(|exponent| php_integer_power(base, exponent).err())
                }
                _ => None,
            };

            let float_result = integer_power.or_else(|| {
                number(&lhs).zip(number(&rhs)).and_then(|(lhs, rhs)| match operator {
                    BinaryOperator::Addition(_) => Some(lhs + rhs),
                    BinaryOperator::Subtraction(_) => Some(lhs - rhs),
                    BinaryOperator::Multiplication(_) => Some(lhs * rhs),
                    BinaryOperator::Division(_) if rhs != 0.0 => Some(lhs / rhs),
                    BinaryOperator::Exponentiation(_) => Some(lhs.powf(rhs)),
                    _ => None,
                })
            });

            Some(match literal_result {
                Some(value) => get_literal_int(value),
                None if matches!(operator, BinaryOperator::Modulo(_)) => get_int(),
                None if let Some(value) = float_result => {
                    TUnion::from_single(Cow::Owned(TAtomic::Scalar(TScalar::Float(TFloat::literal(value)))))
                }
                None if both_int
                    && matches!(
                        operator,
                        BinaryOperator::Addition(_)
                            | BinaryOperator::Subtraction(_)
                            | BinaryOperator::Multiplication(_)
                    ) =>
                {
                    get_int()
                }
                None => get_int_or_float(),
            })
        }
        Expression::ArrayAccess(array_access) => {
            let array_type = infer_with_constant_sources(
                context,
                scope,
                array_access.array,
                enclosing_class,
                constants,
                class_constants,
            )?;
            let index_type = infer_with_constant_sources(
                context,
                scope,
                array_access.index,
                enclosing_class,
                constants,
                class_constants,
            )?;

            if array_type.types.iter().any(|atomic| matches!(atomic, TAtomic::Reference(_))) {
                return Some(wrap_atomic(TAtomic::Derived(TDerived::IndexAccess(TIndexAccess::new(
                    array_type, index_type,
                )))));
            }

            let key = if let Some(index) = index_type.get_single_literal_int_value() {
                ArrayKey::Integer(index)
            } else {
                ArrayKey::String(word(index_type.get_single_literal_string_value()?))
            };

            let (optional, element_type) = match (array_type.is_single().then(|| array_type.get_single())?, key) {
                (TAtomic::Array(TArray::List(list)), ArrayKey::Integer(index)) => {
                    list.known_elements.as_ref()?.get(&usize::try_from(index).ok()?)?
                }
                (TAtomic::Array(TArray::Keyed(keyed)), key) => keyed.known_items.as_ref()?.get(&key)?,
                _ => return None,
            };

            (!optional).then(|| element_type.clone())
        }
        Expression::Parenthesized(parenthesized) => infer_with_constant_sources(
            context,
            scope,
            parenthesized.expression,
            enclosing_class,
            constants,
            class_constants,
        ),
        Expression::Binary(Binary { operator: BinaryOperator::Spaceship(_), lhs, rhs }) => {
            let lhs = infer_with_constant_sources(context, scope, lhs, enclosing_class, constants, class_constants)
                .and_then(|lhs| lhs.get_single_literal_int_value());
            let rhs = infer_with_constant_sources(context, scope, rhs, enclosing_class, constants, class_constants)
                .and_then(|rhs| rhs.get_single_literal_int_value());

            Some(match (lhs, rhs) {
                (Some(lhs), Some(rhs)) => get_literal_int(lhs.cmp(&rhs) as i64),
                _ => get_int_range(Some(-1), Some(1)),
            })
        }
        Expression::Binary(Binary { operator: BinaryOperator::NullCoalesce(_), lhs, rhs }) => {
            let lhs = infer_with_constant_sources(context, scope, lhs, enclosing_class, constants, class_constants);
            let mut types: Vec<TAtomic> = match lhs {
                Some(lhs) if lhs.is_null() => vec![],
                Some(lhs)
                    if lhs.types.iter().all(|atomic| {
                        matches!(
                            atomic,
                            TAtomic::Null
                                | TAtomic::Scalar(_)
                                | TAtomic::Array(_)
                                | TAtomic::Object(_)
                                | TAtomic::Reference(TReference::Member { .. })
                        )
                    }) =>
                {
                    let has_reference = lhs.types.iter().any(|atomic| matches!(atomic, TAtomic::Reference(_)));
                    if !has_reference && !lhs.types.contains(&TAtomic::Null) {
                        return Some(lhs);
                    }

                    lhs.types.iter().filter(|atomic| !atomic.is_null()).cloned().collect()
                }
                _ => return None,
            };

            let rhs = infer_with_constant_sources(context, scope, rhs, enclosing_class, constants, class_constants)?;
            for atomic in rhs.types.iter() {
                if !types.contains(atomic) {
                    types.push(atomic.clone());
                }
            }

            Some(TUnion::from_vec(types))
        }
        Expression::Binary(Binary { operator, .. }) if operator.is_comparison() || operator.is_logical() => {
            Some(get_bool())
        }
        Expression::Conditional(Conditional { condition, then, r#else, .. }) => {
            let condition_type =
                infer_with_constant_sources(context, scope, condition, enclosing_class, constants, class_constants);
            if condition_type.as_ref().is_some_and(TUnion::is_always_falsy) {
                return infer_with_constant_sources(
                    context,
                    scope,
                    r#else,
                    enclosing_class,
                    constants,
                    class_constants,
                );
            }

            let then_type = match then {
                Some(then) => {
                    infer_with_constant_sources(context, scope, then, enclosing_class, constants, class_constants)?
                }
                None => TUnion::from_vec(condition_type.as_ref()?.get_truthy_types()),
            };

            if condition_type.as_ref().is_some_and(TUnion::is_always_truthy) {
                return Some(then_type);
            }

            let else_type =
                infer_with_constant_sources(context, scope, r#else, enclosing_class, constants, class_constants)?;

            let mut types = then_type.types.into_owned();
            for atomic in else_type.types.iter() {
                if !types.contains(atomic) {
                    types.push(atomic.clone());
                }
            }

            Some(TUnion::from_vec(types))
        }
        Expression::Construct(construct) => match construct {
            Construct::Isset(_) => Some(get_bool()),
            Construct::Empty(_) => Some(get_bool()),
            Construct::Print(_) => Some(get_literal_int(1)),
            _ => None,
        },
        Expression::ConstantAccess(access) => {
            infer_constant(context.resolved_names, &access.name, constants, context.php_version)
        }
        Expression::Access(Access::ClassConstant(ClassConstantAccess {
            class,
            constant: ClassLikeConstantSelector::Identifier(identifier),
            ..
        })) => {
            let class_name_str: &[u8] = if let Expression::Identifier(identifier) = class {
                context.resolved_names.get(identifier)
            } else if matches!(class, Expression::Self_(_) | Expression::Static(_)) {
                enclosing_class.as_ref().map(Word::as_bytes)?
            } else {
                return None;
            };

            if let Some(class_constants) = class_constants
                && enclosing_class.is_some_and(|class_name| class_name_str.eq_ignore_ascii_case(class_name.as_bytes()))
                && let Some(constant) = class_constants.get(&word(identifier.value))
                && let Some(inferred_type) = &constant.inferred_type
                && !inferred_type
                    .get_all_child_nodes()
                    .iter()
                    .any(|node| matches!(node, TypeRef::Atomic(TAtomic::Reference(_))))
            {
                return Some(inferred_type.clone());
            }

            Some(wrap_atomic(if identifier.value.eq_ignore_ascii_case(b"class") {
                TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::literal(word(class_name_str))))
            } else if class_name_str.eq_ignore_ascii_case(b"Attribute") {
                let bits = match identifier.value {
                    b"TARGET_CLASS" => Some(AttributeFlags::TARGET_CLASS.bits()),
                    b"TARGET_FUNCTION" => Some(AttributeFlags::TARGET_FUNCTION.bits()),
                    b"TARGET_METHOD" => Some(AttributeFlags::TARGET_METHOD.bits()),
                    b"TARGET_PROPERTY" => Some(AttributeFlags::TARGET_PROPERTY.bits()),
                    b"TARGET_CLASS_CONSTANT" => Some(AttributeFlags::TARGET_CLASS_CONSTANT.bits()),
                    b"TARGET_PARAMETER" => Some(AttributeFlags::TARGET_PARAMETER.bits()),
                    b"TARGET_CONSTANT" => Some(AttributeFlags::TARGET_CONSTANT.bits()),
                    b"TARGET_ALL" => Some(AttributeFlags::TARGET_ALL.bits()),
                    b"IS_REPEATABLE" => Some(AttributeFlags::IS_REPEATABLE.bits()),
                    _ => None,
                };

                match bits {
                    Some(bits) => return Some(get_literal_int(i64::from(bits))),
                    None => TAtomic::Reference(TReference::Member {
                        class_like_name: word(class_name_str),
                        member_selector: TReferenceMemberSelector::Identifier(word(identifier.value)),
                    }),
                }
            } else {
                TAtomic::Reference(TReference::Member {
                    class_like_name: word(class_name_str),
                    member_selector: TReferenceMemberSelector::Identifier(word(identifier.value)),
                })
            }))
        }
        Expression::Access(Access::Property(property_access)) => {
            let ClassLikeMemberSelector::Identifier(property_name) = &property_access.property else {
                return None;
            };

            if property_name.value == b"name"
                && let Expression::Access(Access::ClassConstant(ClassConstantAccess {
                    constant: ClassLikeConstantSelector::Identifier(case_name),
                    ..
                })) = property_access.object
            {
                return Some(get_literal_string(word(case_name.value)));
            }

            if !property_name.value.eq_ignore_ascii_case(b"value") {
                return None;
            }

            let Expression::Access(Access::ClassConstant(ClassConstantAccess {
                class,
                constant: ClassLikeConstantSelector::Identifier(case_name),
                ..
            })) = property_access.object
            else {
                return None;
            };

            let class_name = if let Expression::Identifier(identifier) = class {
                context.resolved_names.get(identifier)
            } else {
                return None;
            };

            let object_type = infer_with_constant_sources(
                context,
                scope,
                property_access.object,
                enclosing_class,
                constants,
                class_constants,
            )?;

            let class_like_name = word(class_name);
            let expected_case = TAtomic::Reference(TReference::Member {
                class_like_name,
                member_selector: TReferenceMemberSelector::Identifier(word(case_name.value)),
            });

            let is_known_case_reference = object_type.types.len() == 1 && object_type.types[0] == expected_case;
            if !is_known_case_reference {
                return None;
            }

            Some(TUnion::from_atomic(TAtomic::Derived(TDerived::ValueOf(TValueOf::new(Arc::new(object_type))))))
        }
        Expression::Array(Array { elements, .. }) | Expression::LegacyArray(LegacyArray { elements, .. })
            if is_list_array_expression(expression) =>
        {
            let mut entries = BTreeMap::new();

            for (i, element) in elements.iter().enumerate() {
                let ArrayElement::Value(element) = element else {
                    return None;
                };

                let value_type = infer_with_constant_sources(
                    context,
                    scope,
                    element.value,
                    enclosing_class,
                    constants,
                    class_constants,
                )
                .unwrap_or_else(get_mixed);

                entries.insert(i, (false, value_type));
            }

            Some(wrap_atomic(TAtomic::Array(TArray::List(TList {
                known_count: Some(entries.len()),
                known_elements: Some(entries.into()),
                element_type: Arc::new(get_never()),
                non_empty: !elements.is_empty(),
            }))))
        }
        Expression::Array(Array { elements, .. }) | Expression::LegacyArray(LegacyArray { elements, .. })
            if is_keyed_array_expression(expression) =>
        {
            let mut known_items = BTreeMap::new();
            let mut unknown_key_values = Vec::new();
            let mut next_free_key = (context.php_version < PHPVersion::PHP83).then_some(0i64);
            let mut keys_lost = false;
            let mut is_list = true;
            let mut unknown_spread = false;
            for element in elements {
                let element = match element {
                    ArrayElement::KeyValue(element) => {
                        is_list = false;
                        element
                    }
                    ArrayElement::Variadic(element) => {
                        let spread = infer_with_constant_sources(
                            context,
                            scope,
                            element.value,
                            enclosing_class,
                            constants,
                            class_constants,
                        );

                        match spread.as_ref().map(|spread| spread.types.as_ref()) {
                            Some([TAtomic::Array(TArray::List(list))])
                                if list.element_type.is_never()
                                    && list
                                        .known_elements
                                        .as_ref()
                                        .is_some_and(|elements| elements.values().all(|(optional, _)| !optional)) =>
                            {
                                for (_, value_type) in list.known_elements.iter().flat_map(|elements| elements.values())
                                {
                                    if keys_lost {
                                        unknown_key_values.push(value_type.clone());
                                    } else {
                                        let key = next_free_key.unwrap_or(0);
                                        known_items.insert(ArrayKey::Integer(key), (false, value_type.clone()));
                                        next_free_key = Some(key.checked_add(1)?);
                                    }
                                }
                            }
                            Some([TAtomic::Array(TArray::Keyed(keyed))])
                                if keyed.parameters.is_none()
                                    && keyed.known_items.as_ref().is_some_and(|items| {
                                        items
                                            .iter()
                                            .all(|(key, (optional, _))| !optional && matches!(key, ArrayKey::String(_)))
                                    }) =>
                            {
                                is_list = false;
                                for (key, item) in keyed.known_items.iter().flat_map(|items| items.iter()) {
                                    known_items.insert(*key, item.clone());
                                }
                            }
                            Some([TAtomic::Array(array)]) => {
                                let (known, rest) = match array {
                                    TArray::List(list) => (
                                        list.known_elements
                                            .iter()
                                            .flat_map(|elements| elements.values())
                                            .collect::<Vec<_>>(),
                                        Some(list.element_type.as_ref()),
                                    ),
                                    TArray::Keyed(keyed) => (
                                        keyed.known_items.iter().flat_map(|items| items.values()).collect(),
                                        keyed.parameters.as_ref().map(|(_, value)| value.as_ref()),
                                    ),
                                };

                                let values = known
                                    .into_iter()
                                    .map(|(_, value)| value)
                                    .chain(rest.filter(|rest| !rest.is_never()))
                                    .cloned()
                                    .collect::<Vec<_>>();

                                if !values.is_empty() {
                                    is_list &= matches!(array, TArray::List(_));
                                    unknown_spread = true;
                                    unknown_key_values.extend(values);
                                }
                            }
                            _ => {
                                is_list = false;
                                unknown_spread = true;
                                unknown_key_values.push(get_mixed());
                            }
                        }

                        continue;
                    }
                    ArrayElement::Value(element) => {
                        let value_type = infer_with_constant_sources(
                            context,
                            scope,
                            element.value,
                            enclosing_class,
                            constants,
                            class_constants,
                        )
                        .unwrap_or_else(get_mixed);

                        if keys_lost {
                            unknown_key_values.push(value_type);
                        } else {
                            let key = next_free_key.unwrap_or(0);
                            known_items.insert(ArrayKey::Integer(key), (false, value_type));
                            next_free_key = Some(key.checked_add(1)?);
                        }

                        continue;
                    }
                    _ => return None,
                };

                let value_type = infer_with_constant_sources(
                    context,
                    scope,
                    element.value,
                    enclosing_class,
                    constants,
                    class_constants,
                )
                .unwrap_or_else(get_mixed);

                let Some(key_type) = infer_with_constant_sources(
                    context,
                    scope,
                    element.key,
                    enclosing_class,
                    constants,
                    class_constants,
                )
                .and_then(|v| {
                    v.get_single_array_key().or_else(|| match v.types.as_ref() {
                        [atomic] if atomic.is_true() => Some(ArrayKey::Integer(1)),
                        [atomic] if atomic.is_false() => Some(ArrayKey::Integer(0)),
                        [TAtomic::Null] => Some(ArrayKey::String(word(""))),
                        [TAtomic::Scalar(TScalar::Float(float))] => float
                            .get_literal_value()
                            .filter(|value| value.is_finite() && value.abs() < 9.2e18)
                            .map(|value| ArrayKey::Integer(value as i64)),
                        [
                            TAtomic::Reference(TReference::Member {
                                class_like_name,
                                member_selector: TReferenceMemberSelector::Identifier(constant_name),
                            }),
                        ] => Some(ArrayKey::ClassLikeConstant {
                            class_like_name: *class_like_name,
                            constant_name: *constant_name,
                        }),
                        _ => None,
                    })
                }) else {
                    unknown_key_values.push(value_type);
                    keys_lost = true;
                    continue;
                };

                match key_type {
                    ArrayKey::Integer(key) if next_free_key.is_none_or(|next| key >= next) => {
                        next_free_key = Some(key.checked_add(1)?);
                    }
                    ArrayKey::ClassLikeConstant { .. } => keys_lost = true,
                    _ => {}
                }

                known_items.insert(key_type, (false, value_type));
            }

            let non_empty = !known_items.is_empty();
            if unknown_spread {
                unknown_key_values.extend(std::mem::take(&mut known_items).into_values().map(|(_, value)| value));
            }

            if is_list {
                if !unknown_spread {
                    let entries = known_items
                        .into_iter()
                        .filter_map(|(key, item)| match key {
                            ArrayKey::Integer(index) => usize::try_from(index).ok().map(|index| (index, item)),
                            _ => None,
                        })
                        .collect::<BTreeMap<_, _>>();

                    return Some(wrap_atomic(TAtomic::Array(TArray::List(TList {
                        known_count: Some(entries.len()),
                        known_elements: Some(entries.into()),
                        element_type: Arc::new(get_never()),
                        non_empty,
                    }))));
                }

                return Some(wrap_atomic(TAtomic::Array(TArray::List(TList {
                    known_count: None,
                    known_elements: None,
                    element_type: Arc::new(union_of(unknown_key_values)),
                    non_empty,
                }))));
            }

            let mut keyed_array = TKeyedArray::new();
            keyed_array.non_empty = non_empty;
            if !known_items.is_empty() {
                keyed_array.known_items = Some(known_items.into());
            }

            if !unknown_key_values.is_empty() {
                keyed_array.parameters = Some((Arc::new(get_arraykey()), Arc::new(union_of(unknown_key_values))));
            }

            Some(TUnion::from_single(Cow::Owned(TAtomic::Array(TArray::Keyed(keyed_array)))))
        }
        Expression::Instantiation(instantiation) => match instantiation.class {
            Expression::Identifier(identifier) => Some(wrap_atomic(TAtomic::Object(TObject::Named(
                TNamedObject::new(word(context.resolved_names.get(identifier))),
            )))),
            _ => None,
        },
        Expression::Closure(closure) => Some(wrap_atomic(TAtomic::Callable(TCallable::Alias(
            FunctionLikeIdentifier::for_closure(context.file, closure.span()),
        )))),
        Expression::ArrowFunction(arrow_func) => Some(wrap_atomic(TAtomic::Callable(TCallable::Alias(
            FunctionLikeIdentifier::for_closure(context.file, arrow_func.span()),
        )))),
        _ => None,
    }
}

#[inline]
fn infer_constant<'ctx, 'arena>(
    names: &'ctx ResolvedNames<'arena>,
    constant: &'ctx Identifier<'arena>,
    constants_map: Option<&WordMap<ConstantMetadata>>,
    php_version: PHPVersion,
) -> Option<TUnion> {
    let (short_name, fqn) = if names.is_imported(constant) {
        (names.get(constant), names.get(constant))
    } else if let Some(stripped) = constant.value().strip_prefix(b"\\") {
        (stripped, names.get(constant))
    } else {
        (constant.value(), names.get(constant))
    };

    if let Some(t) = get_literal_constant_type(short_name) {
        return Some(t);
    }

    if fqn.trim_prefix(b"\\") == short_name
        && let Some(t) = get_platform_constant_type(short_name, php_version)
    {
        return Some(t);
    }

    if let Some(constants) = constants_map {
        // An unqualified name in a namespace falls back to the global constant, as in PHP.
        let global_fallback =
            (constant.is_local() && !names.is_imported(constant) && fqn != constant.value()).then(|| constant.value());

        for name in std::iter::once(fqn).chain(global_fallback) {
            if let Some(constant_metadata) = constants.get(&ascii_lowercase_constant_name_word(name))
                && let Some(inferred_type) = &constant_metadata.inferred_type
            {
                return Some(inferred_type.clone());
            }
        }
    }

    let name = ascii_lowercase_constant_name_word(fqn);
    let selector = if constant.is_local() && !names.is_imported(constant) && fqn != constant.value() {
        TGlobalReferenceSelector::Fallback { name, fallback: ascii_lowercase_constant_name_word(constant.value()) }
    } else {
        TGlobalReferenceSelector::Identifier(name)
    };

    Some(wrap_atomic(TAtomic::Reference(TReference::Global { selector })))
}

fn union_of(values: Vec<TUnion>) -> TUnion {
    if values.iter().any(TUnion::is_mixed) {
        return get_mixed();
    }

    TUnion::from_vec(values.into_iter().flat_map(|value| value.types.into_owned()).collect())
}

#[inline]
fn is_list_array_expression(expression: &Expression) -> bool {
    match expression {
        Expression::Array(Array { elements, .. }) | Expression::LegacyArray(LegacyArray { elements, .. }) => {
            elements.iter().all(|element| matches!(element, ArrayElement::Value(_)))
        }
        _ => false,
    }
}

#[inline]
fn is_keyed_array_expression(expression: &Expression) -> bool {
    match expression {
        Expression::Array(Array { elements, .. }) | Expression::LegacyArray(LegacyArray { elements, .. }) => {
            elements.iter().all(|element| {
                matches!(element, ArrayElement::KeyValue(_) | ArrayElement::Value(_) | ArrayElement::Variadic(_))
            })
        }
        _ => false,
    }
}

/// The `+` of two arrays whose items are all known: the left array's items, then the right array's new keys.
fn add_constant_arrays(lhs: Option<&TUnion>, rhs: Option<&TUnion>) -> Option<TUnion> {
    let known_items = |side: Option<&TUnion>| -> Option<BTreeMap<ArrayKey, (bool, TUnion)>> {
        let side = side?;
        if side.types.len() != 1 {
            return None;
        }

        match &side.types[0] {
            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items, parameters: None, .. })) => {
                Some(known_items.as_deref().cloned().unwrap_or_default())
            }
            TAtomic::Array(TArray::List(TList { known_elements, element_type, .. })) if element_type.is_never() => {
                Some(
                    known_elements
                        .as_deref()
                        .into_iter()
                        .flatten()
                        .map(|(index, item)| (ArrayKey::Integer(*index as i64), item.clone()))
                        .collect(),
                )
            }
            _ => None,
        }
    };

    let mut items = known_items(lhs)?;
    for (key, item) in known_items(rhs)? {
        items.entry(key).or_insert(item);
    }

    let non_empty = items.values().any(|(optional, _)| !optional);
    Some(wrap_atomic(TAtomic::Array(TArray::Keyed(TKeyedArray {
        known_items: (!items.is_empty()).then(|| Arc::new(items)),
        parameters: None,
        non_empty,
        known_non_list: false,
    }))))
}
