use mago_syntax::cst::Call;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::MethodCall;
use mago_syntax::cst::NullSafeMethodCall;
use mago_syntax::cst::StaticMethodCall;

fingerprint_variants!(Call<'_>, Function, Method, NullSafeMethod, StaticMethod);

fingerprint_fields!(FunctionCall<'_>, "fn_call", function, argument_list);

fingerprint_fields!(MethodCall<'_>, "method_call", object, method, argument_list);

fingerprint_fields!(NullSafeMethodCall<'_>, "null_safe_method_call", object, method, argument_list);

fingerprint_fields!(StaticMethodCall<'_>, "static_method_call", class, method, argument_list);
