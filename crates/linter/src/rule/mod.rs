use mago_allocator::Arena;

use mago_php_version::PHPVersion;
use mago_reporting::Level;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;

use crate::context::LintContext;
use crate::integration::IntegrationSet;
use crate::rule_meta::RuleMeta;
#[cfg(feature = "serde")]
use crate::settings::ExternalRuleSettings;
use crate::settings::RuleSettings;
#[cfg(feature = "serde")]
use crate::settings::RulesSettings;
use crate::settings::Settings;

/// Defines a rule configuration that holds only the rule's level.
macro_rules! level_config {
    ($name:ident, $level:expr) => {
        level_config!($name, $level, true);
    };
    ($name:ident, $level:expr, disabled) => {
        level_config!($name, $level, false);
    };
    ($name:ident, $level:expr, $enabled:literal) => {
        #[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, schemars::JsonSchema)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
        #[cfg_attr(feature = "serde", serde(default, rename_all = "kebab-case", deny_unknown_fields))]
        pub struct $name {
            pub level: mago_reporting::Level,
        }

        impl Default for $name {
            fn default() -> Self {
                Self { level: $level }
            }
        }

        impl $crate::rule::Config for $name {
            fn default_enabled() -> bool {
                $enabled
            }

            fn level(&self) -> mago_reporting::Level {
                self.level
            }

            #[cfg(feature = "serde")]
            fn parse_settings(
                value: serde_json::Value,
            ) -> Result<$crate::settings::RuleSettings<Self>, serde_json::Error> {
                $crate::rule::parse_level_settings(value, $enabled, $level).map(|(enabled, exclude, level)| {
                    $crate::settings::RuleSettings { enabled, exclude, config: Self { level } }
                })
            }

            #[cfg(feature = "serde")]
            fn settings_to_value(
                settings: &$crate::settings::RuleSettings<Self>,
            ) -> Result<serde_json::Value, serde_json::Error> {
                $crate::rule::level_settings_to_value(settings.enabled, &settings.exclude, settings.config.level)
            }
        }
    };
}

pub mod best_practices;
pub mod clarity;
pub mod consistency;
pub mod correctness;
pub mod deprecation;
pub mod maintainability;
pub mod redundancy;
pub mod safety;
pub mod security;

pub use best_practices::*;
pub use clarity::*;
pub use consistency::*;
pub use correctness::*;
pub use deprecation::*;
pub use maintainability::*;
pub use redundancy::*;
pub use safety::*;
pub use security::*;

mod utils;

#[cfg(test)]
mod tests;

#[cfg(feature = "serde")]
pub trait Config: Default + serde::de::DeserializeOwned {
    /// Whether the rule is enabled by default.
    #[must_use]
    fn default_enabled() -> bool {
        true
    }

    /// The severity level of the rule.
    fn level(&self) -> Level;

    /// Parses the settings of the rule.
    ///
    /// # Errors
    ///
    /// Returns an error if a field is unknown or invalid.
    fn parse_settings(value: serde_json::Value) -> Result<RuleSettings<Self>, serde_json::Error> {
        RuleSettings::<Self>::deserialize(value)
    }

    /// Converts the settings of the rule to JSON.
    ///
    /// # Errors
    ///
    /// Returns an error if the configuration of the rule fails to serialize.
    fn settings_to_value(settings: &RuleSettings<Self>) -> Result<serde_json::Value, serde_json::Error>
    where
        Self: serde::Serialize,
    {
        RuleSettings::<Self>::serialize(settings, serde_json::value::Serializer)
    }
}

/// Parses the settings of a rule that only configures its level. All such rules share this code.
#[cfg(feature = "serde")]
fn parse_level_settings(
    value: serde_json::Value,
    enabled: bool,
    level: Level,
) -> Result<(bool, Vec<String>, Level), serde_json::Error> {
    // A table first, as the derived code would also accept an array of the fields.
    let table: serde_json::Map<String, serde_json::Value> = serde_json::from_value(value)?;
    let settings: ExternalRuleSettings = serde_json::from_value(table.into())?;

    Ok((settings.enabled.unwrap_or(enabled), settings.exclude, settings.level.unwrap_or(level)))
}

