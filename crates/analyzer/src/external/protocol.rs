//! Stable binary messages for worker-backed analyzer providers.

#![allow(clippy::big_endian_bytes, reason = "network byte order is part of the stable analyzer wire format")]

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use std::time::Instant;

use foldhash::HashSet;
use foldhash::fast::RandomState;

use mago_algebra::assertion_set::Conjunction;
use mago_codex::assertion::Assertion;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::property::PropertyMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::misc::VariableIdentifier;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::alias::TAlias;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::key_template::resolve_free_key_templates;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::callable::TCallableConstraint;
use mago_codex::ttype::atomic::callable::TCallableSignature;
use mago_codex::ttype::atomic::callable::parameter::TCallableParameter;
use mago_codex::ttype::atomic::conditional::TConditional;
use mago_codex::ttype::atomic::derived::TDerived;
use mago_codex::ttype::atomic::derived::index_access::TIndexAccess;
use mago_codex::ttype::atomic::derived::int_mask::TIntMask;
use mago_codex::ttype::atomic::derived::int_mask_of::TIntMaskOf;
use mago_codex::ttype::atomic::derived::intersection::TDerivedIntersection;
use mago_codex::ttype::atomic::derived::key_of::TKeyOf;
use mago_codex::ttype::atomic::derived::new::TNew;
use mago_codex::ttype::atomic::derived::properties_of::TPropertiesOf;
use mago_codex::ttype::atomic::derived::template_type::TTemplateType;
use mago_codex::ttype::atomic::derived::value_of::TValueOf;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::iterable::TIterable;
use mago_codex::ttype::atomic::mixed::TMixed;
use mago_codex::ttype::atomic::mixed::truthiness::TMixedTruthiness;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::has_method::TObjectHasMethod;
use mago_codex::ttype::atomic::object::has_property::TObjectHasProperty;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::atomic::object::with_properties::TObjectWithProperties;
use mago_codex::ttype::atomic::reference::TGlobalReferenceSelector;
use mago_codex::ttype::atomic::reference::TReference;
use mago_codex::ttype::atomic::reference::TReferenceMemberSelector;
use mago_codex::ttype::atomic::resource::TResource;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::bool::TBool;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeStringKind;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringCasing;
use mago_codex::ttype::atomic::scalar::string::TStringLiteral;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::expander::expand_union;
use mago_codex::ttype::get_bool;
use mago_codex::ttype::get_false;
use mago_codex::ttype::get_float;
use mago_codex::ttype::get_int;
use mago_codex::ttype::get_keyed_array;
use mago_codex::ttype::get_list;
use mago_codex::ttype::get_literal_string;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_non_empty_string;
use mago_codex::ttype::get_non_negative_int;
use mago_codex::ttype::get_object;
use mago_codex::ttype::get_string;
use mago_codex::ttype::get_true;
use mago_codex::ttype::template::variance::Variance;
use mago_codex::ttype::union::TUnion;
use mago_codex::visibility::Visibility;
use mago_database::file::File;
use mago_extension::PayloadReader;
use mago_extension::PayloadWriter;
use mago_extension::source::write_node_kind_table;
use mago_php_version::PHPVersion;
use mago_reporting::AnnotationKind;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::NodeKind;
use mago_text_edit::Safety;
use mago_word::Word;
use mago_word::WordSet;
use mago_word::ascii_lowercase_word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::external::AnalysisHookRegistration;
use crate::external::AttributedClassInitializer;
use crate::external::AttributedEntryPoint;
use crate::external::ClassInitializerProvider;
use crate::external::ClassLikeAnalysisHookRegistration;
use crate::external::CodebaseScanHookRegistration;
use crate::external::DeclarativeClassInitializer;
use crate::external::EffectivePropertyType;
use crate::external::EntryPoint;
use crate::external::ExternalAnalysisSession;
use crate::external::ExternalExtension;
use crate::external::ExternalPlugin;
use crate::external::FunctionProvider;
use crate::external::FunctionTarget;
use crate::external::IssueFilterHookRegistration;
use crate::external::MethodCallAnalysisHookRegistration;
use crate::external::MethodProvider;
use crate::external::MethodTarget;
use crate::external::NODE_REQUIREMENTS_ALL;
use crate::external::NodeAnalysisHookRegistration;
use crate::external::PropertyAccessKind;
use crate::external::PropertyProvider;
use crate::external::PropertyTarget;
use crate::external::ProviderRegistration;
use crate::external::error::ExternalAnalyzerError;
use crate::external::error::protocol;
use crate::external::metadata;
use crate::invocation::EffectiveCallableSignature;
use crate::invocation::Invocation;
use crate::invocation::MethodInvocationKind;
use crate::invocation::MethodTargetContext;

pub const ANALYZER_PROTOCOL_MAGIC: [u8; 4] = *b"MANA";
pub const ANALYZER_PROTOCOL_MAJOR: u16 = 2;
pub const ANALYZER_PROTOCOL_MINOR: u16 = 5;

const HEADER_LENGTH: usize = 12;
const INITIAL_MESSAGE_CAPACITY: usize = 256;
const DESCRIBE_REQUEST: u16 = 1;
const RETURN_TYPE_REQUEST: u16 = 2;
const TYPE_COMPARISON_REQUEST: u16 = 3;
const INITIALIZE_REQUEST: u16 = 11;
const CALLABLE_SIGNATURE_REQUEST: u16 = 12;
const PROPERTY_TYPE_REQUEST: u16 = 13;
const PROPERTY_INITIALIZATION_REQUEST: u16 = 14;
const ISSUE_FILTER_REQUEST: u16 = 15;
const TYPE_COMPARISON_BATCH_REQUEST: u16 = 16;
const CLASS_INITIALIZER_REQUEST: u16 = 17;
const ASSERTION_REQUEST: u16 = 18;
pub(super) const CODEBASE_SCAN_REQUEST: u16 = 19;
const THROW_TYPE_REQUEST: u16 = 20;
const EXPRESSION_THROW_TYPE_REQUEST: u16 = 21;
const DESCRIBE_RESPONSE: u16 = 0x8001;
const RETURN_TYPE_RESPONSE: u16 = 0x8002;
const TYPE_COMPARISON_RESPONSE: u16 = 0x8003;
const INITIALIZE_RESPONSE: u16 = 0x800B;
const CALLABLE_SIGNATURE_RESPONSE: u16 = 0x800C;
const PROPERTY_TYPE_RESPONSE: u16 = 0x800D;
const PROPERTY_INITIALIZATION_RESPONSE: u16 = 0x800E;
const ISSUE_FILTER_RESPONSE: u16 = 0x800F;
const TYPE_COMPARISON_BATCH_RESPONSE: u16 = 0x8010;
const CLASS_INITIALIZER_RESPONSE: u16 = 0x8011;
const ASSERTION_RESPONSE: u16 = 0x8012;
const CODEBASE_SCAN_RESPONSE: u16 = 0x8013;
const THROW_TYPE_RESPONSE: u16 = 0x8014;
const MAXIMUM_EXTENSIONS: usize = 0x4000;
const MAXIMUM_PLUGINS: usize = 0x4000;
const MAXIMUM_PROVIDERS: usize = 0x0001_0000;
const MAXIMUM_TARGETS: usize = 0x0001_0000;
const MAXIMUM_ALIASES: usize = 256;
const MAXIMUM_STUBS: usize = 0x0001_0000;
// Flow-sensitive inference can legitimately build deeply nested shapes after
// repeated writes. Keep a finite protocol guard, but leave enough room for
// complete snapshots from real framework codebases such as Symfony.
const MAXIMUM_TYPE_DEPTH: usize = 256;
const MAXIMUM_TYPE_MEMBERS: usize = 0x0001_0000;
const MAXIMUM_TYPE_COMPARISONS: usize = 0x0001_0000;
const MAXIMUM_ISSUES: usize = 1_000_000;

const TARGET_EXACT: u8 = 1;
const TARGET_PREFIX: u8 = 2;
const TARGET_NAMESPACE: u8 = 3;
const INVOCATION_FUNCTION: u8 = 1;
const INVOCATION_INSTANCE_METHOD: u8 = 2;
const INVOCATION_STATIC_METHOD: u8 = 3;

const TYPE_REFERENCE: u8 = 0;
const TYPE_MIXED: u8 = 1;
const TYPE_NEVER: u8 = 2;
const TYPE_NULL: u8 = 3;
const TYPE_VOID: u8 = 4;
const TYPE_BOOL: u8 = 5;
const TYPE_TRUE: u8 = 6;
const TYPE_FALSE: u8 = 7;
const TYPE_INT: u8 = 8;
const TYPE_FLOAT: u8 = 9;
const TYPE_STRING: u8 = 10;
const TYPE_LITERAL_STRING: u8 = 11;
const TYPE_OBJECT: u8 = 12;
const TYPE_NAMED_OBJECT: u8 = 13;
const TYPE_ARRAY: u8 = 14;
const TYPE_LIST: u8 = 15;
const TYPE_UNION: u8 = 16;
const TYPE_NON_NEGATIVE_INT: u8 = 17;
const TYPE_NON_EMPTY_STRING: u8 = 18;
const TYPE_LITERAL_INT: u8 = 19;
const TYPE_COMPLETE: u8 = 20;

const TYPE_COMPARISON_EQUAL: u8 = 1;
const TYPE_COMPARISON_CONTAINED_BY: u8 = 2;
const TYPE_COMPARISON_CAN_BE_IDENTICAL: u8 = 3;

const SNAPSHOT_SCALAR: u8 = 1;
const SNAPSHOT_CALLABLE: u8 = 2;
const SNAPSHOT_MIXED: u8 = 3;
const SNAPSHOT_OBJECT: u8 = 4;
const SNAPSHOT_ARRAY: u8 = 5;
const SNAPSHOT_ITERABLE: u8 = 6;
const SNAPSHOT_RESOURCE: u8 = 7;
const SNAPSHOT_REFERENCE: u8 = 8;
const SNAPSHOT_GENERIC_PARAMETER: u8 = 9;
const SNAPSHOT_VARIABLE: u8 = 10;
const SNAPSHOT_CONDITIONAL: u8 = 11;
const SNAPSHOT_DERIVED: u8 = 12;
const SNAPSHOT_ALIAS: u8 = 13;
const SNAPSHOT_NEVER: u8 = 14;
const SNAPSHOT_NULL: u8 = 15;
const SNAPSHOT_VOID: u8 = 16;
const SNAPSHOT_PLACEHOLDER: u8 = 17;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Registration {
    pub extensions: Vec<ExternalExtension>,
    pub plugins: Vec<ExternalPlugin>,
    pub has_worker_reducer: bool,
    pub function_providers: Vec<FunctionProvider>,
    pub method_providers: Vec<MethodProvider>,
    pub function_throw_type_providers: Vec<FunctionProvider>,
    pub method_throw_type_providers: Vec<MethodProvider>,
    pub expression_throw_type_providers: Vec<ExpressionThrowTypeProviderRegistration>,
    pub function_assertion_providers: Vec<FunctionProvider>,
    pub method_assertion_providers: Vec<MethodProvider>,
    pub property_providers: Vec<PropertyProvider>,
    pub property_initialization_providers: Vec<PropertyProvider>,
    pub class_initializer_providers: Vec<ClassInitializerProvider>,
    pub entry_points: Vec<EntryPoint>,
    pub attributed_entry_points: Vec<AttributedEntryPoint>,
    pub class_initializers: Vec<DeclarativeClassInitializer>,
    pub attributed_class_initializers: Vec<AttributedClassInitializer>,
    pub issue_filter_hooks: Vec<IssueFilterHookRegistration>,
    pub node_analysis_hooks: Vec<NodeAnalysisHookRegistration>,
    pub method_call_analysis_hooks: Vec<MethodCallAnalysisHookRegistration>,
    pub class_like_analysis_hooks: Vec<ClassLikeAnalysisHookRegistration>,
    pub codebase_scan_hooks: Vec<CodebaseScanHookRegistration>,
    pub initialization_plugins: Vec<u16>,
    pub before_analysis_plugins: Vec<u16>,
    pub after_file_analysis_plugins: Vec<u16>,
    pub node_analysis_plugins: Vec<u16>,
    pub after_analysis_plugins: Vec<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ExpressionThrowTypeProviderRegistration {
    pub plugin: u16,
    pub index: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct InitializationStub {
    pub plugin: u16,
    pub filename: Vec<u8>,
    pub contents: Vec<u8>,
}

pub(super) struct ReturnTypeRequest<'type_info> {
    pub payload: Vec<u8>,
    pub memoize: bool,
    pub types: Vec<Cow<'type_info, TUnion>>,
    pub receiver_type_count: usize,
    pub snapshotted_types: usize,
    pub arguments: usize,
    pub typed_arguments: usize,
    pub type_snapshot_duration: Duration,
}

pub(super) struct PropertyTypeRequest<'type_info> {
    pub payload: Vec<u8>,
    pub types: Vec<Cow<'type_info, TUnion>>,
    pub snapshotted_types: usize,
    pub type_snapshot_duration: Duration,
}

pub(super) struct ExpressionThrowTypeRequest<'type_info> {
    pub payload: Vec<u8>,
    pub types: Vec<Cow<'type_info, TUnion>>,
    pub type_snapshot_duration: Duration,
}

pub(super) fn resolve_type_handle<'type_info>(
    types: &'type_info [Cow<'_, TUnion>],
    handle: usize,
) -> Option<&'type_info TUnion> {
    types.get(handle).map(Cow::as_ref)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NestedRequestKind {
    TypeComparison,
    TypeComparisonBatch(usize),
    CodebaseQuery,
    AnalysisQuery,
    SymbolReferenceQuery,
}

pub(super) fn encode_describe_request(php_version: PHPVersion, strict_arithmetic: bool) -> Vec<u8> {
    let mut writer = message_writer(DESCRIBE_REQUEST);
    writer.write_u32(php_version.to_version_id());
    writer.write_u8(u8::from(strict_arithmetic));
    write_node_kind_table(&mut writer);
    writer.finish()
}

pub(super) fn decode_codebase_scan_response(payload: &[u8]) -> Result<(), ExternalAnalyzerError> {
    message_reader(payload, CODEBASE_SCAN_RESPONSE)?.finish()?;
    Ok(())
}

pub(super) fn encode_initialization_request(plugins: &[u16]) -> Result<Vec<u8>, ExternalAnalyzerError> {
    let mut writer = message_writer(INITIALIZE_REQUEST);
    writer.write_length(plugins.len())?;
    for plugin in plugins {
        writer.write_u16(*plugin);
    }

    Ok(writer.finish())
}

pub(super) fn decode_initialization_response(
    payload: &[u8],
    expected_plugins: &[u16],
) -> Result<Vec<InitializationStub>, ExternalAnalyzerError> {
    let mut reader = message_reader(payload, INITIALIZE_RESPONSE)?;
    let plugin_count = reader.read_count("initialized plugins", MAXIMUM_PLUGINS)?;
    if plugin_count != expected_plugins.len() {
        return Err(protocol(format!(
            "worker initialized {plugin_count} plugins, but Mago requested {}",
            expected_plugins.len()
        )));
    }

    let mut stubs = Vec::new();
    for expected_plugin in expected_plugins {
        let plugin = reader.read_u16("initialized plugin index")?;
        if plugin != *expected_plugin {
            return Err(protocol(format!(
                "worker initialized plugin index {plugin}, but Mago expected {expected_plugin}"
            )));
        }

        let stub_count = reader.read_count("external stubs", MAXIMUM_STUBS)?;
        let mut filenames = HashSet::with_capacity_and_hasher(stub_count, RandomState::default());
        for _ in 0..stub_count {
            let filename = non_empty(reader.read_bytes("external stub filename")?.to_vec(), "external stub filename")?;
            if filename.contains(&0) {
                return Err(protocol("external stub filename contains NUL"));
            }

            if !filenames.insert(filename.clone()) {
                return Err(protocol(format!(
                    "plugin {plugin} returned external stub `{}` more than once",
                    String::from_utf8_lossy(&filename)
                )));
            }

            let contents = reader.read_bytes("external stub contents")?.to_vec();
            stubs.push(InitializationStub { plugin, filename, contents });
        }
    }

    reader.finish()?;
    Ok(stubs)
}

