use mago_allocator::Arena;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::metadata::flags::MetadataFlags;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::cast::cast_atomic_to_callable;
use mago_codex::ttype::union::TUnion;
use mago_syntax::cst::Access;
use mago_syntax::cst::Argument;
use mago_syntax::cst::ArgumentList;
use mago_syntax::cst::ArrayElement;
use mago_syntax::cst::AssignmentOperator;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Call;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_syntax::cst::ForeachTarget;
use mago_syntax::cst::Instantiation;
use mago_syntax::cst::Node;
use mago_syntax::cst::StringPart;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Variable;
use mago_word::Word;
use mago_word::concat_word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::invocation::post_process::is_superglobal_name;
use crate::utils::misc::is_count_function;
use crate::utils::misc::may_count_with_side_effects;

pub(super) struct PurityChecker<'check, 'ctx, 'arena, A>
where
    A: Arena,
{
    pub context: &'check Context<'ctx, 'arena, A>,
    pub artifacts: &'check AnalysisArtifacts,
    pub class_name: Option<Word>,
    pub captured: &'check [Word],
}

impl<'arena, A> PurityChecker<'_, '_, 'arena, A>
where
    A: Arena,
{
    pub(super) fn is_pure<'ast>(&self, mut nodes: Vec<Node<'ast, 'arena>>) -> bool {
        while let Some(node) = nodes.pop() {
            if matches!(node, Node::Closure(_) | Node::ArrowFunction(_)) {
                continue;
            }

            if !self.allows(node) {
                return false;
            }

            node.visit_children(|child| nodes.push(child));
        }

        true
    }

    fn allows(&self, node: Node<'_, 'arena>) -> bool {
        match node {
            Node::Global(_)
            | Node::Static(_)
            | Node::Echo(_)
            | Node::EchoTag(_)
            | Node::Inline(_)
            | Node::ShellExecuteString(_)
            | Node::EvalConstruct(_)
            | Node::IncludeConstruct(_)
            | Node::IncludeOnceConstruct(_)
            | Node::RequireConstruct(_)
            | Node::RequireOnceConstruct(_)
            | Node::PrintConstruct(_)
            | Node::ExitConstruct(_)
            | Node::DieConstruct(_)
            | Node::StaticPropertyAccess(_)
            | Node::IndirectVariable(_)
            | Node::NestedVariable(_)
            | Node::AnonymousClass(_)
            | Node::Function(_)
            | Node::Class(_)
            | Node::Interface(_)
            | Node::Trait(_)
            | Node::Enum(_)
            | Node::HaltCompiler(_)
            | Node::Error(_) => false,
            Node::DirectVariable(variable) => !is_superglobal_name(variable.name),
            Node::Assignment(assignment) => {
                self.writes_own_variable(assignment.lhs)
                    && (!matches!(assignment.operator, AssignmentOperator::Concat(_))
                        || self.has_pure_method(assignment.rhs, b"__toString"))
            }
            Node::UnaryPrefix(unary) => match unary.operator {
                UnaryPrefixOperator::Reference(_) => false,
                UnaryPrefixOperator::PreIncrement(_) | UnaryPrefixOperator::PreDecrement(_) => {
                    self.writes_own_variable(unary.operand)
                }
                UnaryPrefixOperator::StringCast(..) | UnaryPrefixOperator::BinaryCast(..) => {
                    self.has_pure_method(unary.operand, b"__toString")
                }
                _ => true,
            },
            Node::UnaryPostfix(unary) => self.writes_own_variable(unary.operand),
            Node::Binary(binary) => {
                !matches!(binary.operator, BinaryOperator::StringConcat(_))
                    || self.has_pure_method(binary.lhs, b"__toString")
                        && self.has_pure_method(binary.rhs, b"__toString")
            }
            Node::StringPart(part) => match part {
                StringPart::Literal(_) => true,
                StringPart::Expression(expression) => self.has_pure_method(expression, b"__toString"),
                StringPart::BracedExpression(part) => self.has_pure_method(part.expression, b"__toString"),
            },
            Node::Unset(unset) => unset.values.iter().all(|value| self.writes_own_variable(value)),
            Node::Foreach(foreach) => {
                self.is_array(foreach.expression)
                    && match &foreach.target {
                        ForeachTarget::Value(target) => self.writes_own_variable(target.value),
                        ForeachTarget::KeyValue(target) => {
                            self.writes_own_variable(target.key) && self.writes_own_variable(target.value)
                        }
                    }
            }
            Node::YieldFrom(from) => self.is_array(from.iterator),
            Node::VariadicArrayElement(element) => self.is_array(element.value),
            Node::PositionalArgument(argument) => argument.ellipsis.is_none() || self.is_array(argument.value),
            Node::ArrayAccess(access) => self.has_pure_method(access.array, b"offsetGet"),
            Node::PropertyAccess(access) => self.reads_stable_property(access.object, &access.property),
            Node::NullSafePropertyAccess(access) => self.reads_stable_property(access.object, &access.property),
            Node::Clone(clone) => self.has_pure_method(clone.object, b"__clone"),
            Node::Instantiation(instantiation) => self.constructs_without_effect(instantiation),
            Node::Call(call) => self.calls_pure_target(call),
            Node::Pipe(pipe) => self.is_pure_callable(pipe.callable),
            _ => true,
        }
    }

    fn is_captured(&self, mut expression: &Expression<'arena>) -> bool {
        loop {
            expression = match expression {
                Expression::Parenthesized(parenthesized) => parenthesized.expression,
                Expression::Access(Access::Property(access)) => access.object,
                Expression::Access(Access::NullSafeProperty(access)) => access.object,
                Expression::Call(Call::Method(call)) => call.object,
                Expression::Call(Call::NullSafeMethod(call)) => call.object,
                Expression::ArrayAccess(access) => access.array,
                Expression::Variable(Variable::Direct(variable)) => {
                    return variable.name == b"$this"
                        || self.captured.iter().any(|captured| captured.as_bytes() == variable.name);
                }
                _ => return false,
            };
        }
    }

    fn is_array(&self, expression: &Expression<'arena>) -> bool {
        self.artifacts.get_expression_type(expression).is_some_and(|ty| ty.types.iter().all(TAtomic::is_array))
    }

    fn writes_own_variable(&self, target: &Expression<'arena>) -> bool {
        match target {
            Expression::Parenthesized(parenthesized) => self.writes_own_variable(parenthesized.expression),
            Expression::Variable(Variable::Direct(_)) => true,
            Expression::ArrayAccess(access) => {
                self.holds_no_object(access.array) && self.writes_own_variable(access.array)
            }
            Expression::ArrayAppend(append) => {
                self.holds_no_object(append.array) && self.writes_own_variable(append.array)
            }
            Expression::Array(array) => self.writes_own_variables(array.elements.as_slice()),
            Expression::LegacyArray(array) => self.writes_own_variables(array.elements.as_slice()),
            Expression::List(list) => self.writes_own_variables(list.elements.as_slice()),
            _ => false,
        }
    }

    fn writes_own_variables(&self, elements: &[ArrayElement<'arena>]) -> bool {
        elements.iter().all(|element| match element {
            ArrayElement::KeyValue(element) => self.writes_own_variable(element.value),
            ArrayElement::Value(element) => self.writes_own_variable(element.value),
            ArrayElement::Missing(_) => true,
            ArrayElement::Variadic(_) => false,
        })
    }

    fn holds_no_object(&self, expression: &Expression<'arena>) -> bool {
        self.artifacts.get_expression_type(expression).is_none_or(|ty| !ty.has_object_type())
    }

    fn has_pure_method(&self, expression: &Expression<'arena>, method: &[u8]) -> bool {
        self.artifacts.get_expression_type(expression).is_none_or(|ty| {
            every_class(ty, &mut |class| match class {
                Some(class) => self
                    .context
                    .codebase
                    .get_declaring_method(class.as_bytes(), method)
                    .is_none_or(|metadata| metadata.flags.is_pure() || metadata.flags.is_mutation_free()),
                None => false,
            })
        })
    }

    fn reads_stable_property(&self, object: &Expression<'arena>, selector: &ClassLikeMemberSelector<'arena>) -> bool {
        let ClassLikeMemberSelector::Identifier(name) = selector else {
            return false;
        };

        let Some(object_type) = self.artifacts.get_expression_type(object) else {
            return false;
        };

        let codebase = self.context.codebase;
        let name = concat_word!("$", name.value);
        let is_captured = self.is_captured(object);

        object_type.types.iter().all(|atomic| !atomic.is_mixed())
            && every_class(object_type, &mut |class| {
                class.is_some_and(|class| match codebase.get_declaring_property(class.as_bytes(), name.as_bytes()) {
                    Some(property) => {
                        property.hooks.is_empty()
                            && (!is_captured
                                || codebase
                                    .get_property_flags(class.as_bytes(), name.as_bytes())
                                    .is_some_and(MetadataFlags::keeps_its_value))
                    }
                    None => !is_captured && codebase.get_declaring_method(class.as_bytes(), b"__get").is_none(),
                })
            })
    }

    fn constructs_without_effect(&self, instantiation: &Instantiation<'arena>) -> bool {
        let codebase = self.context.codebase;
        let Some(class) = self.get_class_name(instantiation.class) else {
            return false;
        };

        if codebase.get_class_like(class.as_bytes()).is_none()
            || codebase.get_declaring_method(class.as_bytes(), b"__destruct").is_some()
        {
            return false;
        }

        codebase.get_declaring_method(class.as_bytes(), b"__construct").is_none_or(|constructor| {
            (constructor.flags.is_pure()
                || constructor.flags.is_mutation_free()
                || constructor.flags.is_external_mutation_free()
                || constructor.flags.only_assigns_properties())
                && instantiation
                    .argument_list
                    .as_ref()
                    .is_none_or(|arguments| self.references_own_variables(constructor, arguments))
        })
    }

    fn get_class_name(&self, class: &Expression<'arena>) -> Option<Word> {
        match class {
            Expression::Identifier(identifier) => Some(word(self.context.resolved_names.get(identifier))),
            Expression::Self_(_) | Expression::Static(_) => self.class_name,
            Expression::Parent(_) => {
                self.context.codebase.get_class_like(self.class_name?.as_bytes())?.direct_parent_class
            }
            _ => None,
        }
    }

    fn calls_pure_target(&self, call: &Call<'arena>) -> bool {
        let codebase = self.context.codebase;
        let (object, selector, arguments) = match call {
            Call::Function(call) => {
                let Expression::Identifier(identifier) = call.function else {
                    return self.is_pure_callable(call.function);
                };

                let name = self.context.resolve_function_name(identifier);

                return codebase.get_function(name).is_some_and(|function| {
                    self.is_pure_function(function, &call.argument_list)
                        && self.references_own_variables(function, &call.argument_list)
                });
            }
            Call::StaticMethod(call) => {
                let ClassLikeMemberSelector::Identifier(method) = &call.method else {
                    return false;
                };

                return self
                    .get_class_name(call.class)
                    .and_then(|class| codebase.get_declaring_method(class.as_bytes(), method.value))
                    .is_some_and(|method| {
                        method.flags.is_pure() && self.references_own_variables(method, &call.argument_list)
                    });
            }
            Call::Method(call) => (call.object, &call.method, &call.argument_list),
            Call::NullSafeMethod(call) => (call.object, &call.method, &call.argument_list),
        };

        let ClassLikeMemberSelector::Identifier(method) = selector else {
            return false;
        };

        let Some(object_type) = self.artifacts.get_expression_type(object) else {
            return false;
        };

        let is_captured = self.is_captured(object);

        object_type.types.iter().all(|atomic| !atomic.is_mixed())
            && every_class(object_type, &mut |class| {
                class.is_some_and(|class| {
                    codebase.get_declaring_method(class.as_bytes(), method.value).is_some_and(|method| {
                        (method.flags.is_pure()
                            || method.flags.is_mutation_free()
                                && (!is_captured
                                    || codebase
                                        .get_class_like(class.as_bytes())
                                        .is_some_and(|metadata| metadata.flags.is_readonly())))
                            && self.references_own_variables(method, arguments)
                    })
                })
            })
    }

    fn is_pure_function(&self, function: &FunctionLikeMetadata, arguments: &ArgumentList<'arena>) -> bool {
        let name = function.name.as_bytes();
        if function.flags.is_pure() {
            return !is_count_function(name)
                || arguments
                    .arguments
                    .first()
                    .and_then(|argument| self.artifacts.get_expression_type(argument.value()))
                    .is_some_and(|value_type| !may_count_with_side_effects(self.context.codebase, value_type));
        }

        function.flags.is_built_in()
            && callback_position(name)
                .and_then(|position| arguments.arguments.get(position))
                .is_some_and(|argument| argument.is_positional() && self.is_pure_callable(argument.value()))
    }

    fn references_own_variables(&self, target: &FunctionLikeMetadata, arguments: &ArgumentList<'arena>) -> bool {
        if !target.parameters.iter().any(|parameter| parameter.flags.is_by_reference()) {
            return true;
        }

        arguments.arguments.iter().enumerate().all(|(index, argument)| match argument {
            Argument::Positional(argument) => {
                let parameter = target
                    .parameters
                    .get(index)
                    .or_else(|| target.parameters.last().filter(|parameter| parameter.flags.is_variadic()));

                argument.ellipsis.is_none()
                    && (parameter.is_none_or(|parameter| !parameter.flags.is_by_reference())
                        || self.writes_own_variable(argument.value))
            }
            Argument::Named(_) => false,
        })
    }

    fn is_pure_callable(&self, expression: &Expression<'arena>) -> bool {
        let codebase = self.context.codebase;
        let is_pure_target = |target: &FunctionLikeIdentifier| {
            codebase.get_function_like(target).is_some_and(|metadata| metadata.flags.is_pure())
        };

        self.artifacts.get_expression_type(expression).is_some_and(|ty| {
            ty.types.iter().all(|atomic| {
                atomic.is_null()
                    || cast_atomic_to_callable(atomic, codebase, None).is_some_and(|callable| match callable.as_ref() {
                        TCallable::Signature(signature) => signature.has_no_side_effects(),
                        TCallable::Alias(target) => is_pure_target(target),
                    })
            })
        })
    }
}

fn every_class(ty: &TUnion, check: &mut impl FnMut(Option<Word>) -> bool) -> bool {
    ty.types.iter().all(|atomic| match atomic {
        TAtomic::Object(TObject::Named(object)) => check(Some(object.name)),
        TAtomic::Object(TObject::Enum(object)) => check(Some(object.name)),
        TAtomic::Object(_) | TAtomic::Callable(_) => check(None),
        TAtomic::GenericParameter(parameter) => every_class(&parameter.constraint, check),
        _ => true,
    })
}

fn callback_position(function: &[u8]) -> Option<usize> {
    match function {
        b"array_map" | b"call_user_func" | b"call_user_func_array" => Some(0),
        b"array_filter" | b"array_reduce" | b"array_find" | b"array_find_key" | b"array_any" | b"array_all"
        | b"usort" | b"uasort" | b"uksort" => Some(1),
        _ => None,
    }
}
