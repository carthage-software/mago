//! PHP standard library providers.

pub mod array;
pub mod closure;
pub mod cookie;
pub mod curl;
pub mod date;
pub mod r#enum;
pub mod exception;
pub mod filter;
pub mod json;
pub mod math;
pub mod object;
pub mod pcre;
pub mod process;
pub mod random;
pub mod reflection;
pub mod session;
pub mod spl;
pub mod string;
pub mod url;
pub mod variable;

use crate::plugin::Plugin;
use crate::plugin::PluginMeta;
use crate::plugin::PluginRegistry;

/// Plugin providing type inference for PHP standard library functions.
pub struct StdlibPlugin;

static META: PluginMeta = PluginMeta::new(
    "stdlib",
    "PHP Standard Library",
    "Type providers for PHP built-in functions (strlen, array_*, json_*, etc.)",
    &["standard", "std", "php-stdlib"],
    true,
);

impl Plugin for StdlibPlugin {
    fn meta(&self) -> &'static PluginMeta {
        &META
    }

    fn register(&self, registry: &mut PluginRegistry) {
        registry.register_function_provider(string::StrlenProvider);
        registry.register_function_provider(string::StringLengthProvider);
        registry.register_function_provider(string::StringPositionProvider);
        registry.register_function_provider(string::ChangeCaseProvider);
        registry.register_function_provider(string::HtmlEscapeProvider);
        registry.register_function_provider(string::LiteralCallProvider);
        registry.register_function_provider(string::StrvalProvider);
        registry.register_function_provider(string::ImplodeProvider);
        registry.register_function_provider(string::SprintfProvider);
        registry.register_function_provider(date::DateProvider);
        registry.register_method_provider(date::DateTimeFormatProvider);
        registry.register_function_provider(curl::CurlGetinfoProvider);
        registry.register_function_provider(json::JsonEncodeProvider);
        registry.register_function_provider(random::RandProvider);
        registry.register_function_provider(random::RandomIntProvider);
        registry.register_function_provider(random::RandomBytesProvider);
        registry.register_function_provider(spl::IteratorToArrayProvider);
        registry.register_function_provider(array::ArrayColumnProvider);
        registry.register_function_provider(array::ArrayFilterProvider);
        registry.register_function_provider(array::ArrayFindProvider);
        registry.register_function_provider(array::ArrayFlipProvider);
        registry.register_function_provider(array::ArrayKeysProvider);
        registry.register_function_provider(array::ArrayIsListProvider);
        registry.register_function_provider(array::ArrayKeyExistsProvider);
        registry.register_function_provider(array::ArrayMapProvider);
        registry.register_function_provider(array::ArrayMergeProvider);
        registry.register_function_provider(array::ArrayMergeRecursiveProvider);
        registry.register_function_provider(array::ArrayDiffKeyProvider);
        registry.register_function_provider(array::ArrayReplaceProvider);
        registry.register_function_provider(array::ArrayPadProvider);
        registry.register_function_provider(array::ArraySliceProvider);
        registry.register_function_provider(array::ArrayShiftProvider);
        registry.register_function_provider(array::ArrayPopProvider);
        registry.register_function_provider(array::ArrayReduceProvider);
        registry.register_function_provider(array::CompactProvider);
        registry.register_function_provider(array::CountProvider);
        registry.register_function_provider(object::GetCalledClassProvider);
        registry.register_function_provider(object::GetClassProvider);
        registry.register_function_provider(object::GetObjectVarsProvider);
        registry.register_function_provider(url::ParseUrlProvider);
        registry.register_function_provider(filter::FilterVarProvider);
        registry.register_function_provider(filter::FilterInputProvider);
        registry.register_function_provider(filter::FilterArrayProvider);
        registry.register_function_provider(math::MinProvider);
        registry.register_function_provider(math::MaxProvider);
        registry.register_function_provider(math::AbsProvider);
        registry.register_function_provider(math::PowProvider);
        registry.register_function_provider(math::IntdivProvider);
        registry.register_function_provider(math::ClampProvider);
        registry.register_function_provider(math::RoundingProvider);
        registry.register_function_provider(array::ArraySumProvider);
        registry.register_function_provider(array::ArrayProductProvider);
        registry.register_function_provider(variable::FloatvalProvider);
        registry.register_function_provider(variable::IntvalProvider);
        registry.register_function_provider(variable::BoolvalProvider);
        registry.register_function_provider(variable::IsNullProvider);
        registry.register_function_provider(array::RangeProvider);
        registry.register_function_provider(pcre::PregMatchPatternProvider);

        registry.register_function_assertion_provider(array::ArrayAllAssertionProvider);
        registry.register_function_assertion_provider(array::InArrayHaystackProvider);
        registry.register_function_assertion_provider(string::StrContainsProvider);
        registry.register_function_assertion_provider(array::ArrayIsListAssertionProvider);
        registry.register_function_assertion_provider(process::ProcOpenPipesProvider);

        registry.register_function_throw_provider(json::JsonEncodeThrowProvider);
        registry.register_function_throw_provider(json::JsonDecodeThrowProvider);

        registry.register_function_call_hook(cookie::SetCookieHook);
        registry.register_function_call_hook(session::SessionSetSaveHandlerHook);
        registry.register_function_call_hook(session::SessionSetCookieParamsHook);
        registry.register_function_call_hook(math::IntdivHook);
        registry.register_function_call_hook(json::JsonArgumentHook);
        registry.register_function_call_hook(pcre::PregLiteralPatternHook);

        registry.register_method_provider(closure::ClosureFromCallableProvider);
        registry.register_method_provider(closure::ClosureGetCurrentProvider);
        registry.register_method_provider(r#enum::EnumCasesProvider);
        registry.register_method_provider(exception::ExceptionGetCodeProvider);
        registry.register_method_provider(reflection::ReflectionMethodGetNameProvider);
        registry.register_method_provider(reflection::ReflectionMethodInvokeProvider);

        registry.register_method_assertion_provider(reflection::ReflectionClassHasMethodAssertionProvider);
    }
}