pub(super) fn decode_registration(payload: &[u8]) -> Result<Registration, ExternalAnalyzerError> {
    let mut reader = message_reader(payload, DESCRIBE_RESPONSE)?;
    let extension_count = reader.read_count("extensions", MAXIMUM_EXTENSIONS)?;
    if extension_count == 0 {
        return Err(protocol("worker registration contains no extensions"));
    }

    let mut extensions = Vec::with_capacity(extension_count);
    let mut plugins = Vec::new();
    let mut function_providers = Vec::new();
    let mut method_providers = Vec::new();
    let mut function_throw_type_providers = Vec::new();
    let mut method_throw_type_providers = Vec::new();
    let mut expression_throw_type_providers = Vec::new();
    let mut function_assertion_providers = Vec::new();
    let mut method_assertion_providers = Vec::new();
    let mut property_providers = Vec::new();
    let mut property_initialization_providers = Vec::new();
    let mut class_initializer_providers = Vec::new();
    let mut entry_points = Vec::new();
    let mut attributed_entry_points = Vec::new();
    let mut class_initializers = Vec::new();
    let mut attributed_class_initializers = Vec::new();
    let mut issue_filter_hooks = Vec::new();
    let mut node_analysis_hooks = Vec::new();
    let mut method_call_analysis_hooks = Vec::new();
    let mut class_like_analysis_hooks = Vec::new();
    let mut codebase_scan_hooks = Vec::new();
    let mut initialization_plugins = Vec::new();
    let mut before_analysis_plugins = Vec::new();
    let mut after_file_analysis_plugins = Vec::new();
    let mut node_analysis_plugins = Vec::new();
    let mut after_analysis_plugins = Vec::new();
    let mut has_worker_reducer = false;
    for _ in 0..extension_count {
        let extension_identifier = non_empty(reader.read_string("extension identifier")?, "extension identifier")?;
        let extension_name = non_empty(reader.read_string("extension name")?, "extension name")?;
        let extension_version = non_empty(reader.read_string("extension version")?, "extension version")?;
        has_worker_reducer |= reader.read_bool("worker reducer flag")?;
        let plugin_count = reader.read_count("plugins", MAXIMUM_PLUGINS)?;
        let mut extension_plugins = Vec::with_capacity(plugin_count);
        for _ in 0..plugin_count {
            let identifier = non_empty(reader.read_string("plugin identifier")?, "plugin identifier")?;
            let name = non_empty(reader.read_string("plugin name")?, "plugin name")?;
            let description = non_empty(reader.read_string("plugin description")?, "plugin description")?;
            let default_enabled = reader.read_bool("plugin default-enabled flag")?;
            let lifecycle = reader.read_u8("plugin lifecycle flags")?;
            if lifecycle & !0b1_1111 != 0 {
                return Err(protocol(format!("plugin `{identifier}` has unknown lifecycle flags {lifecycle:#04x}")));
            }
            let index =
                u16::try_from(plugins.len()).map_err(|_| protocol("worker registered more than 65,536 plugins"))?;
            if lifecycle & 1 != 0 {
                before_analysis_plugins.push(index);
            }
            if lifecycle & 2 != 0 {
                after_file_analysis_plugins.push(index);
            }
            if lifecycle & 4 != 0 {
                after_analysis_plugins.push(index);
            }

            if lifecycle & 8 != 0 {
                initialization_plugins.push(index);
            }

            let alias_count = reader.read_count("plugin aliases", MAXIMUM_ALIASES)?;
            let mut aliases = Vec::with_capacity(alias_count);
            for _ in 0..alias_count {
                aliases.push(non_empty(reader.read_string("plugin alias")?, "plugin alias")?);
            }

            function_providers.extend(read_providers(
                &mut reader,
                index,
                "function providers",
                "function provider",
                read_capabilities,
                read_function_target,
            )?);
            method_providers.extend(read_providers(
                &mut reader,
                index,
                "method providers",
                "method provider",
                read_capabilities,
                read_method_target,
            )?);
            function_throw_type_providers.extend(read_providers(
                &mut reader,
                index,
                "function throw-type providers",
                "function throw-type provider",
                no_capabilities,
                read_function_target,
            )?);
            method_throw_type_providers.extend(read_providers(
                &mut reader,
                index,
                "method throw-type providers",
                "method throw-type provider",
                no_capabilities,
                read_method_target,
            )?);
            let expression_provider_count = reader.read_count("expression throw-type providers", MAXIMUM_PROVIDERS)?;
            for _ in 0..expression_provider_count {
                expression_throw_type_providers.push(ExpressionThrowTypeProviderRegistration {
                    plugin: index,
                    index: reader.read_u16("expression throw-type provider index")?,
                });
            }
            property_providers.extend(read_providers(
                &mut reader,
                index,
                "property providers",
                "property provider",
                no_capabilities,
                read_property_target,
            )?);
            property_initialization_providers.extend(read_providers(
                &mut reader,
                index,
                "property initialization providers",
                "property initialization provider",
                no_capabilities,
                read_property_target,
            )?);
            class_initializer_providers.extend(read_providers(
                &mut reader,
                index,
                "class initializer providers",
                "class initializer provider",
                no_capabilities,
                read_class_target,
            )?);

            let entry_point_count = reader.read_count("entry points", MAXIMUM_TARGETS)?;
            for _ in 0..entry_point_count {
                let class = non_empty(reader.read_bytes("entry point class")?.to_vec(), "entry point class")?;
                let method = non_empty(reader.read_bytes("entry point method")?.to_vec(), "entry point method")?;
                validate_method_pattern(&class)?;
                validate_method_pattern(&method)?;
                entry_points.push(EntryPoint {
                    plugin: index,
                    source: ascii_lowercase_word(identifier.as_bytes()),
                    target: MethodTarget { class, method },
                });
            }

            let attributed_entry_point_count = reader.read_count("attributed entry points", MAXIMUM_TARGETS)?;
            for _ in 0..attributed_entry_point_count {
                let class = non_empty(
                    reader.read_bytes("attributed entry point class")?.to_vec(),
                    "attributed entry point class",
                )?;
                let attribute =
                    non_empty(reader.read_bytes("entry point attribute")?.to_vec(), "entry point attribute")?;
                validate_method_pattern(&class)?;
                if !is_valid_symbol_name(&attribute) {
                    return Err(protocol("entry point attribute must be a valid PHP class-like name"));
                }
                attributed_entry_points.push(AttributedEntryPoint {
                    plugin: index,
                    source: ascii_lowercase_word(identifier.as_bytes()),
                    class,
                    attribute,
                });
            }

            let class_initializer_count = reader.read_count("class initializers", MAXIMUM_TARGETS)?;
            for _ in 0..class_initializer_count {
                let class =
                    non_empty(reader.read_bytes("class initializer class")?.to_vec(), "class initializer class")?;
                let method =
                    non_empty(reader.read_bytes("class initializer method")?.to_vec(), "class initializer method")?;
                validate_method_pattern(&class)?;
                if !is_valid_identifier(&method) {
                    return Err(protocol("class initializer method must be a valid PHP identifier"));
                }
                class_initializers.push(DeclarativeClassInitializer { plugin: index, class, method });
            }

            let attributed_class_initializer_count =
                reader.read_count("attributed class initializers", MAXIMUM_TARGETS)?;
            for _ in 0..attributed_class_initializer_count {
                let class = non_empty(
                    reader.read_bytes("attributed class initializer class")?.to_vec(),
                    "attributed class initializer class",
                )?;
                let attribute = non_empty(
                    reader.read_bytes("class initializer attribute")?.to_vec(),
                    "class initializer attribute",
                )?;
                validate_method_pattern(&class)?;
                if !is_valid_symbol_name(&attribute) {
                    return Err(protocol("class initializer attribute must be a valid PHP class-like name"));
                }
                attributed_class_initializers.push(AttributedClassInitializer { plugin: index, class, attribute });
            }

            let issue_filter_count = reader.read_count("issue-filter hooks", MAXIMUM_PROVIDERS)?;
            for _ in 0..issue_filter_count {
                let hook_index = reader.read_u16("issue-filter hook index")?;
                let code_count = reader.read_count("issue-filter hook target codes", MAXIMUM_TARGETS)?;
                if code_count == 0 {
                    return Err(protocol(format!("issue-filter hook {hook_index} has no target codes")));
                }

                let mut codes = Vec::with_capacity(code_count);
                for _ in 0..code_count {
                    let code = reader.read_string("issue-filter hook target code")?;
                    if code.is_empty() {
                        return Err(protocol(format!("issue-filter hook {hook_index} targets an empty issue code")));
                    }
                    if codes.contains(&code) {
                        return Err(protocol(format!(
                            "issue-filter hook {hook_index} targets issue code `{code}` more than once"
                        )));
                    }
                    codes.push(code);
                }

                issue_filter_hooks.push(IssueFilterHookRegistration {
                    plugin: index,
                    index: hook_index,
                    capabilities: 0,
                    targets: codes,
                });
            }

            let node_hooks =
                read_analysis_hooks(&mut reader, index, "node-analysis hooks", "node-analysis hook", read_node_target)?;
            let method_call_hooks = read_analysis_hooks(
                &mut reader,
                index,
                "method-call analysis hooks",
                "method-call analysis hook",
                read_method_target,
            )?;
            let class_like_hooks = read_analysis_hooks(
                &mut reader,
                index,
                "class-like analysis hooks",
                "class-like analysis hook",
                read_class_like_target,
            )?;
            let node_analysis = !node_hooks.is_empty() || !method_call_hooks.is_empty() || !class_like_hooks.is_empty();
            if node_analysis {
                node_analysis_plugins.push(index);
            }
            node_analysis_hooks.extend(node_hooks);
            method_call_analysis_hooks.extend(method_call_hooks);
            class_like_analysis_hooks.extend(class_like_hooks);

            function_assertion_providers.extend(read_providers(
                &mut reader,
                index,
                "function assertion providers",
                "function assertion provider",
                read_memoization,
                read_function_target,
            )?);
            method_assertion_providers.extend(read_providers(
                &mut reader,
                index,
                "method assertion providers",
                "method assertion provider",
                read_memoization,
                read_method_target,
            )?);
            codebase_scan_hooks.extend(read_providers(
                &mut reader,
                index,
                "codebase-scan hooks",
                "codebase-scan hook",
                no_capabilities,
                read_source_file_target,
            )?);

            let plugin = ExternalPlugin {
                index,
                extension: extension_identifier.clone(),
                identifier,
                name,
                description,
                aliases,
                default_enabled,
                initialization: lifecycle & 8 != 0,
                before_analysis: lifecycle & 1 != 0,
                after_file_analysis: lifecycle & 2 != 0,
                after_file_expression_types: lifecycle & 16 != 0,
                node_analysis,
                after_analysis: lifecycle & 4 != 0,
                capabilities: Vec::new(),
            };

            extension_plugins.push(plugin.clone());
            plugins.push(plugin);
        }

        extensions.push(ExternalExtension {
            identifier: extension_identifier,
            name: extension_name,
            version: extension_version,
            plugins: extension_plugins,
        });
    }

    reader.finish()?;
    validate_provider_indices(
        function_providers.iter().map(|provider| provider.index),
        "function return-type provider",
    )?;

    validate_provider_indices(method_providers.iter().map(|provider| provider.index), "method return-type provider")?;
    validate_provider_indices(
        function_throw_type_providers.iter().map(|provider| provider.index),
        "function throw-type provider",
    )?;
    validate_provider_indices(
        method_throw_type_providers.iter().map(|provider| provider.index),
        "method throw-type provider",
    )?;
    validate_provider_indices(
        expression_throw_type_providers.iter().map(|provider| provider.index),
        "expression throw-type provider",
    )?;
    validate_provider_indices(property_providers.iter().map(|provider| provider.index), "property type provider")?;
    validate_provider_indices(
        property_initialization_providers.iter().map(|provider| provider.index),
        "property initialization provider",
    )?;
    validate_provider_indices(
        class_initializer_providers.iter().map(|provider| provider.index),
        "class initializer provider",
    )?;
    validate_provider_indices(issue_filter_hooks.iter().map(|hook| hook.index), "issue-filter hook")?;
    validate_provider_indices(node_analysis_hooks.iter().map(|hook| hook.index), "node-analysis hook")?;
    validate_provider_indices(method_call_analysis_hooks.iter().map(|hook| hook.index), "method-call analysis hook")?;
    validate_provider_indices(class_like_analysis_hooks.iter().map(|hook| hook.index), "class-like analysis hook")?;
    validate_provider_indices(
        function_assertion_providers.iter().map(|provider| provider.index),
        "function assertion provider",
    )?;
    validate_provider_indices(
        method_assertion_providers.iter().map(|provider| provider.index),
        "method assertion provider",
    )?;
    validate_provider_indices(codebase_scan_hooks.iter().map(|hook| hook.index), "codebase-scan hook")?;

    let capabilities_of = |plugin: u16| {
        [
            (initialization_plugins.contains(&plugin), "initialization-hook"),
            (codebase_scan_hooks.iter().any(|hook| hook.plugin == plugin), "codebase-scan-hook"),
            (function_providers.iter().any(|provider| provider.plugin == plugin), "function-return-type-provider"),
            (method_providers.iter().any(|provider| provider.plugin == plugin), "method-return-type-provider"),
            (
                function_throw_type_providers.iter().any(|provider| provider.plugin == plugin),
                "function-throw-type-provider",
            ),
            (
                method_throw_type_providers.iter().any(|provider| provider.plugin == plugin),
                "method-throw-type-provider",
            ),
            (
                expression_throw_type_providers.iter().any(|provider| provider.plugin == plugin),
                "expression-throw-type-provider",
            ),
            (
                function_assertion_providers.iter().any(|provider| provider.plugin == plugin),
                "function-assertion-provider",
            ),
            (method_assertion_providers.iter().any(|provider| provider.plugin == plugin), "method-assertion-provider"),
            (property_providers.iter().any(|provider| provider.plugin == plugin), "property-type-provider"),
            (
                property_initialization_providers.iter().any(|provider| provider.plugin == plugin),
                "property-initialization-provider",
            ),
            (
                class_initializer_providers.iter().any(|provider| provider.plugin == plugin),
                "class-initializer-provider",
            ),
            (entry_points.iter().any(|entry_point| entry_point.plugin == plugin), "entry-point"),
            (attributed_entry_points.iter().any(|entry_point| entry_point.plugin == plugin), "attributed-entry-point"),
            (class_initializers.iter().any(|initializer| initializer.plugin == plugin), "class-initializer"),
            (
                attributed_class_initializers.iter().any(|initializer| initializer.plugin == plugin),
                "attributed-class-initializer",
            ),
            (issue_filter_hooks.iter().any(|hook| hook.plugin == plugin), "issue-filter-hook"),
            (before_analysis_plugins.contains(&plugin), "before-analysis-hook"),
            (after_file_analysis_plugins.contains(&plugin), "after-file-analysis-hook"),
            (node_analysis_hooks.iter().any(|hook| hook.plugin == plugin), "node-analysis-hook"),
            (method_call_analysis_hooks.iter().any(|hook| hook.plugin == plugin), "method-call-analysis-hook"),
            (class_like_analysis_hooks.iter().any(|hook| hook.plugin == plugin), "class-like-analysis-hook"),
            (after_analysis_plugins.contains(&plugin), "after-analysis-hook"),
        ]
        .into_iter()
        .filter_map(|(registered, capability)| registered.then_some(capability))
        .collect::<Vec<_>>()
    };
    for plugin in plugins.iter_mut().chain(extensions.iter_mut().flat_map(|extension| extension.plugins.iter_mut())) {
        plugin.capabilities = capabilities_of(plugin.index);
    }

    Ok(Registration {
        extensions,
        plugins,
        has_worker_reducer,
        function_providers,
        method_providers,
        function_throw_type_providers,
        method_throw_type_providers,
        expression_throw_type_providers,
        function_assertion_providers,
        method_assertion_providers,
        property_providers,
        property_initialization_providers,
        class_initializer_providers,
        entry_points,
        attributed_entry_points,
        class_initializers,
        attributed_class_initializers,
        issue_filter_hooks,
        node_analysis_hooks,
        method_call_analysis_hooks,
        class_like_analysis_hooks,
        codebase_scan_hooks,
        initialization_plugins,
        before_analysis_plugins,
        after_file_analysis_plugins,
        node_analysis_plugins,
        after_analysis_plugins,
    })
}

fn read_providers<T>(
    reader: &mut PayloadReader<'_>,
    plugin: u16,
    list: &'static str,
    description: &'static str,
    read_capabilities: fn(&mut PayloadReader<'_>, u16, &'static str) -> Result<u8, ExternalAnalyzerError>,
    read_target: fn(&mut PayloadReader<'_>, u16, &'static str) -> Result<T, ExternalAnalyzerError>,
) -> Result<Vec<ProviderRegistration<T>>, ExternalAnalyzerError> {
    let count = reader.read_count(list, MAXIMUM_PROVIDERS)?;
    let mut providers = Vec::with_capacity(count);
    for _ in 0..count {
        let index = reader.read_u16(description)?;
        let capabilities = read_capabilities(reader, index, description)?;
        let targets = read_targets(reader, description, index, read_target)?;
        providers.push(ProviderRegistration { plugin, index, capabilities, targets });
    }
    Ok(providers)
}

fn read_capabilities(
    reader: &mut PayloadReader<'_>,
    index: u16,
    description: &'static str,
) -> Result<u8, ExternalAnalyzerError> {
    let capabilities = reader.read_u8("provider capabilities")?;
    if capabilities & !15 != 0 {
        return Err(protocol(format!("{description} {index} has unknown capabilities {capabilities:#04x}")));
    }
    Ok(capabilities)
}

fn no_capabilities(
    _reader: &mut PayloadReader<'_>,
    _index: u16,
    _description: &'static str,
) -> Result<u8, ExternalAnalyzerError> {
    Ok(0)
}

fn read_memoization(
    reader: &mut PayloadReader<'_>,
    _index: u16,
    _description: &'static str,
) -> Result<u8, ExternalAnalyzerError> {
    Ok(u8::from(reader.read_bool("provider memoization flag")?) * super::PROVIDER_MEMOIZED)
}

fn read_targets<T>(
    reader: &mut PayloadReader<'_>,
    description: &'static str,
    index: u16,
    mut read: impl FnMut(&mut PayloadReader<'_>, u16, &'static str) -> Result<T, ExternalAnalyzerError>,
) -> Result<Vec<T>, ExternalAnalyzerError> {
    let count = reader.read_count(description, MAXIMUM_TARGETS)?;
    if count == 0 {
        return Err(protocol(format!("{description} {index} has no targets")));
    }

    let mut targets = Vec::with_capacity(count);
    for _ in 0..count {
        targets.push(read(reader, index, description)?);
    }
    Ok(targets)
}

fn read_analysis_hooks<T>(
    reader: &mut PayloadReader<'_>,
    plugin: u16,
    list: &'static str,
    description: &'static str,
    read_target: fn(&mut PayloadReader<'_>, u16, &'static str) -> Result<T, ExternalAnalyzerError>,
) -> Result<Vec<AnalysisHookRegistration<T>>, ExternalAnalyzerError>
where
    T: Eq + std::hash::Hash,
{
    let count = reader.read_count(list, MAXIMUM_PROVIDERS)?;
    let mut hooks = Vec::with_capacity(count);
    for _ in 0..count {
        let index = reader.read_u16(description)?;
        let requirements = reader.read_u8("analysis hook requirements")?;
        if requirements & !NODE_REQUIREMENTS_ALL != 0 {
            return Err(protocol(format!("{description} {index} has unknown requirements {requirements:#04x}")));
        }
        let targets = read_targets(reader, description, index, read_target)?;
        let mut unique = HashSet::with_capacity_and_hasher(targets.len(), RandomState::default());
        if targets.iter().any(|target| !unique.insert(target)) {
            return Err(protocol(format!("{description} {index} contains a duplicate target")));
        }
        hooks.push(AnalysisHookRegistration { plugin, index, requirements, targets, route: 0 });
    }
    Ok(hooks)
}

fn read_node_target(
    reader: &mut PayloadReader<'_>,
    index: u16,
    _description: &'static str,
) -> Result<NodeKind, ExternalAnalyzerError> {
    let target = reader.read_str("node-analysis hook target")?;
    target.parse().map_err(|_| protocol(format!("node-analysis hook {index} targets unknown node kind `{target}`")))
}

fn read_class_like_target(
    reader: &mut PayloadReader<'_>,
    index: u16,
    _description: &'static str,
) -> Result<Word, ExternalAnalyzerError> {
    let ancestor = non_empty(
        reader.read_bytes("class-like analysis target ancestor")?.to_vec(),
        "class-like analysis target ancestor",
    )?;
    if !is_valid_symbol_name(&ancestor) {
        return Err(protocol(format!("class-like analysis hook {index} target must be a valid PHP class-like name")));
    }
    Ok(ascii_lowercase_word(&ancestor))
}

fn read_function_target(
    reader: &mut PayloadReader<'_>,
    index: u16,
    description: &'static str,
) -> Result<FunctionTarget, ExternalAnalyzerError> {
    let kind = reader.read_u8("function target kind")?;
    let mut value = non_empty(reader.read_bytes("function target")?.to_vec(), "function target")?;
    Ok(match kind {
        TARGET_EXACT => FunctionTarget::Exact(value),
        TARGET_PREFIX => FunctionTarget::Prefix(value),
        TARGET_NAMESPACE => {
            if value.last() != Some(&b'\\') {
                value.push(b'\\');
            }
            FunctionTarget::Prefix(value)
        }
        _ => return Err(protocol(format!("{description} {index} has unknown target kind {kind}"))),
    })
}

fn read_method_target(
    reader: &mut PayloadReader<'_>,
    _index: u16,
    _description: &'static str,
) -> Result<MethodTarget, ExternalAnalyzerError> {
    let class = non_empty(reader.read_bytes("method target class")?.to_vec(), "method target class")?;
    let method = non_empty(reader.read_bytes("method target method")?.to_vec(), "method target method")?;
    validate_method_pattern(&class)?;
    validate_method_pattern(&method)?;
    Ok(MethodTarget { class, method })
}

fn read_property_target(
    reader: &mut PayloadReader<'_>,
    _index: u16,
    _description: &'static str,
) -> Result<PropertyTarget, ExternalAnalyzerError> {
    let class = non_empty(reader.read_bytes("property target class")?.to_vec(), "property target class")?;
    let property = non_empty(reader.read_bytes("property target property")?.to_vec(), "property target property")?;
    validate_method_pattern(&class)?;
    validate_property_pattern(&property)?;
    Ok(PropertyTarget { class, property })
}

fn read_class_target(
    reader: &mut PayloadReader<'_>,
    _index: u16,
    _description: &'static str,
) -> Result<Vec<u8>, ExternalAnalyzerError> {
    let target = non_empty(reader.read_bytes("class target")?.to_vec(), "class target")?;
    validate_method_pattern(&target)?;
    Ok(target)
}