#[cfg(feature = "serde")]
fn level_settings_to_value(
    enabled: bool,
    exclude: &[String],
    level: Level,
) -> Result<serde_json::Value, serde_json::Error> {
    let mut table = serde_json::Map::new();
    table.insert("enabled".to_owned(), enabled.into());
    if !exclude.is_empty() {
        table.insert("exclude".to_owned(), exclude.into());
    }
    table.insert("level".to_owned(), serde_json::to_value(level)?);

    Ok(table.into())
}

#[cfg(feature = "serde")]
fn insert_settings<C>(
    table: &mut serde_json::Map<String, serde_json::Value>,
    module: &str,
    settings: &RuleSettings<C>,
) -> Result<(), serde_json::Error>
where
    C: Config + serde::Serialize,
{
    table.insert(module.replace('_', "-"), C::settings_to_value(settings)?);

    Ok(())
}

#[cfg(feature = "serde")]
fn take_settings<C>(
    table: &mut serde_json::Map<String, serde_json::Value>,
    module: &str,
    settings: &mut RuleSettings<C>,
) -> Result<(), serde_json::Error>
where
    C: Config,
{
    if let Some(value) = table.remove(&module.replace('_', "-")) {
        *settings = C::parse_settings(value)?;
    }

    Ok(())
}

#[cfg(not(feature = "serde"))]
pub trait Config: Default {
    /// Whether the rule is enabled by default.
    #[must_use]
    fn default_enabled() -> bool {
        true
    }

    /// The severity level of the rule.
    fn level(&self) -> Level;
}

pub trait LintRule {
    type Config: Config;

    fn meta() -> &'static RuleMeta;

    fn targets() -> &'static [NodeKind];

    #[must_use]
    fn deprecated() -> bool {
        false
    }

    #[inline]
    #[must_use]
    fn is_enabled_for(php_version: PHPVersion, integrations: IntegrationSet) -> bool {
        Self::meta().requirements.are_met_by(php_version, integrations)
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self;

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena;
}

macro_rules! define_rules {
    ($(

        $variant:ident(
            $module:ident @ $rule:ident
        )

    ),* $(,)?) => {
        #[derive(Debug, Clone)]
        pub enum AnyRule {$(
            $variant($rule),
        )*}

        impl AnyRule {
            pub fn get_all_for(settings: &Settings, only: Option<&[String]>, include_disabled: bool) -> Vec<(Self, Vec<String>)> {
                let mut rules = Vec::new();

                $(
                    let meta = $rule::meta();

                    // If `--only` is used, check if this rule's code is in the list.
                    if let Some(only_codes) = &only {
                        if only_codes.iter().any(|c| c == meta.code) {
                            rules.push((AnyRule::$variant($rule::build(&settings.rules.$module)), settings.rules.$module.exclude.clone()));
                        }
                    } else {
                        let is_enabled = include_disabled || (
                            settings.rules.$module.is_enabled()
                            && $rule::is_enabled_for(settings.php_version, settings.integrations)
                        );

                        if is_enabled {
                            rules.push((AnyRule::$variant($rule::build(&settings.rules.$module)), settings.rules.$module.exclude.clone()));
                        }
                    }
                )*

                rules
            }

            #[inline]
            pub fn name(&self) -> &'static str {
                self.meta().name
            }

            #[inline]
            pub fn code(&self) -> &'static str {
                self.meta().code
            }

            #[inline]
            pub fn default_level(&self) -> Level {
                match self {
                    $( AnyRule::$variant(_) => <$rule as LintRule>::Config::default().level(), )*
                }
            }

            #[inline]
            pub fn default_enabled(&self) -> bool {
                match self {
                    $( AnyRule::$variant(_) => <$rule as LintRule>::Config::default_enabled(), )*
                }
            }

            #[inline]
            pub fn meta(&self) -> &'static RuleMeta {
                match self {
                    $( AnyRule::$variant(_) => $rule::meta(), )*
                }
            }

