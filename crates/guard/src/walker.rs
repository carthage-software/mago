use mago_syntax::cst::Attribute;
use mago_syntax::cst::Class;
use mago_syntax::cst::ClassConstantAccess;
use mago_syntax::cst::Constant;
use mago_syntax::cst::ConstantAccess;
use mago_syntax::cst::Enum;
use mago_syntax::cst::Extends;
use mago_syntax::cst::Function;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::FunctionLikeParameter;
use mago_syntax::cst::FunctionLikeReturnTypeHint;
use mago_syntax::cst::FunctionPartialApplication;
use mago_syntax::cst::Implements;
use mago_syntax::cst::Instantiation;
use mago_syntax::cst::Interface;
use mago_syntax::cst::Namespace;
use mago_syntax::cst::Property;
use mago_syntax::cst::StaticMethodCall;
use mago_syntax::cst::StaticMethodPartialApplication;
use mago_syntax::cst::StaticPropertyAccess;
use mago_syntax::cst::Trait;
use mago_syntax::cst::TraitUse;
use mago_syntax::cst::Use;
use mago_syntax::walker::MutWalker;

use crate::context::GuardContext;
use crate::perimeter::DependenciesGuardWalker;
use crate::structural::StructuralGuardWalker;

/// Runs the perimeter and structural guards in a single walk of the program.
pub struct GuardWalker {
    pub perimeter: bool,
    pub structural: bool,
}

macro_rules! delegate {
    ($flag:ident, $walker:ident, $($hook:ident($node:ident)),* $(,)?) => {
        $(
            fn $hook(&mut self, node: &'ast $node<'arena>, context: &mut GuardContext<'ctx, 'arena>) {
                if self.$flag {
                    $walker.$hook(node, context);
                }
            }
        )*
    };
}

impl<'ast, 'ctx, 'arena> MutWalker<'ast, 'arena, GuardContext<'ctx, 'arena>> for GuardWalker {
    fn walk_in_namespace(&mut self, namespace: &'ast Namespace<'arena>, context: &mut GuardContext<'ctx, 'arena>) {
        context.set_current_namespace(namespace.name.as_ref().map(mago_syntax::cst::Identifier::value));
    }

    fn walk_out_namespace(&mut self, _namespace: &'ast Namespace<'arena>, context: &mut GuardContext<'ctx, 'arena>) {
        context.set_current_namespace(None);
    }

    delegate!(
        perimeter,
        DependenciesGuardWalker,
        walk_in_use(Use),
        walk_in_attribute(Attribute),
        walk_in_extends(Extends),
        walk_in_implements(Implements),
        walk_in_trait_use(TraitUse),
        walk_in_property(Property),
        walk_in_function_like_parameter(FunctionLikeParameter),
        walk_in_function_like_return_type_hint(FunctionLikeReturnTypeHint),
        walk_in_instantiation(Instantiation),
        walk_in_static_method_call(StaticMethodCall),
        walk_in_static_method_partial_application(StaticMethodPartialApplication),
        walk_in_static_property_access(StaticPropertyAccess),
        walk_in_function_call(FunctionCall),
        walk_in_function_partial_application(FunctionPartialApplication),
        walk_in_class_constant_access(ClassConstantAccess),
        walk_in_constant_access(ConstantAccess),
    );

    delegate!(
        structural,
        StructuralGuardWalker,
        walk_in_class(Class),
        walk_in_interface(Interface),
        walk_in_enum(Enum),
        walk_in_trait(Trait),
        walk_in_function(Function),
        walk_in_constant(Constant),
    );
}