fn read_source_file_target(
    reader: &mut PayloadReader<'_>,
    index: u16,
    _description: &'static str,
) -> Result<String, ExternalAnalyzerError> {
    let target = non_empty(reader.read_string("source-file target")?, "source-file target")?;
    if target.contains('\0') {
        return Err(protocol(format!("codebase-scan hook {index} target contains NUL")));
    }
    Ok(target)
}

#[derive(Clone, Copy)]
pub(super) enum ProviderRequestKind {
    ReturnType,
    CallableSignature,
    Assertion,
    ThrowType,
}

#[derive(Clone, Copy)]
pub(super) enum ProviderTarget<'target> {
    Function(&'target [u8]),
    Method { class: &'target [u8], method: &'target [u8] },
}

#[allow(clippy::too_many_arguments)]
pub(super) fn encode_provider_request<'type_info>(
    request_kind: ProviderRequestKind,
    provider_indices: &[u16],
    target: ProviderTarget<'_>,
    invocation: &Invocation<'_, '_, '_>,
    artifacts: &'type_info AnalysisArtifacts,
    source_file: &File,
    generation: u64,
    memoize: bool,
    trace_enabled: bool,
) -> Result<ReturnTypeRequest<'type_info>, ExternalAnalyzerError> {
    let message_kind = match request_kind {
        ProviderRequestKind::ReturnType => RETURN_TYPE_REQUEST,
        ProviderRequestKind::CallableSignature => CALLABLE_SIGNATURE_REQUEST,
        ProviderRequestKind::Assertion => ASSERTION_REQUEST,
        ProviderRequestKind::ThrowType => THROW_TYPE_REQUEST,
    };
    let mut receiver_type = None;
    let (invocation_kind, class, name) = match target {
        ProviderTarget::Function(name) => (INVOCATION_FUNCTION, None, name),
        ProviderTarget::Method { class, method } => {
            let context = invocation
                .target
                .get_method_context()
                .ok_or_else(|| protocol("external method provider request is missing its method context"))?;
            receiver_type = Some(get_method_receiver_type(context)?);
            let kind = match context.invocation_kind {
                MethodInvocationKind::Instance => INVOCATION_INSTANCE_METHOD,
                MethodInvocationKind::Static => INVOCATION_STATIC_METHOD,
            };
            (kind, Some(class), method)
        }
    };

    encode_return_type_request(
        message_kind,
        provider_indices,
        invocation_kind,
        class,
        receiver_type.as_ref(),
        name,
        invocation,
        artifacts,
        source_file,
        generation,
        memoize,
        trace_enabled,
    )
}

pub(super) fn encode_property_type_request<'type_info>(
    provider_indices: &[u16],
    class: &[u8],
    property: &[u8],
    access: PropertyAccessKind,
    receiver_type: &'type_info TUnion,
    span: mago_span::Span,
    generation: u64,
    trace_enabled: bool,
) -> Result<PropertyTypeRequest<'type_info>, ExternalAnalyzerError> {
    let mut writer = message_writer(PROPERTY_TYPE_REQUEST);
    writer.write_u64(generation);
    writer.write_u16(
        u16::try_from(provider_indices.len()).map_err(|_| protocol("more than u16::MAX providers matched"))?,
    );
    for index in provider_indices {
        writer.write_u16(*index);
    }

    writer.write_bytes(class)?;
    writer.write_bytes(property)?;
    writer.write_u8(match access {
        PropertyAccessKind::Read => 1,
        PropertyAccessKind::Write => 2,
    });
    let snapshot_start = trace_enabled.then(Instant::now);
    let mut references = Vec::new();
    encode_union_snapshot(&mut writer, receiver_type, &mut references, 0)?;
    let type_snapshot_duration = snapshot_start.map_or(Duration::ZERO, |start| start.elapsed());
    writer.write_u32(span.start.offset);
    writer.write_u32(span.end.offset);

    Ok(PropertyTypeRequest {
        payload: writer.finish(),
        snapshotted_types: references.len(),
        types: references.into_iter().map(Cow::Borrowed).collect(),
        type_snapshot_duration,
    })
}

pub(super) fn encode_expression_throw_type_request<'type_info>(
    provider_indices: &[u16],
    expression: &Expression<'_>,
    artifacts: &'type_info AnalysisArtifacts,
    source_file: &File,
    generation: u64,
    trace_enabled: bool,
) -> Result<ExpressionThrowTypeRequest<'type_info>, ExternalAnalyzerError> {
    if provider_indices.is_empty() {
        return Err(protocol("an expression throw-type request must contain at least one provider"));
    }

    let mut writer = message_writer(EXPRESSION_THROW_TYPE_REQUEST);
    writer.write_u64(generation);
    writer.write_u16(
        u16::try_from(provider_indices.len())
            .map_err(|_| protocol("more than u16::MAX expression providers matched"))?,
    );
    for index in provider_indices {
        writer.write_u16(*index);
    }

    writer.write_bytes(&source_file.name)?;
    let span = expression.span();
    writer.write_u32(span.start.offset);
    writer.write_u32(span.end.offset);
    let source = source_file.contents.get(span.start.offset as usize..span.end.offset as usize).unwrap_or_default();
    writer.write_bytes(source)?;

    let expression_type = artifacts.get_expression_type(expression);
    writer.write_bool(expression_type.is_some());
    let mut types = Vec::new();
    let type_snapshot_duration = if let Some(expression_type) = expression_type {
        writer.write_bytes(expression_type.get_id().as_bytes())?;
        let snapshot_start = trace_enabled.then(Instant::now);
        encode_union_snapshot(&mut writer, expression_type, &mut types, 0)?;
        snapshot_start.map_or(Duration::ZERO, |start| start.elapsed())
    } else {
        Duration::ZERO
    };

    Ok(ExpressionThrowTypeRequest {
        payload: writer.finish(),
        types: types.into_iter().map(Cow::Borrowed).collect(),
        type_snapshot_duration,
    })
}

pub(super) fn decode_property_type_response<'type_info>(
    payload: &[u8],
    codebase: &CodebaseMetadata,
    resolve: impl Fn(usize) -> Option<&'type_info TUnion>,
) -> Result<Option<EffectivePropertyType>, ExternalAnalyzerError> {
    let mut reader = message_reader(payload, PROPERTY_TYPE_RESPONSE)?;
    if !reader.read_bool("property type handled flag")? {
        reader.finish()?;
        return Ok(None);
    }

    let read_type = if reader.read_bool("property read type presence")? {
        Some(decode_value_type(&mut reader, &resolve, codebase)?)
    } else {
        None
    };
    let write_type = if reader.read_bool("property write type presence")? {
        Some(decode_value_type(&mut reader, &resolve, codebase)?)
    } else {
        None
    };
    if read_type.is_none() && write_type.is_none() {
        return Err(protocol("handled property type response contains neither a read nor write type"));
    }

    reader.finish()?;
    Ok(Some(EffectivePropertyType { read_type, write_type }))
}

pub(super) fn encode_property_initialization_request(
    provider_indices: &[u16],
    declaring_class: &[u8],
    property: &PropertyMetadata,
    generation: u64,
    session: &ExternalAnalysisSession,
) -> Result<Vec<u8>, ExternalAnalyzerError> {
    let mut writer = message_writer(PROPERTY_INITIALIZATION_REQUEST);
    writer.write_u64(generation);
    writer.write_u16(
        u16::try_from(provider_indices.len()).map_err(|_| protocol("more than u16::MAX providers matched"))?,
    );

    for index in provider_indices {
        writer.write_u16(*index);
    }

    writer.write_bytes(declaring_class)?;
    metadata::write_property(&mut writer, property, session)?;
    Ok(writer.finish())
}

pub(super) fn decode_property_initialization_response(payload: &[u8]) -> Result<bool, ExternalAnalyzerError> {
    let mut reader = message_reader(payload, PROPERTY_INITIALIZATION_RESPONSE)?;
    let initialized = reader.read_bool("property initialized flag")?;
    reader.finish()?;
    Ok(initialized)
}

pub(super) fn encode_class_initializer_request(
    provider_indices: &[u16],
    class: &ClassLikeMetadata,
    generation: u64,
    session: &ExternalAnalysisSession,
) -> Result<Vec<u8>, ExternalAnalyzerError> {
    let mut writer = message_writer(CLASS_INITIALIZER_REQUEST);
    writer.write_u64(generation);
    writer.write_u16(
        u16::try_from(provider_indices.len()).map_err(|_| protocol("more than u16::MAX providers matched"))?,
    );
    for index in provider_indices {
        writer.write_u16(*index);
    }
    metadata::write_class_like(&mut writer, class, session)?;
    Ok(writer.finish())
}

pub(super) fn decode_class_initializer_response(payload: &[u8]) -> Result<WordSet, ExternalAnalyzerError> {
    let mut reader = message_reader(payload, CLASS_INITIALIZER_RESPONSE)?;
    let count = reader.read_count("class initializer methods", MAXIMUM_TARGETS)?;
    let mut methods = WordSet::default();
    for _ in 0..count {
        let method = non_empty(reader.read_bytes("class initializer method")?, "class initializer method")?;
        if !is_valid_identifier(method) {
            return Err(protocol("class initializer method must be a valid PHP identifier"));
        }
        methods.insert(mago_word::ascii_lowercase_word(method));
    }
    reader.finish()?;
    Ok(methods)
}

pub(super) fn encode_issue_filter_request(
    hook_indices: &[u16],
    file: &File,
    issues: &[&Issue],
    generation: u64,
    session: &ExternalAnalysisSession,
) -> Result<Vec<u8>, ExternalAnalyzerError> {
    if hook_indices.is_empty() {
        return Err(protocol("an issue-filter request must contain at least one hook"));
    }

    if issues.is_empty() {
        return Err(protocol("an issue-filter request must contain at least one issue"));
    }

    if issues.len() > MAXIMUM_ISSUES {
        return Err(protocol(format!("an issue-filter request exceeds the {MAXIMUM_ISSUES} issue limit")));
    }

    let mut writer = message_writer(ISSUE_FILTER_REQUEST);
    writer.write_u64(generation);
    writer.write_u16(
        u16::try_from(hook_indices.len()).map_err(|_| protocol("more than u16::MAX issue-filter hooks matched"))?,
    );

    for index in hook_indices {
        writer.write_u16(*index);
    }

    writer.write_bytes(&file.name)?;
    writer.write_bytes(&file.contents)?;
    writer.write_u32(u32::try_from(issues.len()).map_err(|_| protocol("more than u32::MAX issues to filter"))?);
    for issue in issues {
        write_issue_filter_candidate(&mut writer, issue, file, session)?;
    }

    Ok(writer.finish())
}

pub(super) fn decode_issue_filter_response(
    payload: &[u8],
    expected_issues: usize,
) -> Result<Vec<usize>, ExternalAnalyzerError> {
    let mut reader = message_reader(payload, ISSUE_FILTER_RESPONSE)?;
    let issue_count = reader.read_count("issue-filter candidates", MAXIMUM_ISSUES)?;
    if issue_count != expected_issues {
        return Err(protocol(format!("worker filtered {issue_count} issues, but Mago sent {expected_issues}")));
    }

    let removed_count = reader.read_count("removed issues", issue_count)?;
    let mut removed = Vec::with_capacity(removed_count);
    for _ in 0..removed_count {
        let index = reader.read_u32("removed issue index")? as usize;
        if index >= issue_count {
            return Err(protocol(format!("worker removed out-of-range issue index {index}")));
        }

        if removed.last().is_some_and(|previous| *previous >= index) {
            return Err(protocol("worker issue removals are not strictly increasing"));
        }

        removed.push(index);
    }

    reader.finish()?;
    Ok(removed)
}

fn write_issue_filter_candidate(
    writer: &mut PayloadWriter,
    issue: &Issue,
    default_file: &File,
    session: &ExternalAnalysisSession,
) -> Result<(), ExternalAnalyzerError> {
    writer.write_u8(match issue.level {
        Level::Note => 1,
        Level::Help => 2,
        Level::Warning => 3,
        Level::Error => 4,
    });
    writer.write_bool(issue.code.is_some());
    if let Some(code) = &issue.code {
        writer.write_string(code)?;
    }

    writer.write_string(&issue.message)?;
    writer.write_u32(u32::try_from(issue.notes.len()).map_err(|_| protocol("too many issue notes"))?);
    for note in &issue.notes {
        writer.write_string(note)?;
    }

    write_optional_string(writer, issue.help.as_deref())?;
    write_optional_string(writer, issue.link.as_deref())?;
    writer.write_u32(u32::try_from(issue.annotations.len()).map_err(|_| protocol("too many issue annotations"))?);
    for annotation in &issue.annotations {
        writer.write_u8(match annotation.kind {
            AnnotationKind::Primary => 1,
            AnnotationKind::Secondary => 2,
        });

        write_issue_source(writer, annotation.span.file_id, default_file, session)?;
        writer.write_u32(annotation.span.start.offset);
        writer.write_u32(annotation.span.end.offset);
        write_optional_string(writer, annotation.message.as_deref())?;
    }

    let edit_count = issue.edits.values().map(Vec::len).sum::<usize>();
    writer.write_u32(u32::try_from(edit_count).map_err(|_| protocol("too many issue edits"))?);
    let mut edit_files = issue.edits.iter().collect::<Vec<_>>();
    edit_files.sort_unstable_by_key(|(file_id, _)| **file_id);
    for (file_id, edits) in edit_files {
        for edit in edits {
            write_issue_source(writer, *file_id, default_file, session)?;
            writer.write_u32(edit.range.start);
            writer.write_u32(edit.range.end);
            #[allow(unreachable_patterns)]
            writer.write_u8(match edit.safety {
                Safety::Safe => 1,
                Safety::PotentiallyUnsafe => 2,
                Safety::Unsafe => 3,
                _ => 3,
            });

            writer.write_bytes(&edit.new_text)?;
        }
    }

    Ok(())
}

fn write_issue_source(
    writer: &mut PayloadWriter,
    file_id: mago_database::file::FileId,
    default_file: &File,
    session: &ExternalAnalysisSession,
) -> Result<(), ExternalAnalyzerError> {
    if file_id == default_file.id {
        writer.write_bool(false);
        return Ok(());
    }

    let name = session
        .source_name(file_id)
        .ok_or_else(|| protocol(format!("issue references unknown source file identifier {}", file_id.as_u64())))?;
    writer.write_bool(true);
    writer.write_bytes(name)?;
    Ok(())
}

fn write_optional_string(writer: &mut PayloadWriter, value: Option<&str>) -> Result<(), ExternalAnalyzerError> {
    writer.write_bool(value.is_some());
    if let Some(value) = value {
        writer.write_string(value)?;
    }

    Ok(())
}

fn encode_return_type_request<'type_info>(
    message_kind: u16,
    provider_indices: &[u16],
    invocation_kind: u8,
    class: Option<&[u8]>,
    receiver_type: Option<&TUnion>,
    name: &[u8],
    invocation: &Invocation<'_, '_, '_>,
    artifacts: &'type_info AnalysisArtifacts,
    source_file: &File,
    generation: u64,
    memoize: bool,
    trace_enabled: bool,
) -> Result<ReturnTypeRequest<'type_info>, ExternalAnalyzerError> {
    let mut writer = message_writer(message_kind);
    let include_argument_types =
        message_kind == RETURN_TYPE_REQUEST || message_kind == ASSERTION_REQUEST || message_kind == THROW_TYPE_REQUEST;
    let mut type_snapshot_duration = Duration::ZERO;
    writer.write_u64(generation);
    writer.write_u8(invocation_kind);
    writer.write_u16(
        u16::try_from(provider_indices.len()).map_err(|_| protocol("more than u16::MAX providers matched"))?,
    );

    for index in provider_indices {
        writer.write_u16(*index);
    }

    match (invocation_kind, class, receiver_type) {
        (INVOCATION_FUNCTION, None, None) => {}
        (INVOCATION_INSTANCE_METHOD | INVOCATION_STATIC_METHOD, Some(class), Some(receiver_type)) => {
            writer.write_bytes(class)?;
            writer.write_bytes(name)?;
            let snapshot_start = trace_enabled.then(Instant::now);
            let mut receiver_type_references = Vec::new();
            encode_union_snapshot(&mut writer, receiver_type, &mut receiver_type_references, 0)?;
            if let Some(start) = snapshot_start {
                type_snapshot_duration = type_snapshot_duration.saturating_add(start.elapsed());
            }

            writer.write_u32(if memoize { 0 } else { invocation.span.start.offset });
            writer.write_u32(if memoize { 0 } else { invocation.span.end.offset });
            let receiver_types = receiver_type_references.into_iter().cloned().collect();
            return encode_return_type_arguments(
                writer,
                invocation,
                artifacts,
                source_file,
                receiver_types,
                0,
                type_snapshot_duration,
                memoize,
                trace_enabled,
                include_argument_types,
            );
        }
        _ => return Err(protocol("analyzer invocation kind, declaring class, and receiver type are inconsistent")),
    }

    writer.write_bytes(name)?;
    writer.write_u32(if memoize { 0 } else { invocation.span.start.offset });
    writer.write_u32(if memoize { 0 } else { invocation.span.end.offset });

    encode_return_type_arguments(
        writer,
        invocation,
        artifacts,
        source_file,
        Vec::new(),
        0,
        type_snapshot_duration,
        memoize,
        trace_enabled,
        include_argument_types,
    )
}

#[allow(clippy::too_many_arguments)]
fn encode_return_type_arguments<'type_info>(
    mut writer: PayloadWriter,
    invocation: &Invocation<'_, '_, '_>,
    artifacts: &'type_info AnalysisArtifacts,
    source_file: &File,
    receiver_types: Vec<TUnion>,
    mut typed_arguments: usize,
    mut type_snapshot_duration: Duration,
    memoize: bool,
    trace_enabled: bool,
    include_argument_types: bool,
) -> Result<ReturnTypeRequest<'type_info>, ExternalAnalyzerError> {
    let receiver_type_count = receiver_types.len();
    let mut argument_types = Vec::new();
    let argument_count = invocation.arguments_source.argument_count();
    writer
        .write_u16(u16::try_from(argument_count).map_err(|_| protocol("invocation has more than u16::MAX arguments"))?);
    for argument in invocation.arguments_source.iter_arguments() {
        writer.write_optional_string(argument.get_parameter_name().map(String::from_utf8_lossy).as_deref())?;
        writer.write_bool(argument.is_unpacked());
        writer.write_bool(argument.is_placeholder());
        let span = argument.span();
        writer.write_u32(if memoize { 0 } else { span.start.offset });
        writer.write_u32(if memoize { 0 } else { span.end.offset });
        let value = argument.value();
        let expression = value
            .map(HasSpan::span)
            .and_then(|span| source_file.contents.get(span.start.offset as usize..span.end.offset as usize))
            .unwrap_or_default();

        writer.write_bytes(expression)?;
        let argument_type =
            include_argument_types.then(|| value.and_then(|value| artifacts.get_expression_type(value))).flatten();
        writer.write_bool(argument_type.is_some());
        if let Some(argument_type) = argument_type {
            typed_arguments += 1;
            writer.write_bytes(argument_type.get_id().as_bytes())?;
            let snapshot_start = trace_enabled.then(Instant::now);
            encode_union_snapshot_with_offset(&mut writer, argument_type, &mut argument_types, receiver_type_count, 0)?;
            if let Some(start) = snapshot_start {
                type_snapshot_duration = type_snapshot_duration.saturating_add(start.elapsed());
            }
        }
    }

    let mut types = Vec::with_capacity(receiver_type_count + argument_types.len());
    types.extend(receiver_types.into_iter().map(Cow::Owned));
    types.extend(argument_types.into_iter().map(Cow::Borrowed));

    Ok(ReturnTypeRequest {
        payload: writer.finish(),
        memoize,
        snapshotted_types: types.len(),
        receiver_type_count,
        types,
        arguments: argument_count,
        typed_arguments,
        type_snapshot_duration,
    })
}