            #[inline]
            pub fn targets(&self) -> &'static [NodeKind] {
                match self {
                    $( AnyRule::$variant(_) => $rule::targets(), )*
                }
            }

            #[inline]
            pub fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
            where
                A: Arena,
            {
                match self {
                    $( AnyRule::$variant(r) => r.check(ctx, node), )*
                }
            }
        }

        #[cfg(feature = "serde")]
        impl RulesSettings {
            /// Converts the settings to JSON, only for the rules that apply to `target` if there is one.
            pub(crate) fn to_table(
                &self,
                target: Option<(PHPVersion, IntegrationSet)>,
            ) -> Result<serde_json::Map<String, serde_json::Value>, serde_json::Error> {
                let mut table = serde_json::Map::new();
                $(
                    if target.is_none_or(|(version, integrations)| $rule::is_enabled_for(version, integrations)) {
                        insert_settings(&mut table, stringify!($module), &self.$module)?;
                    }
                )*

                for (code, settings) in &self.extensions {
                    table.insert(code.clone(), serde_json::to_value(settings)?);
                }

                Ok(table)
            }

            pub(crate) fn from_table(
                mut table: serde_json::Map<String, serde_json::Value>,
            ) -> Result<Self, serde_json::Error> {
                let mut settings = Self::default();
                $( take_settings(&mut table, stringify!($module), &mut settings.$module)?; )*

                if let Some(code) = table.keys().next() {
                    let codes = [$( stringify!($module) ),*].map(|module| format!("`{}`", module.replace('_', "-")));

                    return Err(serde::de::Error::custom(format_args!(
                        "unknown field `{code}`, expected one of {}",
                        codes.join(", ")
                    )));
                }

                Ok(settings)
            }
        }

        /// Filters rule settings based on PHP version and integration requirements.
        ///
        /// Returns a JSON map containing only rules whose requirements are met
        /// by the given PHP version and integrations.
        #[cfg(feature = "serde")]
        #[must_use]
        pub fn filter_rules_settings(
            rules: &RulesSettings,
            php_version: PHPVersion,
            integrations: IntegrationSet,
        ) -> serde_json::Map<String, serde_json::Value> {
            rules.to_table(Some((php_version, integrations))).unwrap_or_default()
        }
    }
}