fn get_method_receiver_type(method_context: &MethodTargetContext<'_>) -> Result<TUnion, ExternalAnalyzerError> {
    let atomic = match &method_context.class_type {
        StaticClassType::None => return Err(protocol("external method return-type provider has no receiver type")),
        StaticClassType::Exact(name) => TAtomic::Object(TObject::Named(TNamedObject::new(*name))),
        StaticClassType::Name(name) => TAtomic::Object(TObject::Named(TNamedObject::new_static(*name))),
        StaticClassType::Object(object) => TAtomic::Object(object.clone()),
        StaticClassType::Generic(parameter) => TAtomic::GenericParameter(parameter.clone()),
    };

    Ok(TUnion::from_atomic(atomic))
}

pub(super) fn encode_union_snapshot<'type_info>(
    writer: &mut PayloadWriter,
    union: &'type_info TUnion,
    types: &mut Vec<&'type_info TUnion>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    encode_union_snapshot_with_offset(writer, union, types, 0, depth)
}

fn encode_union_snapshot_with_offset<'type_info>(
    writer: &mut PayloadWriter,
    union: &'type_info TUnion,
    types: &mut Vec<&'type_info TUnion>,
    offset: usize,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    let mut table = SnapshotTypeTable { offset, types };
    encode_union_snapshot_inner(writer, union, &mut table, depth)
}

struct SnapshotTypeTable<'table, 'type_info> {
    offset: usize,
    types: &'table mut Vec<&'type_info TUnion>,
}

impl<'type_info> SnapshotTypeTable<'_, 'type_info> {
    fn push(&mut self, union: &'type_info TUnion) -> Result<u32, ExternalAnalyzerError> {
        let handle = self
            .offset
            .checked_add(self.types.len())
            .and_then(|handle| u32::try_from(handle).ok())
            .ok_or_else(|| protocol("external type handle exceeds u32::MAX"))?;
        self.types.push(union);
        Ok(handle)
    }
}

fn encode_union_snapshot_inner<'type_info>(
    writer: &mut PayloadWriter,
    union: &'type_info TUnion,
    types: &mut SnapshotTypeTable<'_, 'type_info>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    ensure_type_depth(depth)?;
    let handle = types.push(union)?;
    writer.write_u32(handle);
    let mut flags = 0u16;
    flags |= u16::from(union.had_template());
    flags |= u16::from(union.by_reference()) << 1;
    flags |= u16::from(union.reference_free()) << 2;
    flags |= u16::from(union.possibly_undefined_from_try()) << 3;
    flags |= u16::from(union.possibly_undefined()) << 4;
    flags |= u16::from(union.ignore_nullable_issues()) << 5;
    flags |= u16::from(union.ignore_falsable_issues()) << 6;
    flags |= u16::from(union.from_template_default()) << 7;
    flags |= u16::from(union.populated()) << 8;
    flags |= u16::from(union.has_nullsafe_null()) << 9;
    flags |= u16::from(union.from_unspecified_template()) << 10;
    writer.write_u16(flags);
    write_snapshot_count(writer, union.types.len(), "union atomic types")?;
    for atomic in union.types.as_ref() {
        encode_atomic_snapshot(writer, atomic, types, depth + 1)?;
    }

    Ok(())
}

#[allow(clippy::too_many_lines)]
fn encode_atomic_snapshot<'type_info>(
    writer: &mut PayloadWriter,
    atomic: &'type_info TAtomic,
    types: &mut SnapshotTypeTable<'_, 'type_info>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    ensure_type_depth(depth)?;
    match atomic {
        TAtomic::Scalar(scalar) => {
            writer.write_u8(SNAPSHOT_SCALAR);
            encode_scalar_snapshot(writer, scalar, types, depth + 1)?;
        }
        TAtomic::Callable(callable) => {
            writer.write_u8(SNAPSHOT_CALLABLE);
            encode_callable_snapshot(writer, callable, types, depth + 1)?;
        }
        TAtomic::Mixed(mixed) => {
            writer.write_u8(SNAPSHOT_MIXED);
            let mut flags = 0u8;
            flags |= u8::from(mixed.is_isset_from_loop());
            flags |= u8::from(mixed.is_non_null()) << 1;
            flags |= u8::from(mixed.is_empty()) << 2;
            writer.write_u8(flags);
            writer.write_u8(match mixed.get_truthiness() {
                TMixedTruthiness::Undetermined => 0,
                TMixedTruthiness::Truthy => 1,
                TMixedTruthiness::Falsy => 2,
            });
        }
        TAtomic::Object(object) => {
            writer.write_u8(SNAPSHOT_OBJECT);
            encode_object_snapshot(writer, object, types, depth + 1)?;
        }
        TAtomic::Array(array) => {
            writer.write_u8(SNAPSHOT_ARRAY);
            encode_array_snapshot(writer, array, types, depth + 1)?;
        }
        TAtomic::Iterable(iterable) => {
            writer.write_u8(SNAPSHOT_ITERABLE);
            encode_union_snapshot_inner(writer, &iterable.key_type, types, depth + 1)?;
            encode_union_snapshot_inner(writer, &iterable.value_type, types, depth + 1)?;
            encode_optional_atomic_snapshots(writer, iterable.intersection_types.as_deref(), types, depth + 1)?;
        }
        TAtomic::Resource(resource) => {
            writer.write_u8(SNAPSHOT_RESOURCE);
            writer.write_u8(match resource.closed {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            });
        }
        TAtomic::Reference(reference) => {
            writer.write_u8(SNAPSHOT_REFERENCE);
            encode_reference_snapshot(writer, reference, types, depth + 1)?;
        }
        TAtomic::GenericParameter(parameter) => {
            writer.write_u8(SNAPSHOT_GENERIC_PARAMETER);
            writer.write_bytes(parameter.parameter_name.as_bytes())?;
            encode_union_snapshot_inner(writer, &parameter.constraint, types, depth + 1)?;
            encode_generic_parent(writer, parameter.defining_entity)?;
            encode_optional_atomic_snapshots(writer, parameter.intersection_types.as_deref(), types, depth + 1)?;
        }
        TAtomic::Variable(variable) => {
            writer.write_u8(SNAPSHOT_VARIABLE);
            writer.write_bytes(variable.as_bytes())?;
        }
        TAtomic::Conditional(conditional) => {
            writer.write_u8(SNAPSHOT_CONDITIONAL);
            encode_union_snapshot_inner(writer, &conditional.subject, types, depth + 1)?;
            encode_union_snapshot_inner(writer, &conditional.target, types, depth + 1)?;
            encode_union_snapshot_inner(writer, &conditional.then, types, depth + 1)?;
            encode_union_snapshot_inner(writer, &conditional.otherwise, types, depth + 1)?;
            writer.write_bool(conditional.negated);
        }
        TAtomic::Derived(derived) => {
            writer.write_u8(SNAPSHOT_DERIVED);
            encode_derived_snapshot(writer, derived, types, depth + 1)?;
        }
        TAtomic::Alias(alias) => {
            writer.write_u8(SNAPSHOT_ALIAS);
            writer.write_bytes(alias.get_class_name().as_bytes())?;
            writer.write_bytes(alias.get_alias_name().as_bytes())?;
            encode_optional_unions(writer, alias.get_parameters(), types, depth + 1)?;
        }
        TAtomic::Never => writer.write_u8(SNAPSHOT_NEVER),
        TAtomic::Null => writer.write_u8(SNAPSHOT_NULL),
        TAtomic::Void => writer.write_u8(SNAPSHOT_VOID),
        TAtomic::Placeholder => writer.write_u8(SNAPSHOT_PLACEHOLDER),
    }

    Ok(())
}

fn encode_scalar_snapshot<'type_info>(
    writer: &mut PayloadWriter,
    scalar: &'type_info TScalar,
    types: &mut SnapshotTypeTable<'_, 'type_info>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    match scalar {
        TScalar::Generic => writer.write_u8(1),
        TScalar::Numeric => writer.write_u8(2),
        TScalar::ArrayKey => writer.write_u8(3),
        TScalar::Bool(boolean) => {
            writer.write_u8(4);
            writer.write_u8(match boolean.value {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            });
        }
        TScalar::Integer(integer) => {
            writer.write_u8(5);
            match integer {
                TInteger::Literal(value) => {
                    writer.write_u8(1);
                    writer.write_u64(*value as u64);
                }
                TInteger::From(value) => {
                    writer.write_u8(2);
                    writer.write_u64(*value as u64);
                }
                TInteger::To(value) => {
                    writer.write_u8(3);
                    writer.write_u64(*value as u64);
                }
                TInteger::Range(minimum, maximum) => {
                    writer.write_u8(4);
                    writer.write_u64(*minimum as u64);
                    writer.write_u64(*maximum as u64);
                }
                TInteger::Unspecified => writer.write_u8(5),
                TInteger::UnspecifiedLiteral => writer.write_u8(6),
            }
        }
        TScalar::Float(float) => {
            writer.write_u8(6);
            match float {
                TFloat::Float => writer.write_u8(1),
                TFloat::UnspecifiedLiteral => writer.write_u8(2),
                TFloat::Finite => writer.write_u8(4),
                TFloat::PositiveInfinite => writer.write_u8(5),
                TFloat::NegativeInfinite => writer.write_u8(6),
                TFloat::Nan => writer.write_u8(7),
                TFloat::Literal(value) => {
                    writer.write_u8(3);
                    writer.write_u64(value.into_inner().to_bits());
                }
            }
        }
        TScalar::String(string) => {
            writer.write_u8(7);
            match string.literal {
                None => writer.write_u8(0),
                Some(TStringLiteral::Unspecified) => writer.write_u8(1),
                Some(TStringLiteral::Value(value)) => {
                    writer.write_u8(2);
                    writer.write_bytes(value.as_bytes())?;
                }
            }

            let mut flags = 0u8;
            flags |= u8::from(string.is_numeric);
            flags |= u8::from(string.is_truthy) << 1;
            flags |= u8::from(string.is_non_empty) << 2;
            flags |= u8::from(string.is_callable) << 3;
            flags |= u8::from(string.is_decimal_int == Some(true)) << 4;
            flags |= u8::from(string.is_decimal_int == Some(false)) << 5;
            writer.write_u8(flags);
            writer.write_u8(match string.casing {
                TStringCasing::Unspecified => 0,
                TStringCasing::Lowercase => 1,
                TStringCasing::Uppercase => 2,
            });
        }
        TScalar::ClassLikeString(class_string) => {
            writer.write_u8(8);
            match class_string {
                TClassLikeString::Any { kind } => {
                    writer.write_u8(1);
                    encode_class_like_string_kind(writer, *kind);
                }
                TClassLikeString::Generic { kind, parameter_name, defining_entity, constraint } => {
                    writer.write_u8(2);
                    encode_class_like_string_kind(writer, *kind);
                    writer.write_bytes(parameter_name.as_bytes())?;
                    encode_generic_parent(writer, *defining_entity)?;
                    encode_atomic_snapshot(writer, constraint, types, depth + 1)?;
                }
                TClassLikeString::Literal { value } => {
                    writer.write_u8(3);
                    writer.write_bytes(value.as_bytes())?;
                }
                TClassLikeString::OfType { kind, constraint } => {
                    writer.write_u8(4);
                    encode_class_like_string_kind(writer, *kind);
                    encode_atomic_snapshot(writer, constraint, types, depth + 1)?;
                }
            }
        }
    }

    Ok(())
}

fn encode_callable_snapshot<'type_info>(
    writer: &mut PayloadWriter,
    callable: &'type_info TCallable,
    types: &mut SnapshotTypeTable<'_, 'type_info>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    match callable {
        TCallable::Signature(signature) => {
            writer.write_u8(1);
            writer.write_bool(signature.is_pure);
            writer.write_bool(signature.is_closure);
            writer.write_bool(signature.is_static);
            writer.write_bool(signature.has_pure_body);
            write_snapshot_count(writer, signature.parameters.len(), "callable parameters")?;
            for parameter in signature.parameters.iter() {
                writer.write_bool(parameter.get_name().is_some());
                if let Some(name) = parameter.get_name() {
                    writer.write_bytes(name.0.as_bytes())?;
                }

                writer.write_bool(parameter.get_type_signature().is_some());
                if let Some(parameter_type) = parameter.get_type_signature() {
                    encode_union_snapshot_inner(writer, parameter_type, types, depth + 1)?;
                }

                writer.write_bool(parameter.get_closure_this_type().is_some());
                if let Some(closure_this_type) = parameter.get_closure_this_type() {
                    encode_union_snapshot_inner(writer, closure_this_type, types, depth + 1)?;
                }

                writer.write_bool(parameter.get_out_type().is_some());
                if let Some(out_type) = parameter.get_out_type() {
                    encode_union_snapshot_inner(writer, out_type, types, depth + 1)?;
                }

                writer.write_bool(parameter.is_by_reference());
                writer.write_bool(parameter.is_variadic());
                writer.write_bool(parameter.has_default());
            }

            writer.write_bool(signature.return_type.is_some());
            if let Some(return_type) = signature.return_type.as_deref() {
                encode_union_snapshot_inner(writer, return_type, types, depth + 1)?;
            }

            writer.write_bool(signature.get_source().is_some());
            if let Some(source) = signature.get_source() {
                encode_function_like_identifier(writer, source)?;
            }

            write_snapshot_count(writer, signature.constraints.len(), "callable constraints")?;
            for constraint in signature.constraints.iter() {
                write_snapshot_count(writer, constraint.parameter_names.len(), "callable constraint names")?;
                for name in &constraint.parameter_names {
                    writer.write_bytes(name.0.as_bytes())?;
                }

                encode_union_snapshot_inner(writer, &constraint.input_type, types, depth + 1)?;
                encode_union_snapshot_inner(writer, &constraint.parameter_type, types, depth + 1)?;
            }
        }
        TCallable::Alias(identifier) => {
            writer.write_u8(2);
            encode_function_like_identifier(writer, *identifier)?;
        }
    }

    Ok(())
}

#[allow(clippy::too_many_lines)]
fn encode_object_snapshot<'type_info>(
    writer: &mut PayloadWriter,
    object: &'type_info TObject,
    types: &mut SnapshotTypeTable<'_, 'type_info>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    match object {
        TObject::Any => writer.write_u8(1),
        TObject::Named(named) => {
            writer.write_u8(2);
            writer.write_bytes(named.name.as_bytes())?;
            encode_optional_unions(writer, named.type_parameters.as_deref(), types, depth + 1)?;
            encode_optional_variances(writer, named.variances.as_deref().map(Vec::as_slice))?;
            writer.write_bool(named.is_static);
            writer.write_bool(named.is_this);
            encode_optional_atomic_snapshots(
                writer,
                named.intersection_types.as_deref().map(Vec::as_slice),
                types,
                depth + 1,
            )?;
            writer.write_bool(named.remapped_parameters);
        }
        TObject::Enum(r#enum) => {
            writer.write_u8(3);
            writer.write_bytes(r#enum.name.as_bytes())?;
            writer.write_optional_string(r#enum.case.map(|case| case.to_string()).as_deref())?;
        }
        TObject::WithProperties(shape) => {
            writer.write_u8(4);
            writer.write_bool(shape.sealed);
            write_snapshot_count(writer, shape.known_properties.len(), "object properties")?;
            for (name, (optional, property_type)) in &shape.known_properties {
                writer.write_bytes(name.as_bytes())?;
                writer.write_bool(*optional);
                encode_union_snapshot_inner(writer, property_type, types, depth + 1)?;
            }
        }
        TObject::HasMethod(method) => {
            writer.write_u8(5);
            writer.write_bytes(method.method.as_bytes())?;
            encode_optional_atomic_snapshots(writer, method.intersection_types.as_deref(), types, depth + 1)?;
        }
        TObject::HasProperty(property) => {
            writer.write_u8(6);
            writer.write_bytes(property.property.as_bytes())?;
            encode_optional_atomic_snapshots(writer, property.intersection_types.as_deref(), types, depth + 1)?;
        }
    }

    Ok(())
}

fn encode_array_snapshot<'type_info>(
    writer: &mut PayloadWriter,
    array: &'type_info TArray,
    types: &mut SnapshotTypeTable<'_, 'type_info>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    match array {
        TArray::List(list) => {
            writer.write_u8(1);
            encode_union_snapshot_inner(writer, &list.element_type, types, depth + 1)?;
            writer.write_bool(list.known_elements.is_some());
            if let Some(elements) = &list.known_elements {
                write_snapshot_count(writer, elements.len(), "known list elements")?;
                for (index, (optional, element_type)) in elements.iter() {
                    writer.write_u64(*index as u64);
                    writer.write_bool(*optional);
                    encode_union_snapshot_inner(writer, element_type, types, depth + 1)?;
                }
            }

            writer.write_bool(list.known_count.is_some());
            if let Some(count) = list.known_count {
                writer.write_u64(count as u64);
            }

            writer.write_bool(list.non_empty);
        }
        TArray::Keyed(keyed) => {
            writer.write_u8(2);
            writer.write_bool(keyed.known_items.is_some());
            if let Some(items) = &keyed.known_items {
                write_snapshot_count(writer, items.len(), "known array items")?;
                for (key, (optional, value_type)) in items.iter() {
                    encode_array_key(writer, key)?;
                    writer.write_bool(*optional);
                    encode_union_snapshot_inner(writer, value_type, types, depth + 1)?;
                }
            }

            writer.write_bool(keyed.parameters.is_some());
            if let Some((key_type, value_type)) = &keyed.parameters {
                encode_union_snapshot_inner(writer, key_type, types, depth + 1)?;
                encode_union_snapshot_inner(writer, value_type, types, depth + 1)?;
            }

            writer.write_bool(keyed.non_empty);
        }
    }

    Ok(())
}

fn encode_reference_snapshot<'type_info>(
    writer: &mut PayloadWriter,
    reference: &'type_info TReference,
    types: &mut SnapshotTypeTable<'_, 'type_info>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    match reference {
        TReference::Symbol { name, parameters, variances, intersection_types } => {
            writer.write_u8(1);
            writer.write_bytes(name.as_bytes())?;
            encode_optional_unions(writer, parameters.as_deref(), types, depth + 1)?;
            encode_optional_variances(writer, variances.as_deref().map(Vec::as_slice))?;
            encode_optional_atomic_snapshots(
                writer,
                intersection_types.as_deref().map(Vec::as_slice),
                types,
                depth + 1,
            )?;
        }
        TReference::Member { class_like_name, member_selector } => {
            writer.write_u8(2);
            writer.write_bytes(class_like_name.as_bytes())?;
            match member_selector {
                TReferenceMemberSelector::Wildcard => writer.write_u8(1),
                TReferenceMemberSelector::Identifier(name) => {
                    writer.write_u8(2);
                    writer.write_bytes(name.as_bytes())?;
                }
                TReferenceMemberSelector::StartsWith(prefix) => {
                    writer.write_u8(3);
                    writer.write_bytes(prefix.as_bytes())?;
                }
                TReferenceMemberSelector::EndsWith(suffix) => {
                    writer.write_u8(4);
                    writer.write_bytes(suffix.as_bytes())?;
                }
                TReferenceMemberSelector::Contains(infix) => {
                    writer.write_u8(6);
                    writer.write_bytes(infix.as_bytes())?;
                }
                TReferenceMemberSelector::Pattern(pattern) => {
                    writer.write_u8(7);
                    writer.write_bytes(pattern.as_bytes())?;
                }
            }
        }
        TReference::Global { selector } => {
            writer.write_u8(3);
            match selector {
                TGlobalReferenceSelector::Identifier(name) => {
                    writer.write_u8(2);
                    writer.write_bytes(name.as_bytes())?;
                }
                TGlobalReferenceSelector::Fallback { name, fallback } => {
                    writer.write_u8(5);
                    writer.write_bytes(name.as_bytes())?;
                    writer.write_bytes(fallback.as_bytes())?;
                }
                TGlobalReferenceSelector::StartsWith(prefix) => {
                    writer.write_u8(3);
                    writer.write_bytes(prefix.as_bytes())?;
                }
                TGlobalReferenceSelector::EndsWith(suffix) => {
                    writer.write_u8(4);
                    writer.write_bytes(suffix.as_bytes())?;
                }
            }
        }
    }

    Ok(())
}

fn encode_derived_snapshot<'type_info>(
    writer: &mut PayloadWriter,
    derived: &'type_info TDerived,
    types: &mut SnapshotTypeTable<'_, 'type_info>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    match derived {
        TDerived::KeyOf(value) => {
            writer.write_u8(1);
            encode_union_snapshot_inner(writer, value.get_target_type(), types, depth + 1)?;
        }
        TDerived::ValueOf(value) => {
            writer.write_u8(2);
            encode_union_snapshot_inner(writer, value.get_target_type(), types, depth + 1)?;
        }
        TDerived::IntMask(mask) => {
            writer.write_u8(3);
            write_snapshot_count(writer, mask.get_values().len(), "int-mask values")?;
            for value in mask.get_values() {
                encode_union_snapshot_inner(writer, value, types, depth + 1)?;
            }
        }
        TDerived::IntMaskOf(value) => {
            writer.write_u8(4);
            encode_union_snapshot_inner(writer, value.get_target_type(), types, depth + 1)?;
        }
        TDerived::PropertiesOf(properties) => {
            writer.write_u8(5);
            writer.write_u8(match properties.visibility() {
                None => 0,
                Some(Visibility::Public) => 1,
                Some(Visibility::Protected) => 2,
                Some(Visibility::Private) => 3,
            });

            encode_union_snapshot_inner(writer, properties.get_target_type(), types, depth + 1)?;
        }
        TDerived::IndexAccess(access) => {
            writer.write_u8(6);
            encode_union_snapshot_inner(writer, access.get_target_type(), types, depth + 1)?;
            encode_union_snapshot_inner(writer, access.get_index_type(), types, depth + 1)?;
        }
        TDerived::New(new_type) => {
            writer.write_u8(7);
            encode_union_snapshot_inner(writer, new_type.get_target_type(), types, depth + 1)?;
        }
        TDerived::TemplateType(template) => {
            writer.write_u8(8);
            encode_union_snapshot_inner(writer, template.get_object(), types, depth + 1)?;
            encode_union_snapshot_inner(writer, template.get_class_name(), types, depth + 1)?;
            encode_union_snapshot_inner(writer, template.get_template_name(), types, depth + 1)?;
        }
        TDerived::Intersection(intersection) => {
            writer.write_u8(9);
            encode_union_snapshot_inner(writer, intersection.get_base_type(), types, depth + 1)?;
            let intersections = intersection.get_intersection_types().unwrap_or_default();
            write_snapshot_count(writer, intersections.len(), "derived intersections")?;
            for atomic in intersections {
                encode_atomic_snapshot(writer, atomic, types, depth + 1)?;
            }
        }
    }

    Ok(())
}

fn encode_optional_unions<'type_info>(
    writer: &mut PayloadWriter,
    unions: Option<&'type_info [TUnion]>,
    types: &mut SnapshotTypeTable<'_, 'type_info>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    writer.write_bool(unions.is_some());
    if let Some(unions) = unions {
        write_snapshot_count(writer, unions.len(), "nested union types")?;
        for union in unions {
            encode_union_snapshot_inner(writer, union, types, depth + 1)?;
        }
    }
    Ok(())
}

fn encode_optional_atomic_snapshots<'type_info>(
    writer: &mut PayloadWriter,
    atomics: Option<&'type_info [TAtomic]>,
    types: &mut SnapshotTypeTable<'_, 'type_info>,
    depth: usize,
) -> Result<(), ExternalAnalyzerError> {
    writer.write_bool(atomics.is_some());
    if let Some(atomics) = atomics {
        write_snapshot_count(writer, atomics.len(), "intersection atomic types")?;
        for atomic in atomics {
            encode_atomic_snapshot(writer, atomic, types, depth + 1)?;
        }
    }

    Ok(())
}

fn encode_optional_variances(
    writer: &mut PayloadWriter,
    variances: Option<&[Variance]>,
) -> Result<(), ExternalAnalyzerError> {
    writer.write_bool(variances.is_some());
    if let Some(variances) = variances {
        write_snapshot_count(writer, variances.len(), "type variances")?;
        for variance in variances {
            writer.write_u8(match variance {
                Variance::Invariant => 1,
                Variance::Covariant => 2,
                Variance::Contravariant => 3,
                Variance::Bivariant => 4,
            });
        }
    }

    Ok(())
}

pub(super) fn encode_generic_parent(
    writer: &mut PayloadWriter,
    parent: GenericParent,
) -> Result<(), ExternalAnalyzerError> {
    match parent {
        GenericParent::ClassLike(name) => {
            writer.write_u8(1);
            writer.write_bytes(name.as_bytes())?;
        }
        GenericParent::FunctionLike((name, member)) => {
            writer.write_u8(2);
            writer.write_bytes(name.as_bytes())?;
            writer.write_bytes(member.as_bytes())?;
        }
        GenericParent::ArrayKey => writer.write_u8(3),
    }

    Ok(())
}

pub(super) fn encode_function_like_identifier(
    writer: &mut PayloadWriter,
    identifier: FunctionLikeIdentifier,
) -> Result<(), ExternalAnalyzerError> {
    match identifier {
        FunctionLikeIdentifier::Function(name) => {
            writer.write_u8(1);
            writer.write_bytes(name.as_bytes())?;
        }
        FunctionLikeIdentifier::Method(class, method) => {
            writer.write_u8(2);
            writer.write_bytes(class.as_bytes())?;
            writer.write_bytes(method.as_bytes())?;
        }
        FunctionLikeIdentifier::Closure(name) => {
            writer.write_u8(3);
            writer.write_bytes(name.as_bytes())?;
        }
    }

    Ok(())
}

fn encode_class_like_string_kind(writer: &mut PayloadWriter, kind: TClassLikeStringKind) {
    writer.write_u8(match kind {
        TClassLikeStringKind::Class => 1,
        TClassLikeStringKind::Interface => 2,
        TClassLikeStringKind::Enum => 3,
        TClassLikeStringKind::Trait => 4,
        TClassLikeStringKind::ClassOrEnum => 5,
    });
}

fn encode_array_key(writer: &mut PayloadWriter, key: &ArrayKey) -> Result<(), ExternalAnalyzerError> {
    match key {
        ArrayKey::Integer(value) => {
            writer.write_u8(1);
            writer.write_u64(*value as u64);
        }
        ArrayKey::String(value) => {
            writer.write_u8(2);
            writer.write_bytes(value.as_bytes())?;
        }
        ArrayKey::ClassLikeConstant { class_like_name, constant_name } => {
            writer.write_u8(3);
            writer.write_bytes(class_like_name.as_bytes())?;
            writer.write_bytes(constant_name.as_bytes())?;
        }
    }

    Ok(())
}

fn write_snapshot_count(
    writer: &mut PayloadWriter,
    count: usize,
    field: &'static str,
) -> Result<(), ExternalAnalyzerError> {
    if count > MAXIMUM_TYPE_MEMBERS {
        return Err(protocol(format!("{field} exceeds the maximum member count")));
    }

    writer.write_u32(u32::try_from(count).map_err(|_| protocol(format!("{field} exceeds u32::MAX")))?);
    Ok(())
}

fn ensure_type_depth(depth: usize) -> Result<(), ExternalAnalyzerError> {
    if depth >= MAXIMUM_TYPE_DEPTH {
        Err(protocol("external type snapshot exceeds the maximum nesting depth"))
    } else {
        Ok(())
    }
}

pub(super) fn decode_return_type_response<'type_info, F>(
    payload: &[u8],
    codebase: &CodebaseMetadata,
    argument_type: F,
) -> Result<Option<TUnion>, ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    let mut reader = message_reader(payload, RETURN_TYPE_RESPONSE)?;
    let result = if reader.read_bool("handled flag")? {
        Some(decode_value_type(&mut reader, &argument_type, codebase)?)
    } else {
        None
    };
    reader.finish()?;
    Ok(result)
}

pub(super) fn decode_throw_type_response(payload: &[u8]) -> Result<Option<WordSet>, ExternalAnalyzerError> {
    let mut reader = message_reader(payload, THROW_TYPE_RESPONSE)?;
    if !reader.read_bool("throw-type handled flag")? {
        reader.finish()?;
        return Ok(None);
    }

    let count = reader.read_count("thrown exception types", MAXIMUM_TARGETS)?;
    let mut exceptions = WordSet::default();
    for _ in 0..count {
        let name = non_empty(reader.read_bytes("thrown exception class name")?, "thrown exception class name")?;
        let name = name.trim_prefix(b"\\");
        if name.contains(&0) {
            return Err(protocol("thrown exception class name contains NUL"));
        }
        if !is_valid_symbol_name(name) {
            return Err(protocol("thrown exception class name is not a valid PHP class name"));
        }
        exceptions.insert(word(name));
    }

    reader.finish()?;
    Ok(Some(exceptions))
}

pub(super) fn decode_callable_signature_response<'type_info, F>(
    payload: &[u8],
    codebase: &CodebaseMetadata,
    request_type: F,
) -> Result<Option<EffectiveCallableSignature>, ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    let mut reader = message_reader(payload, CALLABLE_SIGNATURE_RESPONSE)?;
    if !reader.read_bool("handled flag")? {
        reader.finish()?;
        return Ok(None);
    }

    let display_name = if reader.read_bool("effective callable display name presence")? {
        Some(word(non_empty(reader.read_bytes("effective callable display name")?, "effective callable display name")?))
    } else {
        None
    };
    let allows_named_arguments = reader.read_bool("allows named arguments flag")?;
    let count = reader.read_count("effective callable parameters", MAXIMUM_TYPE_MEMBERS)?;
    let mut parameters = Vec::with_capacity(count);
    let mut names = HashSet::with_capacity_and_hasher(count, RandomState::default());
    let mut optional = false;
    for index in 0..count {
        let name = if reader.read_bool("effective callable parameter name presence")? {
            let name = reader.read_bytes("effective callable parameter name")?;
            if !is_valid_variable_name(name) {
                return Err(protocol("effective callable parameter name must be a PHP variable name"));
            }

            if !names.insert(name.to_vec()) {
                return Err(protocol(format!(
                    "effective callable parameter `{}` is duplicated",
                    String::from_utf8_lossy(name)
                )));
            }

            Some(VariableIdentifier(word(name)))
        } else {
            None
        };

        let parameter_type = if reader.read_bool("effective callable parameter type presence")? {
            Some(Arc::new(decode_value_type(&mut reader, &request_type, codebase)?))
        } else {
            None
        };

        let closure_this_type = if reader.read_bool("effective callable parameter closure-this type presence")? {
            Some(Arc::new(decode_value_type(&mut reader, &request_type, codebase)?))
        } else {
            None
        };

        let out_type = if reader.read_bool("effective callable parameter out-type presence")? {
            Some(Arc::new(decode_value_type(&mut reader, &request_type, codebase)?))
        } else {
            None
        };

        let flags = reader.read_u8("effective callable parameter flags")?;
        if flags & !0b111 != 0 {
            return Err(protocol(format!("effective callable parameter has unknown flags {flags:#04x}")));
        }

        let by_reference = flags & 1 != 0;
        let variadic = flags & 2 != 0;
        let has_default = flags & 4 != 0;
        if variadic && index + 1 != count {
            return Err(protocol("effective variadic callable parameter must be last"));
        }

        if variadic && has_default {
            return Err(protocol("effective variadic callable parameter cannot have a default"));
        }

        if optional && !has_default && !variadic {
            return Err(protocol("required effective callable parameter cannot follow an optional one"));
        }

        optional |= has_default || variadic;
        parameters.push(
            TCallableParameter::new(parameter_type, by_reference, variadic, has_default)
                .with_name(name)
                .with_closure_this_type(closure_this_type)
                .with_out_type(out_type),
        );
    }

    reader.finish()?;
    Ok(Some(EffectiveCallableSignature { parameters, allows_named_arguments, display_name }))
}

pub(super) fn decode_assertion_response<'type_info, F>(
    payload: &[u8],
    request_type: F,
) -> Result<Option<crate::plugin::provider::assertion::InvocationAssertions>, ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    let mut reader = message_reader(payload, ASSERTION_RESPONSE)?;
    if !reader.read_bool("handled flag")? {
        reader.finish()?;
        return Ok(None);
    }

    let type_assertions = decode_assertion_map(&mut reader, &request_type)?;
    let if_true = decode_assertion_map(&mut reader, &request_type)?;
    let if_false = decode_assertion_map(&mut reader, &request_type)?;
    reader.finish()?;

    let assertions = crate::plugin::provider::assertion::InvocationAssertions { type_assertions, if_true, if_false };
    if assertions.is_empty() {
        return Err(protocol("handled assertion provider response contains no assertions"));
    }

    Ok(Some(assertions))
}

fn decode_assertion_map<'type_info, F>(
    reader: &mut PayloadReader<'_>,
    request_type: &F,
) -> Result<BTreeMap<Word, Conjunction<Assertion>>, ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    let count = reader.read_count("invocation assertion parameters", MAXIMUM_TYPE_MEMBERS)?;
    let mut assertions = BTreeMap::new();
    for _ in 0..count {
        let parameter = reader.read_bytes("invocation assertion parameter")?;
        if !is_valid_variable_name(parameter) {
            return Err(protocol("invocation assertion parameter must be a PHP variable name"));
        }

        let assertion_count = reader.read_count("invocation assertion facts", MAXIMUM_TYPE_MEMBERS)?;
        if assertion_count == 0 {
            return Err(protocol("invocation assertion parameter has no facts"));
        }
        let mut facts = Vec::with_capacity(assertion_count);
        for _ in 0..assertion_count {
            facts.push(decode_assertion(reader, request_type)?);
        }

        if assertions.insert(word(parameter), facts).is_some() {
            return Err(protocol("invocation assertion parameter is duplicated"));
        }
    }

    Ok(assertions)
}

#[allow(clippy::too_many_lines)]
fn decode_assertion<'type_info, F>(
    reader: &mut PayloadReader<'_>,
    request_type: &F,
) -> Result<Assertion, ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    Ok(match reader.read_u8("invocation assertion kind")? {
        1 => Assertion::Any,
        2 => Assertion::IsType(decode_assertion_atomic(reader, request_type)?),
        3 => Assertion::IsNotType(decode_assertion_atomic(reader, request_type)?),
        4 => Assertion::Falsy,
        5 => Assertion::Truthy,
        6 => Assertion::IsIdentical(decode_assertion_atomic(reader, request_type)?),
        7 => Assertion::IsNotIdentical(decode_assertion_atomic(reader, request_type)?),
        8 => Assertion::IsEqual(decode_assertion_atomic(reader, request_type)?),
        9 => Assertion::IsNotEqual(decode_assertion_atomic(reader, request_type)?),
        10 => Assertion::IsEqualIsset,
        11 => Assertion::IsIsset,
        12 => Assertion::IsNotIsset,
        13 => Assertion::HasStringArrayAccess,
        14 => Assertion::HasIntOrStringArrayAccess,
        15 => Assertion::ArrayKeyExists,
        16 => Assertion::ArrayKeyDoesNotExist,
        17 => Assertion::InArray(decode_type(reader, request_type, 0)?),
        18 => Assertion::NotInArray(decode_type(reader, request_type, 0)?),
        19 => Assertion::HasArrayKey(decode_assertion_array_key(reader)?),
        20 => Assertion::DoesNotHaveArrayKey(decode_assertion_array_key(reader)?),
        21 => Assertion::HasNonnullEntryForKey(decode_assertion_array_key(reader)?),
        22 => Assertion::DoesNotHaveNonnullEntryForKey(decode_assertion_array_key(reader)?),
        23 => Assertion::Empty,
        24 => Assertion::NonEmpty,
        25 => Assertion::NonEmptyCountable(reader.read_bool("non-empty countable negatable flag")?),
        26 => Assertion::EmptyCountable,
        27 => Assertion::HasExactCount(decode_assertion_count(reader)?),
        28 => Assertion::HasAtLeastCount(decode_assertion_count(reader)?),
        29 => Assertion::DoesNotHaveExactCount(decode_assertion_count(reader)?),
        30 => Assertion::DoesNotHasAtLeastCount(decode_assertion_count(reader)?),
        31 => Assertion::IsLessThan(reader.read_u64("less-than bound")? as i64),
        32 => Assertion::IsLessThanOrEqual(reader.read_u64("less-than-or-equal bound")? as i64),
        33 => Assertion::IsGreaterThan(reader.read_u64("greater-than bound")? as i64),
        34 => Assertion::IsGreaterThanOrEqual(reader.read_u64("greater-than-or-equal bound")? as i64),
        35 => Assertion::IsLessThanFromBound(reader.read_u64("derived less-than bound")? as i64),
        36 => Assertion::IsLessThanOrEqualFromBound(reader.read_u64("derived less-than-or-equal bound")? as i64),
        37 => Assertion::IsGreaterThanFromBound(reader.read_u64("derived greater-than bound")? as i64),
        38 => Assertion::IsGreaterThanOrEqualFromBound(reader.read_u64("derived greater-than-or-equal bound")? as i64),
        39 => Assertion::IsLessThanVariable(word(reader.read_bytes("less-than variable")?)),
        40 => Assertion::IsLessThanOrEqualVariable(word(reader.read_bytes("less-than-or-equal variable")?)),
        41 => Assertion::IsGreaterThanVariable(word(reader.read_bytes("greater-than variable")?)),
        42 => Assertion::IsGreaterThanOrEqualVariable(word(reader.read_bytes("greater-than-or-equal variable")?)),
        43 => Assertion::Countable,
        44 => Assertion::NotCountable(reader.read_bool("not-countable negatable flag")?),
        45 => Assertion::StringLengthLessThan(reader.read_u64("string length less-than bound")? as i64),
        46 => Assertion::StringLengthGreaterThanOrEqual(
            reader.read_u64("string length greater-than-or-equal bound")? as i64
        ),
        47 => Assertion::IsStrictSubclassOf(decode_assertion_atomic(reader, request_type)?),
        48 => Assertion::IsNotStrictSubclassOf(decode_assertion_atomic(reader, request_type)?),
        unknown => return Err(protocol(format!("unknown invocation assertion kind {unknown}"))),
    })
}

fn decode_assertion_atomic<'type_info, F>(
    reader: &mut PayloadReader<'_>,
    request_type: &F,
) -> Result<TAtomic, ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    let union = decode_type(reader, request_type, 0)?;
    let mut types = union.types.into_owned();
    if types.len() != 1 {
        return Err(protocol("invocation type assertion requires exactly one atomic type"));
    }

    types.pop().ok_or_else(|| protocol("invocation type assertion contains no atomic type"))
}