define_rules! {
    AmbiguousConstantAccess(ambiguous_constant_access @ AmbiguousConstantAccessRule),
    AmbiguousFunctionCall(ambiguous_function_call @ AmbiguousFunctionCallRule),
    UseDedicatedExpectation(use_dedicated_expectation @ UseDedicatedExpectationRule),
    UseSimplerExpectation(use_simpler_expectation @ UseSimplerExpectationRule),
    UseSpecificExpectations(use_specific_expectations @ UseSpecificExpectationsRule),
    NoOnly(no_only @ NoOnlyRule),
    ArrayStyle(array_style @ ArrayStyleRule),
    AssertDescription(assert_description @ AssertDescriptionRule),
    AssertionStyle(assertion_style @ AssertionStyleRule),
    BlockStatement(block_statement @ BlockStatementRule),
    BracedStringInterpolation(braced_string_interpolation @ BracedStringInterpolationRule),
    ClassName(class_name @ ClassNameRule),
    NoLegacyConstructor(no_legacy_constructor @ NoLegacyConstructorRule),
    CombineConsecutiveIssets(combine_consecutive_issets @ CombineConsecutiveIssetsRule),
    ConstantName(constant_name @ ConstantNameRule),
    CyclomaticComplexity(cyclomatic_complexity @ CyclomaticComplexityRule),
    DisallowedFunctions(disallowed_functions @ DisallowedFunctionsRule),
    DisallowedTypeInstantiation(disallowed_type_instantiation @ DisallowedTypeInstantiationRule),
    EnumName(enum_name @ EnumNameRule),
    ExcessiveMethodLength(excessive_method_length @ ExcessiveMethodLengthRule),
    ExcessiveNPathComplexity(excessive_npath_complexity @ ExcessiveNPathComplexityRule),
    ExcessiveClassLength(excessive_class_length @ ExcessiveClassLengthRule),
    ExcessiveNesting(excessive_nesting @ ExcessiveNestingRule),
    ExcessiveParameterList(excessive_parameter_list @ ExcessiveParameterListRule),
    FinalController(final_controller @ FinalControllerRule),
    Halstead(halstead @ HalsteadRule),
    KanDefect(kan_defect @ KanDefectRule),
    LiteralNamedArgument(literal_named_argument @ LiteralNamedArgumentRule),
    LoopDoesNotIterate(loop_does_not_iterate @ LoopDoesNotIterateRule),
    LowercaseKeyword(lowercase_keyword @ LowercaseKeywordRule),
    MethodName(method_name @ MethodNameRule),
    NoDebugSymbols(no_debug_symbols @ NoDebugSymbolsRule),
    NoRequestVariable(no_request_variable @ NoRequestVariableRule),
    NoShellExecuteString(no_shell_execute_string @ NoShellExecuteStringRule),
    NoShortOpeningTag(no_short_opening_tag @ NoShortOpeningTagRule),
    NoShorthandTernary(no_shorthand_ternary @ NoShorthandTernaryRule),
    NoSprintfConcat(no_sprintf_concat @ NoSprintfConcatRule),
    OptionalParamOrder(optional_param_order @ OptionalParamOrderRule),
    DeprecatedCast(deprecated_cast @ DeprecatedCastRule),
    DeprecatedShellExecuteString(deprecated_shell_execute_string @ DeprecatedShellExecuteStringRule),
    DeprecatedSwitchSemicolon(deprecated_switch_semicolon @ DeprecatedSwitchSemicolonRule),
    PreferInterface(prefer_interface @ PreferInterfaceRule),
    PreferAnonymousMigration(prefer_anonymous_migration @ PreferAnonymousMigrationRule),
    PreferArrayValidationRules(prefer_array_validation_rules @ PreferArrayValidationRulesRule),
    PreferCastsMethod(prefer_casts_method @ PreferCastsMethodRule),
    PreferTimestampFactory(prefer_datetimeimmutable_create_from_timestamp @ PreferTimestampFactoryRule),
    PreferDedicatedStatusAssertion(prefer_dedicated_status_assertion @ PreferDedicatedStatusAssertionRule),
    PreferFakeHelper(prefer_fake_helper @ PreferFakeHelperRule),
    PreferFirstClassCallable(prefer_first_class_callable @ PreferFirstClassCallableRule),
    NoVoidReferenceReturn(no_void_reference_return @ NoVoidReferenceReturnRule),
    NoUnderscoreClass(no_underscore_class @ NoUnderscoreClassRule),
    NoTrailingSpace(no_trailing_space @ NoTrailingSpaceRule),
    NoRedundantWriteVisibility(no_redundant_write_visibility @ NoRedundantWriteVisibilityRule),
    NoRedundantStringConcat(no_redundant_string_concat @ NoRedundantStringConcatRule),
    NoDuplicateMatchArm(no_duplicate_match_arm @ NoDuplicateMatchArmRule),
    NoRedundantBinaryStringPrefix(no_redundant_binary_string_prefix @ NoRedundantBinaryStringPrefixRule),
    NoRedundantParentheses(no_redundant_parentheses @ NoRedundantParenthesesRule),
    NoRedundantMethodOverride(no_redundant_method_override @ NoRedundantMethodOverrideRule),
    NoRedundantIsset(no_redundant_isset @ NoRedundantIssetRule),
    NoRedundantNullsafe(no_redundant_nullsafe @ NoRedundantNullsafeRule),
    NoRedundantMath(no_redundant_math @ NoRedundantMathRule),
    NoRedundantLabel(no_redundant_label @ NoRedundantLabelRule),
    NoRedundantLiteralReturn(no_redundant_literal_return @ NoRedundantLiteralReturnRule),
    NoRedundantFinal(no_redundant_final @ NoRedundantFinalRule),
    NoRedundantReadonly(no_redundant_readonly @ NoRedundantReadonlyRule),
    NoRedundantFile(no_redundant_file @ NoRedundantFileRule),
    NoRedundantContinue(no_redundant_continue @ NoRedundantContinueRule),
    NoRedundantElse(no_redundant_else @ NoRedundantElseRule),
    NoRedundantBlock(no_redundant_block @ NoRedundantBlockRule),
    NoRedundantUse(no_redundant_use @ NoRedundantUseRule),
    NoRedundantVariable(no_redundant_variable @ NoRedundantVariableRule),
    NoDeadStore(no_dead_store @ NoDeadStoreRule),
    NoUnusedStatic(no_unused_static @ NoUnusedStaticRule),
    NoUnusedGlobal(no_unused_global @ NoUnusedGlobalRule),
    NoUnusedClosureCapture(no_unused_closure_capture @ NoUnusedClosureCaptureRule),
    NoRedundantYieldFrom(no_redundant_yield_from @ NoRedundantYieldFromRule),
    NoSelfAssignment(no_self_assignment @ NoSelfAssignmentRule),
    NoUnusedReturnValue(no_unused_return_value @ NoUnusedReturnValueRule),
    NoProtectedInFinal(no_protected_in_final @ NoProtectedInFinalRule),
    RedundantStatic(redundant_static @ RedundantStaticRule),
    NoPhpTagTerminator(no_php_tag_terminator @ NoPhpTagTerminatorRule),
    NonceVerification(nonce_verification @ NonceVerificationRule),
    NoNoop(no_noop @ NoNoopRule),
    NoMultiAssignments(no_multi_assignments @ NoMultiAssignmentsRule),
    NoNegatedTernary(no_negated_ternary @ NoNegatedTernaryRule),
    NoNestedTernary(no_nested_ternary @ NoNestedTernaryRule),
    NoTernary(no_ternary @ NoTernaryRule),
    NoHashEmoji(no_hash_emoji @ NoHashEmojiRule),
    NoHashComment(no_hash_comment @ NoHashCommentRule),
    NoVariableVariable(no_variable_variable @ NoVariableVariableRule),
    NoGoto(no_goto @ NoGotoRule),
    NoGlobal(no_global @ NoGlobalRule),
    NoFfi(no_ffi @ NoFfiRule),
    NoEval(no_eval @ NoEvalRule),
    NoErrorControlOperator(no_error_control_operator @ NoErrorControlOperatorRule),
    NoEmpty(no_empty @ NoEmptyRule),
    NoIsNull(no_is_null @ NoIsNullRule),
    NoIteratorToArrayInForeach(no_iterator_to_array_in_foreach @ NoIteratorToArrayInForeachRule),
    NoIsset(no_isset @ NoIssetRule),
    NoEmptyLoop(no_empty_loop @ NoEmptyLoopRule),
    NoEmptyComment(no_empty_comment @ NoEmptyCommentRule),
    NoEmptyCatchClause(no_empty_catch_clause @ NoEmptyCatchClauseRule),
    NoElseClause(no_else_clause @ NoElseClauseRule),
    NoClosingTag(no_closing_tag @ NoClosingTagRule),
    NoBooleanFlagParameter(no_boolean_flag_parameter @ NoBooleanFlagParameterRule),
    NoAssignInArgument(no_assign_in_argument @ NoAssignInArgumentRule),
    NoMissingFormatArgument(no_missing_format_argument @ NoMissingFormatArgumentRule),
    NoAssignInCondition(no_assign_in_condition @ NoAssignInConditionRule),
    NoFullyQualifiedGlobalClassLike(no_fully_qualified_global_class_like @ NoFullyQualifiedGlobalClassLikeRule),
    NoFullyQualifiedGlobalConstant(no_fully_qualified_global_constant @ NoFullyQualifiedGlobalConstantRule),
    NoFullyQualifiedGlobalFunction(no_fully_qualified_global_function @ NoFullyQualifiedGlobalFunctionRule),
    NoAliasFunction(no_alias_function @ NoAliasFunctionRule),
    LowercaseTypeHint(lowercase_type_hint @ LowercaseTypeHintRule),
    IdentityComparison(identity_comparison @ IdentityComparisonRule),
    SuspiciousExplodeArguments(suspicious_explode_arguments @ SuspiciousExplodeArgumentsRule),
    IneffectiveFormatIgnoreNext(ineffective_format_ignore_next @ IneffectiveFormatIgnoreNextRule),
    InlineVariableReturn(inline_variable_return @ InlineVariableReturnRule),
    IneffectiveFormatIgnoreRegion(ineffective_format_ignore_region @ IneffectiveFormatIgnoreRegionRule),
    InstanceofStringable(instanceof_stringable @ InstanceofStringableRule),
    InterfaceName(interface_name @ InterfaceNameRule),
    InvalidOpenTag(invalid_open_tag @ InvalidOpenTagRule),
    FileName(file_name @ FileNameRule),
    FunctionName(function_name @ FunctionNameRule),
    ExplicitOctal(explicit_octal @ ExplicitOctalRule),
    ReadableLiteral(readable_literal @ ReadableLiteralRule),
    ExplicitNullableParam(explicit_nullable_param @ ExplicitNullableParamRule),
    PreferArrowFunction(prefer_arrow_function @ PreferArrowFunctionRule),
    PreparedSql(prepared_sql @ PreparedSqlRule),
    PreferEarlyContinue(prefer_early_continue @ PreferEarlyContinueRule),
    PreferEarlyReturn(prefer_early_return @ PreferEarlyReturnRule),
    PreferStaticClosure(prefer_static_closure @ PreferStaticClosureRule),
    PreferTestAttribute(prefer_test_attribute @ PreferTestAttributeRule),
    PreferViewArray(prefer_view_array @ PreferViewArrayRule),
    PreferWhileLoop(prefer_while_loop @ PreferWhileLoopRule),
    PslArrayFunctions(psl_array_functions @ PslArrayFunctionsRule),
    PslDataStructures(psl_data_structures @ PslDataStructuresRule),
    PslDatetime(psl_datetime @ PslDatetimeRule),
    PslMathFunctions(psl_math_functions @ PslMathFunctionsRule),
    PslOutput(psl_output @ PslOutputRule),
    PslRandomnessFunctions(psl_randomness_functions @ PslRandomnessFunctionsRule),
    PslRegexFunctions(psl_regex_functions @ PslRegexFunctionsRule),
    PslSleepFunctions(psl_sleep_functions @ PslSleepFunctionsRule),
    PslStringFunctions(psl_string_functions @ PslStringFunctionsRule),
    StrContains(str_contains @ StrContainsRule),
    StrStartsWith(str_starts_with @ StrStartsWithRule),
    StrictBehavior(strict_behavior @ StrictBehaviorRule),
    StrictTypes(strict_types @ StrictTypesRule),
    TaggedFixme(tagged_fixme @ TaggedFixmeRule),
    TaggedTodo(tagged_todo @ TaggedTodoRule),
    TooManyEnumCases(too_many_enum_cases @ TooManyEnumCasesRule),
    TooManyMethods(too_many_methods @ TooManyMethodsRule),
    TooManyProperties(too_many_properties @ TooManyPropertiesRule),
    TraitName(trait_name @ TraitNameRule),
    ValidatedSanitizedInput(validated_sanitized_input @ ValidatedSanitizedInputRule),
    ValidDocblock(valid_docblock @ ValidDocblockRule),
    VariableName(variable_name @ VariableNameRule),
    ConstantCondition(constant_condition @ ConstantConditionRule),
    NoArrayAccumulationInLoop(no_array_accumulation_in_loop @ NoArrayAccumulationInLoopRule),
    PreferArraySpread(prefer_array_spread @ PreferArraySpreadRule),
    NoIniSet(no_ini_set @ NoIniSetRule),
    NoParameterShadowing(no_parameter_shadowing @ NoParameterShadowingRule),
    NoInline(no_inline @ NoInlineRule),
    NoSideEffectsWithDeclarations(no_side_effects_with_declarations @ NoSideEffectsWithDeclarationsRule),
    NoInsecureComparison(no_insecure_comparison @ NoInsecureComparisonRule),
    NoLiteralPassword(no_literal_password @ NoLiteralPasswordRule),
    TaintedDataToSink(tainted_data_to_sink @ TaintedDataToSinkRule),
    SensitiveParameter(sensitive_parameter @ SensitiveParameterRule),
    PropertyName(property_name @ PropertyNameRule),
    NoUnsafeFinally(no_unsafe_finally @ NoUnsafeFinallyRule),
    StrictAssertions(strict_assertions @ StrictAssertionsRule),
    UseSpecificAssertions(use_specific_assertions @ UseSpecificAssertionsRule),
    NoRequestAll(no_request_all @ NoRequestAllRule),
    NoServiceStateMutation(no_service_state_mutation @ NoServiceStateMutationRule),
    MiddlewareInRoutes(middleware_in_routes @ MiddlewareInRoutesRule),
    UseCompoundAssignment(use_compound_assignment @ UseCompoundAssignmentRule),
    RequirePregQuoteDelimiter(require_preg_quote_delimiter @ RequirePregQuoteDelimiterRule),
    RequireNamespace(require_namespace @ RequireNamespaceRule),
    SortedIntegerKeys(sorted_integer_keys @ SortedIntegerKeysRule),
    StringStyle(string_style @ StringStyleRule),
    SingleClassPerFile(single_class_per_file @ SingleClassPerFileRule),
    YodaConditions(yoda_conditions @ YodaConditionsRule),
    UseWpFunctions(use_wp_functions @ UseWpFunctionsRule),
    NoDirectDbQuery(no_direct_db_query @ NoDirectDbQueryRule),
    NoImplicitModelQuery(no_implicit_model_query @ NoImplicitModelQueryRule),
    NoDbSchemaChange(no_db_schema_change @ NoDbSchemaChangeRule),
    NoUnescapedOutput(no_unescaped_output @ NoUnescapedOutputRule),
    NoRolesAsCapabilities(no_roles_as_capabilities @ NoRolesAsCapabilitiesRule),
    NoLiteralNamespaceString(no_literal_namespace_string @ NoLiteralNamespaceStringRule),
    NoShortBoolCast(no_short_bool_cast @ NoShortBoolCastRule),
    NoAlternativeSyntax(no_alternative_syntax @ NoAlternativeSyntaxRule),
    PreferPreIncrement(prefer_pre_increment @ PreferPreIncrementRule),
    PreferSelfReturnType(prefer_self_return_type @ PreferSelfReturnTypeRule),
    PreferSelf(prefer_self @ PreferSelfRule),
    PreferNullCoalescingAssignment(prefer_null_coalescing_assignment @ PreferNullCoalescingAssignmentRule),
    SwitchContinueToBreak(switch_continue_to_break @ SwitchContinueToBreakRule),
    MissingDocs(missing_docs @ MissingDocsRule),
    NoNullPropertyInit(no_null_property_init @ NoNullPropertyInitRule),
    PreferExplodeOverPregSplit(prefer_explode_over_preg_split @ PreferExplodeOverPregSplitRule),
    PreferPipe(prefer_pipe @ PreferPipeRule),
}