fn decode_assertion_array_key(reader: &mut PayloadReader<'_>) -> Result<ArrayKey, ExternalAnalyzerError> {
    Ok(match reader.read_u8("invocation assertion array-key kind")? {
        1 => ArrayKey::Integer(reader.read_u64("invocation assertion integer array key")? as i64),
        2 => ArrayKey::String(word(reader.read_bytes("invocation assertion string array key")?)),
        3 => ArrayKey::ClassLikeConstant {
            class_like_name: word(reader.read_bytes("invocation assertion array-key class")?),
            constant_name: word(reader.read_bytes("invocation assertion array-key constant")?),
        },
        unknown => return Err(protocol(format!("unknown invocation assertion array-key kind {unknown}"))),
    })
}

fn decode_assertion_count(reader: &mut PayloadReader<'_>) -> Result<usize, ExternalAnalyzerError> {
    usize::try_from(reader.read_u64("invocation assertion count")?)
        .map_err(|_| protocol("invocation assertion count exceeds usize::MAX"))
}

pub(super) fn handle_type_comparison_request<'type_info, F>(
    payload: &[u8],
    codebase: &CodebaseMetadata,
    argument_type: F,
) -> Result<Vec<u8>, ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    let mut reader = message_reader(payload, TYPE_COMPARISON_REQUEST)?;
    let operation = reader.read_u8("type comparison operation")?;
    let left = decode_value_type(&mut reader, &argument_type, codebase)?;
    let right = decode_value_type(&mut reader, &argument_type, codebase)?;
    let result = compare_types(operation, &left, &right, codebase)?;
    reader.finish()?;

    let mut writer = message_writer(TYPE_COMPARISON_RESPONSE);
    writer.write_bool(result);
    Ok(writer.finish())
}

fn handle_type_comparison_batch_request<'type_info, F>(
    payload: &[u8],
    codebase: &CodebaseMetadata,
    argument_type: F,
) -> Result<(usize, Vec<u8>), ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    let mut reader = message_reader(payload, TYPE_COMPARISON_BATCH_REQUEST)?;
    let count = reader.read_count("type comparisons", MAXIMUM_TYPE_COMPARISONS)?;
    if count == 0 {
        return Err(protocol("type comparison request contains no comparisons"));
    }
    let mut writer = message_writer(TYPE_COMPARISON_BATCH_RESPONSE);
    writer.write_u32(count as u32);
    for _ in 0..count {
        let operation = reader.read_u8("type comparison operation")?;
        let left = decode_value_type(&mut reader, &argument_type, codebase)?;
        let right = decode_value_type(&mut reader, &argument_type, codebase)?;
        let result = compare_types(operation, &left, &right, codebase)?;
        writer.write_bool(result);
    }
    reader.finish()?;

    Ok((count, writer.finish()))
}

fn compare_types(
    operation: u8,
    left: &TUnion,
    right: &TUnion,
    codebase: &CodebaseMetadata,
) -> Result<bool, ExternalAnalyzerError> {
    match operation {
        TYPE_COMPARISON_EQUAL => Ok(left == right),
        TYPE_COMPARISON_CONTAINED_BY => Ok(union_comparator::is_contained(codebase, left, right)),
        TYPE_COMPARISON_CAN_BE_IDENTICAL => Ok(union_comparator::can_be_identical(codebase, left, right)),
        unknown => Err(protocol(format!("unknown type comparison operation {unknown}"))),
    }
}

pub(super) fn handle_nested_request<'type_info, F>(
    payload: &[u8],
    codebase: &CodebaseMetadata,
    session: &ExternalAnalysisSession,
    argument_type: F,
) -> Result<(NestedRequestKind, Vec<u8>), ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    let kind = message_kind(payload)?;
    match kind {
        TYPE_COMPARISON_REQUEST => handle_type_comparison_request(payload, codebase, argument_type)
            .map(|response| (NestedRequestKind::TypeComparison, response)),
        TYPE_COMPARISON_BATCH_REQUEST => handle_type_comparison_batch_request(payload, codebase, argument_type)
            .map(|(count, response)| (NestedRequestKind::TypeComparisonBatch(count), response)),
        metadata::CODEBASE_QUERY_REQUEST => {
            let mut reader = message_reader(payload, metadata::CODEBASE_QUERY_REQUEST)?;
            let mut writer = message_writer(metadata::CODEBASE_QUERY_RESPONSE);
            metadata::handle_query(&mut reader, codebase, session, &mut writer)?;
            reader.finish()?;
            Ok((NestedRequestKind::CodebaseQuery, writer.finish()))
        }
        unknown => Err(protocol(format!("unknown nested analyzer request kind {unknown}"))),
    }
}

fn decode_value_type<'type_info, F>(
    reader: &mut PayloadReader<'_>,
    argument_type: &F,
    codebase: &CodebaseMetadata,
) -> Result<TUnion, ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    let mut value_type = decode_type(reader, argument_type, 0)?;
    expand_union(codebase, &mut value_type, &TypeExpansionOptions::default());

    Ok(resolve_free_key_templates(value_type, codebase))
}

fn decode_type<'type_info, F>(
    reader: &mut PayloadReader<'_>,
    argument_type: &F,
    depth: usize,
) -> Result<TUnion, ExternalAnalyzerError>
where
    F: Fn(usize) -> Option<&'type_info TUnion>,
{
    if depth >= MAXIMUM_TYPE_DEPTH {
        return Err(protocol("external type exceeds the maximum nesting depth"));
    }

    let tag = reader.read_u8("type tag")?;
    let next_depth = depth + 1;
    Ok(match tag {
        TYPE_REFERENCE => {
            let handle = reader.read_u32("type reference handle")? as usize;
            argument_type(handle)
                .cloned()
                .ok_or_else(|| protocol(format!("type references unknown request-local handle {handle}")))?
        }
        TYPE_MIXED => get_mixed(),
        TYPE_NEVER => get_never(),
        TYPE_NULL => TUnion::from_atomic(TAtomic::Null),
        TYPE_VOID => TUnion::from_atomic(TAtomic::Void),
        TYPE_BOOL => get_bool(),
        TYPE_TRUE => get_true(),
        TYPE_FALSE => get_false(),
        TYPE_INT => get_int(),
        TYPE_FLOAT => get_float(),
        TYPE_STRING => get_string(),
        TYPE_LITERAL_STRING => get_literal_string(word(reader.read_bytes("literal string")?)),
        TYPE_OBJECT => get_object(),
        TYPE_NAMED_OBJECT => {
            let name = reader.read_bytes("object name")?;
            if name.is_empty() {
                return Err(protocol("named object type has an empty name"));
            }

            let parameter_count = reader.read_count("object type parameters", MAXIMUM_TYPE_MEMBERS)?;
            let parameters = if parameter_count == 0 {
                None
            } else {
                let mut parameters = Vec::with_capacity(parameter_count);
                for _ in 0..parameter_count {
                    parameters.push(decode_type(reader, argument_type, next_depth)?);
                }
                Some(parameters)
            };

            TUnion::from_atomic(TAtomic::Object(TObject::Named(TNamedObject::new_with_type_parameters(
                word(name),
                parameters,
            ))))
        }
        TYPE_ARRAY => {
            let key = decode_type(reader, argument_type, next_depth)?;
            let value = decode_type(reader, argument_type, next_depth)?;
            get_keyed_array(key, value)
        }
        TYPE_LIST => get_list(decode_type(reader, argument_type, next_depth)?),
        TYPE_UNION => {
            let member_count = reader.read_count("union members", MAXIMUM_TYPE_MEMBERS)?;
            if member_count == 0 {
                return Err(protocol("union type contains no members"));
            }

            let mut atomics = Vec::with_capacity(member_count);
            for _ in 0..member_count {
                let member = decode_type(reader, argument_type, next_depth)?;
                atomics.extend(member.types.into_owned());
            }

            TUnion::from_vec(atomics)
        }
        TYPE_NON_NEGATIVE_INT => get_non_negative_int(),
        TYPE_NON_EMPTY_STRING => get_non_empty_string(),
        TYPE_LITERAL_INT => TUnion::from_atomic(TAtomic::Scalar(TScalar::Integer(TInteger::Literal(
            reader.read_u64("literal integer")? as i64,
        )))),
        TYPE_COMPLETE => decode_complete_union(reader, next_depth)?,
        unknown => return Err(protocol(format!("unknown external type tag {unknown}"))),
    })
}

pub(super) fn decode_complete_union(
    reader: &mut PayloadReader<'_>,
    depth: usize,
) -> Result<TUnion, ExternalAnalyzerError> {
    ensure_type_depth(depth)?;
    let flags = reader.read_u16("complete union flags")?;
    let count = reader.read_count("complete union atomic types", MAXIMUM_TYPE_MEMBERS)?;
    if count == 0 {
        return Err(protocol("complete union type contains no atomic types"));
    }

    let mut atomics = Vec::with_capacity(count);
    for _ in 0..count {
        atomics.push(decode_complete_atomic(reader, depth + 1)?);
    }

    let mut union = TUnion::from_vec(atomics);
    union.set_had_template(flags & (1 << 0) != 0);
    union.set_by_reference(flags & (1 << 1) != 0);
    union.set_reference_free(flags & (1 << 2) != 0);
    union.set_possibly_undefined_from_try(flags & (1 << 3) != 0);
    union.set_possibly_undefined(flags & (1 << 4) != 0, None);
    union.set_ignore_nullable_issues(flags & (1 << 5) != 0);
    union.set_ignore_falsable_issues(flags & (1 << 6) != 0);
    union.set_from_template_default(flags & (1 << 7) != 0);
    union.set_populated(flags & (1 << 8) != 0);
    union.set_nullsafe_null(flags & (1 << 9) != 0);
    union.set_from_unspecified_template(flags & (1 << 10) != 0);
    Ok(union)
}

#[allow(clippy::too_many_lines)]
fn decode_complete_atomic(reader: &mut PayloadReader<'_>, depth: usize) -> Result<TAtomic, ExternalAnalyzerError> {
    ensure_type_depth(depth)?;
    Ok(match reader.read_u8("complete atomic type tag")? {
        SNAPSHOT_SCALAR => TAtomic::Scalar(decode_complete_scalar(reader, depth + 1)?),
        SNAPSHOT_CALLABLE => TAtomic::Callable(decode_complete_callable(reader, depth + 1)?),
        SNAPSHOT_MIXED => {
            let flags = reader.read_u8("mixed flags")?;
            let truthiness = match reader.read_u8("mixed truthiness")? {
                0 => TMixedTruthiness::Undetermined,
                1 => TMixedTruthiness::Truthy,
                2 => TMixedTruthiness::Falsy,
                unknown => return Err(protocol(format!("unknown mixed truthiness {unknown}"))),
            };

            let mut mixed = TMixed::new()
                .with_is_isset_from_loop(flags & (1 << 0) != 0)
                .with_is_non_null(flags & (1 << 1) != 0)
                .with_truthiness(truthiness);

            if flags & (1 << 2) != 0 {
                mixed = mixed.as_empty();
            }

            TAtomic::Mixed(mixed)
        }
        SNAPSHOT_OBJECT => TAtomic::Object(decode_complete_object(reader, depth + 1)?),
        SNAPSHOT_ARRAY => TAtomic::Array(decode_complete_array(reader, depth + 1)?),
        SNAPSHOT_ITERABLE => {
            let key_type = Arc::new(decode_complete_union(reader, depth + 1)?);
            let value_type = Arc::new(decode_complete_union(reader, depth + 1)?);
            let intersection_types = decode_optional_complete_atomics(reader, depth + 1)?;
            TAtomic::Iterable(TIterable { key_type, value_type, intersection_types })
        }
        SNAPSHOT_RESOURCE => TAtomic::Resource(TResource::new(match reader.read_u8("resource state")? {
            0 => None,
            1 => Some(false),
            2 => Some(true),
            unknown => return Err(protocol(format!("unknown resource state {unknown}"))),
        })),
        SNAPSHOT_REFERENCE => TAtomic::Reference(decode_complete_reference(reader, depth + 1)?),
        SNAPSHOT_GENERIC_PARAMETER => TAtomic::GenericParameter(TGenericParameter {
            parameter_name: word(reader.read_bytes("generic parameter name")?),
            constraint: Arc::new(decode_complete_union(reader, depth + 1)?),
            defining_entity: decode_generic_parent(reader)?,
            intersection_types: decode_optional_complete_atomics(reader, depth + 1)?,
        }),
        SNAPSHOT_VARIABLE => TAtomic::Variable(word(reader.read_bytes("variable type name")?)),
        SNAPSHOT_CONDITIONAL => TAtomic::Conditional(TConditional::new(
            Arc::new(decode_complete_union(reader, depth + 1)?),
            Arc::new(decode_complete_union(reader, depth + 1)?),
            Arc::new(decode_complete_union(reader, depth + 1)?),
            Arc::new(decode_complete_union(reader, depth + 1)?),
            reader.read_bool("conditional negated flag")?,
        )),
        SNAPSHOT_DERIVED => TAtomic::Derived(decode_complete_derived(reader, depth + 1)?),
        SNAPSHOT_ALIAS => {
            let alias = TAlias::new(word(reader.read_bytes("alias class")?), word(reader.read_bytes("alias name")?));

            TAtomic::Alias(alias.with_parameters(decode_optional_complete_unions(reader, depth + 1)?))
        }
        SNAPSHOT_NEVER => TAtomic::Never,
        SNAPSHOT_NULL => TAtomic::Null,
        SNAPSHOT_VOID => TAtomic::Void,
        SNAPSHOT_PLACEHOLDER => TAtomic::Placeholder,
        unknown => return Err(protocol(format!("unknown complete atomic type tag {unknown}"))),
    })
}

fn decode_complete_scalar(reader: &mut PayloadReader<'_>, depth: usize) -> Result<TScalar, ExternalAnalyzerError> {
    Ok(match reader.read_u8("complete scalar type kind")? {
        1 => TScalar::Generic,
        2 => TScalar::Numeric,
        3 => TScalar::ArrayKey,
        4 => TScalar::Bool(TBool::new(match reader.read_u8("boolean refinement")? {
            0 => None,
            1 => Some(false),
            2 => Some(true),
            unknown => return Err(protocol(format!("unknown boolean refinement {unknown}"))),
        })),
        5 => TScalar::Integer(match reader.read_u8("integer refinement")? {
            1 => TInteger::Literal(reader.read_u64("literal integer")? as i64),
            2 => TInteger::From(reader.read_u64("minimum integer")? as i64),
            3 => TInteger::To(reader.read_u64("maximum integer")? as i64),
            4 => {
                TInteger::Range(reader.read_u64("minimum integer")? as i64, reader.read_u64("maximum integer")? as i64)
            }
            5 => TInteger::Unspecified,
            6 => TInteger::UnspecifiedLiteral,
            unknown => return Err(protocol(format!("unknown integer refinement {unknown}"))),
        }),
        6 => TScalar::Float(match reader.read_u8("float refinement")? {
            1 => TFloat::Float,
            2 => TFloat::UnspecifiedLiteral,
            3 => TFloat::literal(f64::from_bits(reader.read_u64("literal float")?)),
            4 => TFloat::Finite,
            5 => TFloat::PositiveInfinite,
            6 => TFloat::NegativeInfinite,
            7 => TFloat::Nan,
            unknown => return Err(protocol(format!("unknown float refinement {unknown}"))),
        }),
        7 => {
            let literal = match reader.read_u8("string literal kind")? {
                0 => None,
                1 => Some(TStringLiteral::Unspecified),
                2 => Some(TStringLiteral::Value(word(reader.read_bytes("literal string")?))),
                unknown => return Err(protocol(format!("unknown string literal kind {unknown}"))),
            };
            let flags = reader.read_u8("string flags")?;
            let casing = match reader.read_u8("string casing")? {
                0 => TStringCasing::Unspecified,
                1 => TStringCasing::Lowercase,
                2 => TStringCasing::Uppercase,
                unknown => return Err(protocol(format!("unknown string casing {unknown}"))),
            };
            let string = TString::new(
                literal,
                flags & (1 << 0) != 0,
                flags & (1 << 1) != 0,
                flags & (1 << 2) != 0,
                flags & (1 << 3) != 0,
                casing,
            );
            TScalar::String(match (flags >> 4) & 0b11 {
                0 => string,
                1 => string.with_decimal_int(true),
                2 => string.with_decimal_int(false),
                _ => return Err(protocol("a string type cannot be both a decimal and a non-decimal integer")),
            })
        }
        8 => TScalar::ClassLikeString(decode_complete_class_like_string(reader, depth + 1)?),
        unknown => return Err(protocol(format!("unknown complete scalar type kind {unknown}"))),
    })
}

fn decode_complete_class_like_string(
    reader: &mut PayloadReader<'_>,
    depth: usize,
) -> Result<TClassLikeString, ExternalAnalyzerError> {
    Ok(match reader.read_u8("class-like string variant")? {
        1 => TClassLikeString::Any { kind: decode_class_like_string_kind(reader)? },
        2 => TClassLikeString::Generic {
            kind: decode_class_like_string_kind(reader)?,
            parameter_name: word(reader.read_bytes("class-like string parameter")?),
            defining_entity: decode_generic_parent(reader)?,
            constraint: Arc::new(decode_complete_atomic(reader, depth + 1)?),
        },
        3 => TClassLikeString::Literal { value: word(reader.read_bytes("literal class-like string")?) },
        4 => TClassLikeString::OfType {
            kind: decode_class_like_string_kind(reader)?,
            constraint: Arc::new(decode_complete_atomic(reader, depth + 1)?),
        },
        unknown => return Err(protocol(format!("unknown class-like string variant {unknown}"))),
    })
}

fn decode_class_like_string_kind(
    reader: &mut PayloadReader<'_>,
) -> Result<TClassLikeStringKind, ExternalAnalyzerError> {
    Ok(match reader.read_u8("class-like string kind")? {
        1 => TClassLikeStringKind::Class,
        2 => TClassLikeStringKind::Interface,
        3 => TClassLikeStringKind::Enum,
        4 => TClassLikeStringKind::Trait,
        5 => TClassLikeStringKind::ClassOrEnum,
        unknown => return Err(protocol(format!("unknown class-like string kind {unknown}"))),
    })
}

fn decode_complete_callable(reader: &mut PayloadReader<'_>, depth: usize) -> Result<TCallable, ExternalAnalyzerError> {
    let kind = reader.read_u8("complete callable kind")?;
    if kind == 2 {
        return Ok(TCallable::Alias(decode_function_like_identifier(reader)?));
    }

    if kind != 1 {
        return Err(protocol(format!("unknown complete callable kind {kind}")));
    }

    let pure = reader.read_bool("callable pure flag")?;
    let closure = reader.read_bool("callable closure flag")?;
    let is_static = reader.read_bool("callable static flag")?;
    let has_pure_body = reader.read_bool("callable pure body flag")?;
    let parameter_count = reader.read_count("callable parameters", MAXIMUM_TYPE_MEMBERS)?;
    let mut parameters = Vec::with_capacity(parameter_count);
    for _ in 0..parameter_count {
        let name = if reader.read_bool("callable parameter name presence")? {
            Some(VariableIdentifier(word(reader.read_bytes("callable parameter name")?)))
        } else {
            None
        };

        let parameter_type = if reader.read_bool("callable parameter type presence")? {
            Some(Arc::new(decode_complete_union(reader, depth + 1)?))
        } else {
            None
        };

        let closure_this_type = if reader.read_bool("callable parameter closure-this type presence")? {
            Some(Arc::new(decode_complete_union(reader, depth + 1)?))
        } else {
            None
        };

        let out_type = if reader.read_bool("callable parameter out-type presence")? {
            Some(Arc::new(decode_complete_union(reader, depth + 1)?))
        } else {
            None
        };

        parameters.push(
            TCallableParameter::new(
                parameter_type,
                reader.read_bool("callable parameter by-reference flag")?,
                reader.read_bool("callable parameter variadic flag")?,
                reader.read_bool("callable parameter default flag")?,
            )
            .with_name(name)
            .with_closure_this_type(closure_this_type)
            .with_out_type(out_type),
        );
    }

    let return_type = if reader.read_bool("callable return type presence")? {
        Some(Arc::new(decode_complete_union(reader, depth + 1)?))
    } else {
        None
    };

    let source = if reader.read_bool("callable source presence")? {
        Some(decode_function_like_identifier(reader)?)
    } else {
        None
    };

    let constraint_count = reader.read_count("callable constraints", MAXIMUM_TYPE_MEMBERS)?;
    let mut constraints = Vec::with_capacity(constraint_count);
    for _ in 0..constraint_count {
        let name_count = reader.read_count("callable constraint names", MAXIMUM_TYPE_MEMBERS)?;
        let mut names = Vec::with_capacity(name_count);
        for _ in 0..name_count {
            names.push(VariableIdentifier(word(reader.read_bytes("callable constraint name")?)));
        }

        constraints.push(TCallableConstraint::new(
            names,
            Arc::new(decode_complete_union(reader, depth + 1)?),
            Arc::new(decode_complete_union(reader, depth + 1)?),
        ));
    }

    Ok(TCallable::Signature(
        TCallableSignature::new(pure, closure)
            .with_static(is_static)
            .with_pure_body(has_pure_body)
            .with_parameters(parameters)
            .with_return_type(return_type)
            .with_source(source)
            .with_constraints(constraints),
    ))
}

fn decode_complete_object(reader: &mut PayloadReader<'_>, depth: usize) -> Result<TObject, ExternalAnalyzerError> {
    Ok(match reader.read_u8("complete object kind")? {
        1 => TObject::Any,
        2 => {
            let name = word(reader.read_bytes("named object name")?);
            let type_parameters = decode_optional_complete_unions(reader, depth + 1)?;
            let variances = decode_optional_variances(reader)?;
            let is_static = reader.read_bool("named object static flag")?;
            let is_this = reader.read_bool("named object this flag")?;
            let intersection_types = decode_optional_complete_atomics(reader, depth + 1)?;
            let remapped_parameters = reader.read_bool("named object remapped parameters flag")?;
            TObject::Named(TNamedObject {
                name,
                type_parameters: type_parameters.map(Vec::into_boxed_slice),
                variances: variances.map(Box::new),
                is_static,
                is_this,
                intersection_types: intersection_types.map(Box::new),
                remapped_parameters,
            })
        }
        3 => {
            let name = word(reader.read_bytes("enum name")?);
            match reader.read_optional_string("enum case")? {
                Some(case) => TObject::new_enum_case(name, word(case)),
                None => TObject::new_enum(name),
            }
        }
        4 => {
            let sealed = reader.read_bool("object shape sealed flag")?;
            let property_count = reader.read_count("object shape properties", MAXIMUM_TYPE_MEMBERS)?;
            let mut known_properties = BTreeMap::new();
            for _ in 0..property_count {
                let name = word(reader.read_bytes("object shape property name")?);
                let optional = reader.read_bool("object shape property optional flag")?;
                known_properties.insert(name, (optional, decode_complete_union(reader, depth + 1)?));
            }
            TObject::WithProperties(TObjectWithProperties { known_properties, sealed })
        }
        5 => TObject::HasMethod(TObjectHasMethod {
            method: word(reader.read_bytes("required method name")?),
            intersection_types: decode_optional_complete_atomics(reader, depth + 1)?,
        }),
        6 => TObject::HasProperty(TObjectHasProperty {
            property: word(reader.read_bytes("required property name")?),
            intersection_types: decode_optional_complete_atomics(reader, depth + 1)?,
        }),
        unknown => return Err(protocol(format!("unknown complete object kind {unknown}"))),
    })
}

fn decode_complete_array(reader: &mut PayloadReader<'_>, depth: usize) -> Result<TArray, ExternalAnalyzerError> {
    Ok(match reader.read_u8("complete array kind")? {
        1 => {
            let element_type = Arc::new(decode_complete_union(reader, depth + 1)?);
            let known_elements = if reader.read_bool("known list elements presence")? {
                let count = reader.read_count("known list elements", MAXIMUM_TYPE_MEMBERS)?;
                let mut elements = BTreeMap::new();
                for _ in 0..count {
                    let index = usize::try_from(reader.read_u64("known list element index")?)
                        .map_err(|_| protocol("known list element index exceeds usize::MAX"))?;
                    let optional = reader.read_bool("known list element optional flag")?;
                    elements.insert(index, (optional, decode_complete_union(reader, depth + 1)?));
                }

                Some(elements)
            } else {
                None
            };
            let known_count = if reader.read_bool("known list count presence")? {
                Some(
                    usize::try_from(reader.read_u64("known list count")?)
                        .map_err(|_| protocol("known list count exceeds usize::MAX"))?,
                )
            } else {
                None
            };

            let non_empty = reader.read_bool("list non-empty flag")?;
            TArray::List(TList { element_type, known_elements: known_elements.map(Into::into), known_count, non_empty })
        }
        2 => {
            let known_items = if reader.read_bool("known array items presence")? {
                let count = reader.read_count("known array items", MAXIMUM_TYPE_MEMBERS)?;
                let mut items = BTreeMap::new();
                for _ in 0..count {
                    let key = decode_array_key(reader)?;
                    let optional = reader.read_bool("known array item optional flag")?;
                    items.insert(key, (optional, decode_complete_union(reader, depth + 1)?));
                }
                Some(items)
            } else {
                None
            };

            let parameters = if reader.read_bool("array parameters presence")? {
                Some((
                    Arc::new(decode_complete_union(reader, depth + 1)?),
                    Arc::new(decode_complete_union(reader, depth + 1)?),
                ))
            } else {
                None
            };

            let non_empty = reader.read_bool("array non-empty flag")?;
            TArray::Keyed(TKeyedArray {
                known_items: known_items.map(Into::into),
                parameters,
                non_empty,
                known_non_list: false,
            })
        }
        unknown => return Err(protocol(format!("unknown complete array kind {unknown}"))),
    })
}

fn decode_array_key(reader: &mut PayloadReader<'_>) -> Result<ArrayKey, ExternalAnalyzerError> {
    Ok(match reader.read_u8("array key kind")? {
        1 => ArrayKey::Integer(reader.read_u64("integer array key")? as i64),
        2 => ArrayKey::String(word(reader.read_bytes("string array key")?)),
        3 => ArrayKey::ClassLikeConstant {
            class_like_name: word(reader.read_bytes("array key class")?),
            constant_name: word(reader.read_bytes("array key constant")?),
        },
        unknown => return Err(protocol(format!("unknown array key kind {unknown}"))),
    })
}

fn decode_complete_reference(
    reader: &mut PayloadReader<'_>,
    depth: usize,
) -> Result<TReference, ExternalAnalyzerError> {
    Ok(match reader.read_u8("complete reference kind")? {
        1 => TReference::Symbol {
            name: word(reader.read_bytes("referenced symbol name")?),
            parameters: decode_optional_complete_unions(reader, depth + 1)?,
            variances: decode_optional_variances(reader)?.map(Box::new),
            intersection_types: decode_optional_complete_atomics(reader, depth + 1)?.map(Box::new),
        },
        2 => TReference::Member {
            class_like_name: word(reader.read_bytes("reference member class")?),
            member_selector: match reader.read_u8("reference member selector")? {
                1 => TReferenceMemberSelector::Wildcard,
                2 => TReferenceMemberSelector::Identifier(word(reader.read_bytes("reference member")?)),
                3 => TReferenceMemberSelector::StartsWith(word(reader.read_bytes("reference member prefix")?)),
                4 => TReferenceMemberSelector::EndsWith(word(reader.read_bytes("reference member suffix")?)),
                6 => TReferenceMemberSelector::Contains(word(reader.read_bytes("reference member infix")?)),
                7 => TReferenceMemberSelector::Pattern(word(reader.read_bytes("reference member pattern")?)),
                unknown => return Err(protocol(format!("unknown member reference selector {unknown}"))),
            },
        },
        3 => TReference::Global {
            selector: match reader.read_u8("global reference selector")? {
                2 => TGlobalReferenceSelector::Identifier(word(reader.read_bytes("global reference name")?)),
                3 => TGlobalReferenceSelector::StartsWith(word(reader.read_bytes("global reference prefix")?)),
                4 => TGlobalReferenceSelector::EndsWith(word(reader.read_bytes("global reference suffix")?)),
                5 => TGlobalReferenceSelector::Fallback {
                    name: word(reader.read_bytes("global reference name")?),
                    fallback: word(reader.read_bytes("global reference fallback")?),
                },
                unknown => return Err(protocol(format!("unknown global reference selector {unknown}"))),
            },
        },
        unknown => return Err(protocol(format!("unknown complete reference kind {unknown}"))),
    })
}

fn decode_complete_derived(reader: &mut PayloadReader<'_>, depth: usize) -> Result<TDerived, ExternalAnalyzerError> {
    Ok(match reader.read_u8("complete derived type kind")? {
        1 => TDerived::KeyOf(TKeyOf::new(Arc::new(decode_complete_union(reader, depth + 1)?))),
        2 => TDerived::ValueOf(TValueOf::new(Arc::new(decode_complete_union(reader, depth + 1)?))),
        3 => {
            let count = reader.read_count("int-mask values", MAXIMUM_TYPE_MEMBERS)?;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                values.push(decode_complete_union(reader, depth + 1)?);
            }

            TDerived::IntMask(TIntMask::new(values))
        }
        4 => TDerived::IntMaskOf(TIntMaskOf::new(Arc::new(decode_complete_union(reader, depth + 1)?))),
        5 => {
            let visibility = match reader.read_u8("properties-of visibility")? {
                0 => None,
                1 => Some(Visibility::Public),
                2 => Some(Visibility::Protected),
                3 => Some(Visibility::Private),
                unknown => return Err(protocol(format!("unknown properties-of visibility {unknown}"))),
            };
            TDerived::PropertiesOf(TPropertiesOf {
                visibility,
                target_type: Arc::new(decode_complete_union(reader, depth + 1)?),
            })
        }
        6 => TDerived::IndexAccess(TIndexAccess::new(
            decode_complete_union(reader, depth + 1)?,
            decode_complete_union(reader, depth + 1)?,
        )),
        7 => TDerived::New(TNew::new(Arc::new(decode_complete_union(reader, depth + 1)?))),
        8 => TDerived::TemplateType(TTemplateType::new(
            Arc::new(decode_complete_union(reader, depth + 1)?),
            Arc::new(decode_complete_union(reader, depth + 1)?),
            Arc::new(decode_complete_union(reader, depth + 1)?),
        )),
        9 => {
            let mut intersection = TDerivedIntersection::new(decode_complete_union(reader, depth + 1)?);
            let count = reader.read_count("derived intersection types", MAXIMUM_TYPE_MEMBERS)?;
            for _ in 0..count {
                intersection.add_intersection_type(decode_complete_atomic(reader, depth + 1)?);
            }
            TDerived::Intersection(intersection)
        }
        unknown => return Err(protocol(format!("unknown complete derived type kind {unknown}"))),
    })
}

fn decode_optional_complete_unions(
    reader: &mut PayloadReader<'_>,
    depth: usize,
) -> Result<Option<Vec<TUnion>>, ExternalAnalyzerError> {
    if !reader.read_bool("nested union types presence")? {
        return Ok(None);
    }

    let count = reader.read_count("nested union types", MAXIMUM_TYPE_MEMBERS)?;
    let mut unions = Vec::with_capacity(count);
    for _ in 0..count {
        unions.push(decode_complete_union(reader, depth + 1)?);
    }

    Ok(Some(unions))
}

fn decode_optional_complete_atomics(
    reader: &mut PayloadReader<'_>,
    depth: usize,
) -> Result<Option<Vec<TAtomic>>, ExternalAnalyzerError> {
    if !reader.read_bool("intersection types presence")? {
        return Ok(None);
    }

    let count = reader.read_count("intersection types", MAXIMUM_TYPE_MEMBERS)?;
    let mut atomics = Vec::with_capacity(count);
    for _ in 0..count {
        atomics.push(decode_complete_atomic(reader, depth + 1)?);
    }

    Ok(Some(atomics))
}

fn decode_optional_variances(reader: &mut PayloadReader<'_>) -> Result<Option<Vec<Variance>>, ExternalAnalyzerError> {
    if !reader.read_bool("variances presence")? {
        return Ok(None);
    }

    let count = reader.read_count("variances", MAXIMUM_TYPE_MEMBERS)?;
    let mut variances = Vec::with_capacity(count);
    for _ in 0..count {
        variances.push(match reader.read_u8("variance")? {
            1 => Variance::Invariant,
            2 => Variance::Covariant,
            3 => Variance::Contravariant,
            4 => Variance::Bivariant,
            unknown => return Err(protocol(format!("unknown variance {unknown}"))),
        });
    }

    Ok(Some(variances))
}

fn decode_generic_parent(reader: &mut PayloadReader<'_>) -> Result<GenericParent, ExternalAnalyzerError> {
    Ok(match reader.read_u8("generic parent kind")? {
        1 => GenericParent::ClassLike(word(reader.read_bytes("generic parent class")?)),
        2 => GenericParent::FunctionLike((
            word(reader.read_bytes("generic parent function-like")?),
            word(reader.read_bytes("generic parent member")?),
        )),
        3 => GenericParent::ArrayKey,
        unknown => return Err(protocol(format!("unknown generic parent kind {unknown}"))),
    })
}

pub(super) fn decode_function_like_identifier(
    reader: &mut PayloadReader<'_>,
) -> Result<FunctionLikeIdentifier, ExternalAnalyzerError> {
    Ok(match reader.read_u8("function-like identifier kind")? {
        1 => FunctionLikeIdentifier::Function(word(reader.read_bytes("function name")?)),
        2 => FunctionLikeIdentifier::Method(
            word(reader.read_bytes("method class")?),
            word(reader.read_bytes("method name")?),
        ),
        3 => FunctionLikeIdentifier::Closure(word(reader.read_bytes("closure name")?)),
        unknown => return Err(protocol(format!("unknown function-like identifier kind {unknown}"))),
    })
}

pub(super) fn message_writer(kind: u16) -> PayloadWriter {
    message_writer_with_capacity(kind, INITIAL_MESSAGE_CAPACITY)
}

pub(super) fn message_writer_with_capacity(kind: u16, capacity: usize) -> PayloadWriter {
    let mut writer = PayloadWriter::with_capacity(capacity);
    writer.write_raw(&ANALYZER_PROTOCOL_MAGIC);
    writer.write_u16(ANALYZER_PROTOCOL_MAJOR);
    writer.write_u16(ANALYZER_PROTOCOL_MINOR);
    writer.write_u16(kind);
    writer.write_u16(0);
    writer
}

pub(super) fn message_reader(payload: &[u8], expected_kind: u16) -> Result<PayloadReader<'_>, ExternalAnalyzerError> {
    if payload.len() < HEADER_LENGTH {
        return Err(protocol("analyzer payload is shorter than its header"));
    }

    let mut reader = PayloadReader::new(payload);
    if reader.read_array::<4>("analyzer magic")? != ANALYZER_PROTOCOL_MAGIC {
        return Err(protocol("invalid analyzer payload magic"));
    }

    let major = reader.read_u16("analyzer protocol major")?;
    let _minor = reader.read_u16("analyzer protocol minor")?;
    if major != ANALYZER_PROTOCOL_MAJOR {
        return Err(protocol(format!("unsupported analyzer protocol major {major}")));
    }

    let kind = reader.read_u16("analyzer message kind")?;
    if kind != expected_kind {
        return Err(protocol(format!("expected analyzer message kind {expected_kind}, received {kind}")));
    }

    if reader.read_u16("analyzer reserved bits")? != 0 {
        return Err(protocol("analyzer message reserved bits are non-zero"));
    }

    Ok(reader)
}

pub(super) fn message_kind(payload: &[u8]) -> Result<u16, ExternalAnalyzerError> {
    if payload.len() < HEADER_LENGTH {
        return Err(protocol("analyzer message is shorter than its header"));
    }

    let mut reader = PayloadReader::new(payload);
    let magic = reader.read_array::<4>("analyzer protocol magic")?;
    if magic != ANALYZER_PROTOCOL_MAGIC {
        return Err(protocol("invalid analyzer protocol magic"));
    }

    let major = reader.read_u16("analyzer protocol major version")?;
    let minor = reader.read_u16("analyzer protocol minor version")?;
    if major != ANALYZER_PROTOCOL_MAJOR || minor != ANALYZER_PROTOCOL_MINOR {
        return Err(protocol(format!("unsupported analyzer protocol version {major}.{minor}")));
    }

    let kind = reader.read_u16("analyzer message kind")?;
    let reserved = reader.read_u16("analyzer reserved header field")?;
    if reserved != 0 {
        return Err(protocol("analyzer reserved header field is non-zero"));
    }

    Ok(kind)
}

fn non_empty<T>(value: T, field: &str) -> Result<T, ExternalAnalyzerError>
where
    T: AsRef<[u8]>,
{
    if value.as_ref().is_empty() { Err(protocol(format!("{field} cannot be empty"))) } else { Ok(value) }
}

fn is_valid_variable_name(name: &[u8]) -> bool {
    let Some((&first, rest)) = name.strip_prefix(b"$").and_then(|name| name.split_first()) else {
        return false;
    };

    (first == b'_' || first.is_ascii_alphabetic() || first >= 0x80)
        && rest.iter().all(|byte| *byte == b'_' || byte.is_ascii_alphanumeric() || *byte >= 0x80)
}

fn is_valid_identifier(name: &[u8]) -> bool {
    let Some((&first, rest)) = name.split_first() else {
        return false;
    };

    (first == b'_' || first.is_ascii_alphabetic() || first >= 0x80)
        && rest.iter().all(|byte| *byte == b'_' || byte.is_ascii_alphanumeric() || *byte >= 0x80)
}

fn is_valid_symbol_name(name: &[u8]) -> bool {
    name.split(|byte| *byte == b'\\').all(is_valid_identifier)
}

fn validate_method_pattern(pattern: &[u8]) -> Result<(), ExternalAnalyzerError> {
    if let Some(star) = pattern.iter().position(|byte| *byte == b'*')
        && star + 1 != pattern.len()
    {
        return Err(protocol("method target wildcards are only allowed as the final byte"));
    }

    Ok(())
}

fn validate_property_pattern(pattern: &[u8]) -> Result<(), ExternalAnalyzerError> {
    validate_method_pattern(pattern)?;
    if pattern.starts_with(b"$") {
        return Err(protocol("property target names must not begin with `$`"));
    }

    Ok(())
}

fn validate_provider_indices(
    indices: impl IntoIterator<Item = u16>,
    provider_kind: &str,
) -> Result<(), ExternalAnalyzerError> {
    for (expected, actual) in indices.into_iter().enumerate() {
        if actual as usize != expected {
            return Err(protocol(format!(
                "{provider_kind} indices must be dense and ordered; expected {expected}, received {actual}"
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(super) mod testing {
    use super::*;

    #[test]
    fn callable_effects_reject_old_protocol_headers() {
        let mut writer = message_writer(CALLABLE_SIGNATURE_RESPONSE);
        writer.write_bool(false);
        let mut payload = writer.finish();
        payload[4..8].copy_from_slice(&[0, 1, 0, 1]);
        assert!(matches!(decode_callable_signature_response(&payload, &CodebaseMetadata::new(), |_| None),
            Err(ExternalAnalyzerError::Protocol(message)) if message.contains("unsupported analyzer protocol major 1")));
        message_kind(&payload).unwrap_err();
    }

    #[test]
    fn partial_callable_origins_do_not_change_snapshot_bytes() {
        let signature = TCallableSignature::new(false, true)
            .with_parameters(vec![
                TCallableParameter::new(Some(Arc::new(get_int())), false, false, false)
                    .with_name(Some(VariableIdentifier(word("$value")))),
            ])
            .with_return_type(Some(Arc::new(get_int())));
        let partial = signature.clone().with_partial_source(Some(FunctionLikeIdentifier::Function(word("read"))));
        let encode = |signature| {
            let ty = TUnion::from_atomic(TAtomic::Callable(TCallable::Signature(signature)));
            let mut writer = PayloadWriter::new();
            encode_union_snapshot(&mut writer, &ty, &mut Vec::new(), 0).unwrap();
            writer.finish()
        };

        assert_eq!(encode(partial), encode(signature));
    }

    #[test]
    fn global_constant_references_roundtrip() {
        for selector in [
            TGlobalReferenceSelector::Identifier(word(b"MODE_OBJECT")),
            TGlobalReferenceSelector::Fallback { name: word(b"app\\MODE_OBJECT"), fallback: word(b"MODE_OBJECT") },
        ] {
            let reference = TReference::Global { selector };
            let mut writer = PayloadWriter::new();
            let mut types = Vec::new();
            let mut table = SnapshotTypeTable { offset: 0, types: &mut types };
            encode_reference_snapshot(&mut writer, &reference, &mut table, 0).unwrap();

            let payload = writer.finish();
            let mut reader = PayloadReader::new(&payload);
            assert_eq!(decode_complete_reference(&mut reader, 0).unwrap(), reference);
            reader.finish().unwrap();
        }
    }

    #[test]
    fn constant_fallback_references_reject_old_protocol_headers() {
        let mut payload = message_writer(CALLABLE_SIGNATURE_RESPONSE).finish();
        payload[6..8].copy_from_slice(&1u16.to_be_bytes());
        assert!(matches!(message_kind(&payload),
            Err(ExternalAnalyzerError::Protocol(message)) if message.contains("unsupported analyzer protocol version 2.1")));
    }

    #[test]
    fn complete_snapshots_accept_deep_inferred_types() {
        let mut ty = get_int();
        for _ in 0..72 {
            ty = get_list(ty);
        }

        let mut writer = PayloadWriter::new();
        let mut types = Vec::new();
        encode_union_snapshot(&mut writer, &ty, &mut types, 0).unwrap();

        assert_eq!(types.len(), 73);
        assert!(!writer.finish().is_empty());
    }

    #[test]
    fn initialization_rejects_duplicate_stub_filenames() {
        let mut writer = message_writer(INITIALIZE_RESPONSE);
        writer.write_u32(1);
        writer.write_u16(0);
        writer.write_u32(2);
        for _ in 0..2 {
            writer.write_bytes(b"duplicate.php").unwrap();
            writer.write_bytes(b"<?php").unwrap();
        }

        let result = decode_initialization_response(&writer.finish(), &[0]);
        assert!(matches!(result, Err(ExternalAnalyzerError::Protocol(message)) if message.contains("more than once")));
    }

    #[test]
    fn type_comparison_requests_keep_the_singleton_fast_path() {
        let mut writer = message_writer(TYPE_COMPARISON_REQUEST);
        writer.write_u8(TYPE_COMPARISON_CONTAINED_BY);
        writer.write_u8(TYPE_TRUE);
        writer.write_u8(TYPE_BOOL);

        let response = handle_type_comparison_request(&writer.finish(), &CodebaseMetadata::new(), |_| None).unwrap();
        let mut reader = message_reader(&response, TYPE_COMPARISON_RESPONSE).unwrap();
        assert!(reader.read_bool("contained-by result").unwrap());
        reader.finish().unwrap();
    }

    #[test]
    fn type_comparison_requests_batch_mixed_operations() {
        let mut writer = message_writer(TYPE_COMPARISON_BATCH_REQUEST);
        writer.write_u32(3);
        writer.write_u8(TYPE_COMPARISON_EQUAL);
        writer.write_u8(TYPE_INT);
        writer.write_u8(TYPE_INT);
        writer.write_u8(TYPE_COMPARISON_CONTAINED_BY);
        writer.write_u8(TYPE_TRUE);
        writer.write_u8(TYPE_BOOL);
        writer.write_u8(TYPE_COMPARISON_CAN_BE_IDENTICAL);
        writer.write_u8(TYPE_INT);
        writer.write_u8(TYPE_STRING);

        let (count, response) =
            handle_type_comparison_batch_request(&writer.finish(), &CodebaseMetadata::new(), |_| None).unwrap();
        assert_eq!(count, 3);

        let mut reader = message_reader(&response, TYPE_COMPARISON_BATCH_RESPONSE).unwrap();
        assert_eq!(reader.read_count("type comparison results", MAXIMUM_TYPE_COMPARISONS).unwrap(), 3);
        assert!(reader.read_bool("equal result").unwrap());
        assert!(reader.read_bool("contained-by result").unwrap());
        assert!(!reader.read_bool("identity result").unwrap());
        reader.finish().unwrap();
    }

    #[test]
    fn type_comparison_requests_reject_empty_batches() {
        let mut writer = message_writer(TYPE_COMPARISON_BATCH_REQUEST);
        writer.write_u32(0);

        let result = handle_type_comparison_batch_request(&writer.finish(), &CodebaseMetadata::new(), |_| None);
        assert!(matches!(result, Err(ExternalAnalyzerError::Protocol(message)) if message.contains("no comparisons")));
    }

    #[test]
    fn callable_signature_response_resolves_request_type_handles() {
        let request_type = get_literal_string(word(b"value"));
        let mut writer = message_writer(CALLABLE_SIGNATURE_RESPONSE);
        writer.write_bool(true);
        writer.write_bool(true);
        writer.write_bytes(b"Demo::run").unwrap();
        writer.write_bool(false);
        writer.write_u32(1);
        writer.write_bool(true);
        writer.write_bytes(b"$value").unwrap();
        writer.write_bool(true);
        writer.write_u8(TYPE_REFERENCE);
        writer.write_u32(0);
        writer.write_bool(true);
        writer.write_u8(TYPE_REFERENCE);
        writer.write_u32(0);
        writer.write_bool(true);
        writer.write_u8(TYPE_REFERENCE);
        writer.write_u32(0);
        writer.write_u8(0b101);

        let signature = decode_callable_signature_response(&writer.finish(), &CodebaseMetadata::new(), |handle| {
            (handle == 0).then_some(&request_type)
        })
        .unwrap()
        .unwrap();
        assert_eq!(signature.display_name.as_ref().map(|name| name.as_bytes()), Some(b"Demo::run".as_slice()));
        assert!(!signature.allows_named_arguments);
        assert_eq!(signature.parameters.len(), 1);
        let parameter = &signature.parameters[0];
        assert_eq!(parameter.get_name().map(|name| name.0.as_bytes()), Some(b"$value".as_slice()));
        assert_eq!(parameter.get_type_signature(), Some(&request_type));
        assert_eq!(parameter.get_closure_this_type(), Some(&request_type));
        assert_eq!(parameter.get_out_type(), Some(&request_type));
        assert!(parameter.is_by_reference());
        assert!(!parameter.is_variadic());
        assert!(parameter.has_default());
    }

    #[test]
    fn callable_signature_response_rejects_invalid_parameter_names() {
        let mut writer = message_writer(CALLABLE_SIGNATURE_RESPONSE);
        writer.write_bool(true);
        writer.write_bool(false);
        writer.write_bool(true);
        writer.write_u32(1);
        writer.write_bool(true);
        writer.write_bytes(b"$").unwrap();
        writer.write_bool(false);
        writer.write_u8(0);

        let result = decode_callable_signature_response(&writer.finish(), &CodebaseMetadata::new(), |_| None);
        assert!(matches!(result, Err(ExternalAnalyzerError::Protocol(message)) if message.contains("variable name")));
    }

    #[test]
    fn property_type_response_resolves_request_type_handles() {
        let request_type = get_literal_string(word(b"value"));
        let mut writer = message_writer(PROPERTY_TYPE_RESPONSE);
        writer.write_bool(true);
        writer.write_bool(true);
        writer.write_u8(TYPE_REFERENCE);
        writer.write_u32(0);
        writer.write_bool(true);
        writer.write_u8(TYPE_REFERENCE);
        writer.write_u32(0);

        let property = decode_property_type_response(&writer.finish(), &CodebaseMetadata::new(), |handle| {
            (handle == 0).then_some(&request_type)
        })
        .unwrap()
        .unwrap();
        assert_eq!(property.read_type.as_ref(), Some(&request_type));
        assert_eq!(property.write_type.as_ref(), Some(&request_type));
    }

    #[test]
    fn assertion_response_resolves_request_type_handles() {
        let request_type = get_literal_string(word(b"value"));
        let mut writer = message_writer(ASSERTION_RESPONSE);
        writer.write_bool(true);
        writer.write_u32(1);
        writer.write_bytes(b"$value").unwrap();
        writer.write_u32(1);
        writer.write_u8(2);
        writer.write_u8(TYPE_REFERENCE);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);

        let assertions = decode_assertion_response(&writer.finish(), |handle| (handle == 0).then_some(&request_type))
            .unwrap()
            .unwrap();
        assert_eq!(
            assertions.type_assertions.get(&word(b"$value")),
            Some(&vec![Assertion::IsType(request_type.types.first().unwrap().clone())])
        );
    }

    #[test]
    fn assertion_response_rejects_empty_handled_result() {
        let mut writer = message_writer(ASSERTION_RESPONSE);
        writer.write_bool(true);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);

        decode_assertion_response(&writer.finish(), |_| None).unwrap_err();
    }

    #[test]
    fn property_initialization_response_preserves_decision() {
        for initialized in [false, true] {
            let mut writer = message_writer(PROPERTY_INITIALIZATION_RESPONSE);
            writer.write_bool(initialized);

            assert_eq!(decode_property_initialization_response(&writer.finish()).unwrap(), initialized);
        }
    }

    #[test]
    fn class_initializer_response_normalizes_and_deduplicates_methods() {
        let mut writer = message_writer(CLASS_INITIALIZER_RESPONSE);
        writer.write_u32(3);
        writer.write_bytes(b"setUp").unwrap();
        writer.write_bytes(b"initialize").unwrap();
        writer.write_bytes(b"SETUP").unwrap();

        let methods = decode_class_initializer_response(&writer.finish()).unwrap();
        assert_eq!(methods.len(), 2);
        assert!(methods.contains(&word(b"setup")));
        assert!(methods.contains(&word(b"initialize")));
    }

    #[test]
    fn class_initializer_response_rejects_invalid_method_names() {
        let mut writer = message_writer(CLASS_INITIALIZER_RESPONSE);
        writer.write_u32(1);
        writer.write_bytes(b"not-a-method").unwrap();

        let result = decode_class_initializer_response(&writer.finish());
        assert!(matches!(result, Err(ExternalAnalyzerError::Protocol(message)) if message.contains("identifier")));
    }

    #[test]
    fn registration_preserves_declarative_entry_points() {
        let mut writer = message_writer(DESCRIBE_RESPONSE);
        writer.write_u32(1);
        writer.write_string("demo/extension").unwrap();
        writer.write_string("Demo").unwrap();
        writer.write_string("1.0.0").unwrap();
        writer.write_bool(false);
        writer.write_u32(1);
        writer.write_string("demo/plugin").unwrap();
        writer.write_string("Demo plugin").unwrap();
        writer.write_string("Tests declarative entry points").unwrap();
        writer.write_bool(true);
        writer.write_u8(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(1);
        writer.write_bytes(b"FrameworkTestCase").unwrap();
        writer.write_bytes(b"test*").unwrap();
        writer.write_u32(1);
        writer.write_bytes(b"FrameworkTestCase").unwrap();
        writer.write_bytes(b"Framework\\Test").unwrap();
        writer.write_u32(1);
        writer.write_bytes(b"FrameworkTestCase").unwrap();
        writer.write_bytes(b"setUp").unwrap();
        writer.write_u32(1);
        writer.write_bytes(b"FrameworkTestCase").unwrap();
        writer.write_bytes(b"Framework\\Before").unwrap();
        for _ in 0..6 {
            writer.write_u32(0);
        }
        writer.write_u32(1);
        writer.write_u16(0);
        writer.write_u32(1);
        writer.write_string("database/migrations/**/*.php").unwrap();

        let registration = decode_registration(&writer.finish()).unwrap();
        assert_eq!(registration.entry_points.len(), 1);
        assert_eq!(registration.entry_points[0].plugin, 0);
        assert_eq!(registration.entry_points[0].source, word(b"demo/plugin"));
        assert_eq!(registration.entry_points[0].target.class, b"FrameworkTestCase");
        assert_eq!(registration.entry_points[0].target.method, b"test*");
        assert_eq!(registration.attributed_entry_points.len(), 1);
        assert_eq!(registration.attributed_entry_points[0].plugin, 0);
        assert_eq!(registration.attributed_entry_points[0].source, word(b"demo/plugin"));
        assert_eq!(registration.attributed_entry_points[0].class, b"FrameworkTestCase");
        assert_eq!(registration.attributed_entry_points[0].attribute, b"Framework\\Test");
        assert_eq!(registration.class_initializers.len(), 1);
        assert_eq!(registration.class_initializers[0].class, b"FrameworkTestCase");
        assert_eq!(registration.class_initializers[0].method, b"setUp");
        assert_eq!(registration.attributed_class_initializers.len(), 1);
        assert_eq!(registration.attributed_class_initializers[0].attribute, b"Framework\\Before");
        assert_eq!(registration.codebase_scan_hooks.len(), 1);
        assert_eq!(registration.codebase_scan_hooks[0].index, 0);
        assert_eq!(registration.codebase_scan_hooks[0].targets, ["database/migrations/**/*.php"]);
    }

    #[test]
    fn issue_filter_response_requires_ordered_in_range_removals() {
        let mut writer = message_writer(ISSUE_FILTER_RESPONSE);
        writer.write_u32(4);
        writer.write_u32(2);
        writer.write_u32(0);
        writer.write_u32(3);
        assert_eq!(decode_issue_filter_response(&writer.finish(), 4).unwrap(), vec![0, 3]);

        let mut writer = message_writer(ISSUE_FILTER_RESPONSE);
        writer.write_u32(4);
        writer.write_u32(2);
        writer.write_u32(2);
        writer.write_u32(2);
        decode_issue_filter_response(&writer.finish(), 4).unwrap_err();
    }

    #[test]
    fn registration_names_what_each_plugin_registers() {
        let registration = decode_registration(&registration_response_with_initialization()).unwrap();

        assert_eq!(registration.plugins[0].capabilities, ["initialization-hook", "function-return-type-provider"]);
        assert_eq!(registration.extensions[0].plugins, registration.plugins);
    }

    pub fn registration_response() -> Vec<u8> {
        registration_response_with_lifecycle(0)
    }

    pub fn registration_response_with_plugin(extension: &str, identifier: &str, aliases: &[&str]) -> Vec<u8> {
        let mut writer = message_writer(DESCRIBE_RESPONSE);
        writer.write_u32(1);
        writer.write_string(extension).unwrap();
        writer.write_string("Demo").unwrap();
        writer.write_string("1.0.0").unwrap();
        writer.write_bool(false);
        writer.write_u32(1);
        writer.write_string(identifier).unwrap();
        writer.write_string("Demo analyzer").unwrap();
        writer.write_string("Test provider").unwrap();
        writer.write_bool(true);
        writer.write_u8(0);
        writer.write_u32(aliases.len() as u32);
        for alias in aliases {
            writer.write_string(alias).unwrap();
        }
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.finish()
    }

    pub fn registration_response_with_initialization() -> Vec<u8> {
        registration_response_with_lifecycle(8)
    }

    fn registration_response_with_lifecycle(lifecycle: u8) -> Vec<u8> {
        let mut writer = message_writer(DESCRIBE_RESPONSE);
        writer.write_u32(1);
        writer.write_string("demo/extension").unwrap();
        writer.write_string("Demo").unwrap();
        writer.write_string("1.0.0").unwrap();
        writer.write_bool(false);
        writer.write_u32(1);
        writer.write_string("demo").unwrap();
        writer.write_string("Demo analyzer").unwrap();
        writer.write_string("Test provider").unwrap();
        writer.write_bool(true);
        writer.write_u8(lifecycle);
        writer.write_u32(1);
        writer.write_string("example").unwrap();
        writer.write_u32(1);
        writer.write_u16(0);
        writer.write_u8(0);
        writer.write_u32(1);
        writer.write_u8(TARGET_EXACT);
        writer.write_bytes(b"demo_service").unwrap();
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.write_u32(0);
        writer.finish()
    }

    pub fn initialization_response(filename: &[u8], contents: &[u8]) -> Vec<u8> {
        let mut writer = message_writer(INITIALIZE_RESPONSE);
        writer.write_u32(1);
        writer.write_u16(0);
        writer.write_u32(1);
        writer.write_bytes(filename).unwrap();
        writer.write_bytes(contents).unwrap();
        writer.finish()
    }

    pub fn named_object_response(name: &str) -> Vec<u8> {
        let mut writer = message_writer(RETURN_TYPE_RESPONSE);
        writer.write_bool(true);
        writer.write_u8(TYPE_NAMED_OBJECT);
        writer.write_bytes(name.as_bytes()).unwrap();
        writer.write_u32(0);
        writer.finish()
    }

    pub fn reference_response(handle: u32) -> Vec<u8> {
        let mut writer = message_writer(RETURN_TYPE_RESPONSE);
        writer.write_bool(true);
        writer.write_u8(TYPE_REFERENCE);
        writer.write_u32(handle);
        writer.finish()
    }

    fn refined_scalar_response(tag: u8) -> Vec<u8> {
        let mut writer = message_writer(RETURN_TYPE_RESPONSE);
        writer.write_bool(true);
        writer.write_u8(tag);
        writer.finish()
    }

    pub fn non_negative_int_response() -> Vec<u8> {
        refined_scalar_response(TYPE_NON_NEGATIVE_INT)
    }

    pub fn non_empty_string_response() -> Vec<u8> {
        refined_scalar_response(TYPE_NON_EMPTY_STRING)
    }

    pub fn complete_non_empty_string_list_response() -> Vec<u8> {
        let mut writer = message_writer(RETURN_TYPE_RESPONSE);
        writer.write_bool(true);
        writer.write_u8(TYPE_COMPLETE);
        writer.write_u16(0);
        writer.write_u32(1);
        writer.write_u8(SNAPSHOT_ARRAY);
        writer.write_u8(1);
        writer.write_u16(0);
        writer.write_u32(1);
        writer.write_u8(SNAPSHOT_SCALAR);
        writer.write_u8(7);
        writer.write_u8(0);
        writer.write_u8(0);
        writer.write_u8(0);
        writer.write_bool(false);
        writer.write_bool(false);
        writer.write_bool(true);
        writer.finish()
    }
}
