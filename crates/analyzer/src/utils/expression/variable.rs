use foldhash::HashSet;

use mago_span::Span;
use mago_syntax::cst::ArrowFunction;
use mago_syntax::cst::Class;
use mago_syntax::cst::Closure;
use mago_syntax::cst::DirectVariable;
use mago_syntax::cst::Enum;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Function;
use mago_syntax::cst::Interface;
use mago_syntax::cst::Trait;
use mago_syntax::walker::MutWalker;
use mago_syntax::walker::walk_arrow_function_mut;
use mago_syntax::walker::walk_class_mut;
use mago_syntax::walker::walk_closure_mut;
use mago_syntax::walker::walk_closure_use_clause_mut;
use mago_syntax::walker::walk_enum_mut;
use mago_syntax::walker::walk_function_mut;
use mago_syntax::walker::walk_interface_mut;
use mago_syntax::walker::walk_trait_mut;

#[inline]
pub fn get_variables_referenced_in_expression<'arena>(
    expression: &Expression<'arena>,
    ignore_symbols: bool,
) -> HashSet<(&'arena [u8], Span)> {
    let mut scanner = VariableScanner { ignore_symbols, ..Default::default() };

    scanner.walk_expression(expression, &mut ());
    scanner.variables
}

#[derive(Debug, Default)]
struct VariableScanner<'arena> {
    ignore_symbols: bool,
    variables: HashSet<(&'arena [u8], Span)>,
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for VariableScanner<'arena> {
    #[inline]
    fn walk_in_direct_variable(&mut self, direct_variable: &'ast DirectVariable<'arena>, (): &mut ()) {
        self.variables.insert((direct_variable.name, direct_variable.span));
    }

    #[inline]
    fn walk_arrow_function(&mut self, arrow_function: &'ast ArrowFunction<'arena>, context: &mut ()) {
        if self.ignore_symbols {
            self.walk_expression(arrow_function.expression, context);

            return;
        }

        walk_arrow_function_mut(self, arrow_function, context);
    }

    #[inline]
    fn walk_closure(&mut self, closure: &'ast Closure<'arena>, context: &mut ()) {
        if self.ignore_symbols {
            if let Some(closure_use_clause) = closure.use_clause.as_ref() {
                walk_closure_use_clause_mut(self, closure_use_clause, context);
            }

            return;
        }

        walk_closure_mut(self, closure, context);
    }

    #[inline]
    fn walk_function(&mut self, function: &'ast Function<'arena>, context: &mut ()) {
        if self.ignore_symbols {
            return;
        }

        walk_function_mut(self, function, context);
    }

    #[inline]
    fn walk_class(&mut self, class: &'ast Class<'arena>, context: &mut ()) {
        if self.ignore_symbols {
            return;
        }

        walk_class_mut(self, class, context);
    }

    #[inline]
    fn walk_interface(&mut self, interface: &'ast Interface<'arena>, context: &mut ()) {
        if self.ignore_symbols {
            return;
        }

        walk_interface_mut(self, interface, context);
    }

    #[inline]
    fn walk_trait(&mut self, trait_: &'ast Trait<'arena>, context: &mut ()) {
        if self.ignore_symbols {
            return;
        }

        walk_trait_mut(self, trait_, context);
    }

    #[inline]
    fn walk_enum(&mut self, enum_: &'ast Enum<'arena>, context: &mut ()) {
        if self.ignore_symbols {
            return;
        }

        walk_enum_mut(self, enum_, context);
    }
}

/// Returns `true` when `id` is a `$var->a->b` chain that only passes through readonly
/// properties, so what is known about it cannot change after it was read.
pub(crate) fn is_readonly_property_chain(
    codebase: &mago_codex::metadata::CodebaseMetadata,
    locals: &mago_word::WordMap<std::rc::Rc<mago_codex::ttype::union::TUnion>>,
    id: &[u8],
) -> bool {
    use mago_codex::ttype::atomic::TAtomic;
    use mago_codex::ttype::atomic::object::TObject;

    let Some(arrow) = memchr::memmem::rfind(id, b"->") else {
        return false;
    };

    let (base, property) = (&id[..arrow], &id[arrow + 2..]);
    if property.is_empty() || property.iter().any(|byte| matches!(byte, b'[' | b'-' | b'(' | b'$' | b':')) {
        return false;
    }

    let base_is_readonly =
        !base.windows(2).any(|window| window == b"->") || is_readonly_property_chain(codebase, locals, base);
    if !base_is_readonly {
        return false;
    }

    let Some(base_type) = locals.get(&mago_word::word(base)) else {
        return false;
    };

    let property_name = mago_word::concat_word!(b"$", property);

    !base_type.types.is_empty()
        && base_type.types.iter().all(|atomic| match atomic {
            TAtomic::Object(TObject::Named(named)) => codebase
                .get_declaring_property_class(named.name.as_bytes(), property_name.as_bytes())
                .and_then(|class| codebase.get_property(class.as_bytes(), property_name.as_bytes()))
                .is_some_and(|property| property.flags.keeps_its_value()),
            _ => false,
        })
}

/// Collects the variables whose object a closure body may change: a property written through
/// them, a method called on them, or the variable itself passed to a call. The flag is set when
/// the body writes a static property.
#[must_use]
pub fn get_variables_with_mutated_objects<'arena>(
    node: mago_syntax::cst::Node<'_, 'arena>,
) -> (HashSet<&'arena [u8]>, bool) {
    let mut scanner = MutatedObjectScanner::default();
    match node {
        mago_syntax::cst::Node::Expression(expression) => scanner.walk_expression(expression, &mut ()),
        mago_syntax::cst::Node::Block(block) => scanner.walk_block(block, &mut ()),
        _ => {}
    }

    (scanner.variables, scanner.writes_static_property)
}

#[derive(Default)]
struct MutatedObjectScanner<'arena> {
    variables: HashSet<&'arena [u8]>,
    writes_static_property: bool,
}

impl<'arena> MutatedObjectScanner<'arena> {
    fn insert_property_root(&mut self, mut expression: &Expression<'arena>) {
        let mut through_property = false;
        loop {
            expression = match expression {
                Expression::Access(mago_syntax::cst::Access::Property(access)) => {
                    through_property = true;
                    access.object
                }
                Expression::Access(mago_syntax::cst::Access::NullSafeProperty(access)) => {
                    through_property = true;
                    access.object
                }
                Expression::ArrayAccess(access) => access.array,
                Expression::ArrayAppend(append) => append.array,
                Expression::Parenthesized(parenthesized) => parenthesized.expression,
                Expression::Access(mago_syntax::cst::Access::StaticProperty(_)) => {
                    self.writes_static_property = true;

                    return;
                }
                Expression::Variable(mago_syntax::cst::Variable::Direct(variable)) => {
                    if through_property {
                        self.variables.insert(variable.name);
                    }

                    return;
                }
                _ => return,
            };
        }
    }
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for MutatedObjectScanner<'arena> {
    fn walk_in_assignment(&mut self, assignment: &'ast mago_syntax::cst::Assignment<'arena>, (): &mut ()) {
        self.insert_property_root(assignment.lhs);
    }

    fn walk_in_unary_prefix(&mut self, operation: &'ast mago_syntax::cst::UnaryPrefix<'arena>, (): &mut ()) {
        if operation.operator.is_increment_or_decrement() {
            self.insert_property_root(operation.operand);
        }
    }

    fn walk_in_unary_postfix(&mut self, operation: &'ast mago_syntax::cst::UnaryPostfix<'arena>, (): &mut ()) {
        self.insert_property_root(operation.operand);
    }

    fn walk_in_unset(&mut self, unset: &'ast mago_syntax::cst::Unset<'arena>, (): &mut ()) {
        for value in unset.values.iter() {
            self.insert_property_root(value);
        }
    }

    fn walk_in_method_call(&mut self, call: &'ast mago_syntax::cst::MethodCall<'arena>, (): &mut ()) {
        if let Expression::Variable(mago_syntax::cst::Variable::Direct(variable)) = call.object {
            self.variables.insert(variable.name);
        }
    }

    fn walk_in_positional_argument(
        &mut self,
        argument: &'ast mago_syntax::cst::PositionalArgument<'arena>,
        (): &mut (),
    ) {
        if let Expression::Variable(mago_syntax::cst::Variable::Direct(variable)) = argument.value {
            self.variables.insert(variable.name);
        }
    }

    fn walk_in_named_argument(&mut self, argument: &'ast mago_syntax::cst::NamedArgument<'arena>, (): &mut ()) {
        if let Expression::Variable(mago_syntax::cst::Variable::Direct(variable)) = argument.value {
            self.variables.insert(variable.name);
        }
    }
}

/// Whether a closure body may write the captured variable: an assignment, `++`/`--`, `unset()`
/// through it, passing it to a call (which may take it by reference), or capturing it again.
#[must_use]
pub fn may_write_variable(block: &mago_syntax::cst::Block<'_>, name: &[u8]) -> bool {
    let mut scanner = VariableWriteScanner { name, found: false, whole_only: false };
    scanner.walk_block(block, &mut ());

    scanner.found
}

/// Whether evaluating an expression may give the variable itself another value, leaving out writes to its
/// properties and offsets.
#[must_use]
pub fn may_reassign_variable(expression: &Expression<'_>, name: &[u8]) -> bool {
    let mut scanner = VariableWriteScanner { name, found: false, whole_only: true };
    scanner.walk_expression(expression, &mut ());

    scanner.found
}

struct VariableWriteScanner<'name> {
    name: &'name [u8],
    found: bool,
    whole_only: bool,
}

impl VariableWriteScanner<'_> {
    fn is_rooted_here(&self, mut expression: &Expression<'_>) -> bool {
        loop {
            expression = match expression {
                Expression::Access(_) | Expression::ArrayAccess(_) | Expression::ArrayAppend(_) if self.whole_only => {
                    return false;
                }
                Expression::Access(mago_syntax::cst::Access::Property(access)) => access.object,
                Expression::Access(mago_syntax::cst::Access::NullSafeProperty(access)) => access.object,
                Expression::ArrayAccess(access) => access.array,
                Expression::ArrayAppend(append) => append.array,
                Expression::Parenthesized(parenthesized) => parenthesized.expression,
                Expression::Variable(mago_syntax::cst::Variable::Direct(variable)) => {
                    return variable.name == self.name;
                }
                Expression::List(_) | Expression::Array(_) => return true,
                _ => return false,
            };
        }
    }
}

impl<'ast, 'arena> MutWalker<'ast, 'arena, ()> for VariableWriteScanner<'_> {
    fn walk_in_assignment(&mut self, assignment: &'ast mago_syntax::cst::Assignment<'arena>, (): &mut ()) {
        self.found |= self.is_rooted_here(assignment.lhs);
    }

    fn walk_in_unary_prefix(&mut self, operation: &'ast mago_syntax::cst::UnaryPrefix<'arena>, (): &mut ()) {
        self.found |= operation.operator.is_increment_or_decrement() && self.is_rooted_here(operation.operand);
    }

    fn walk_in_unary_postfix(&mut self, operation: &'ast mago_syntax::cst::UnaryPostfix<'arena>, (): &mut ()) {
        self.found |= self.is_rooted_here(operation.operand);
    }

    fn walk_in_unset(&mut self, unset: &'ast mago_syntax::cst::Unset<'arena>, (): &mut ()) {
        self.found |= unset.values.iter().any(|value| self.is_rooted_here(value));
    }

    fn walk_in_positional_argument(
        &mut self,
        argument: &'ast mago_syntax::cst::PositionalArgument<'arena>,
        (): &mut (),
    ) {
        self.found |= self.is_rooted_here(argument.value);
    }

    fn walk_in_named_argument(&mut self, argument: &'ast mago_syntax::cst::NamedArgument<'arena>, (): &mut ()) {
        self.found |= self.is_rooted_here(argument.value);
    }

    fn walk_in_closure_use_clause_variable(
        &mut self,
        variable: &'ast mago_syntax::cst::ClosureUseClauseVariable<'arena>,
        (): &mut (),
    ) {
        self.found |= variable.ampersand.is_some() && variable.variable.name == self.name;
    }

    fn walk_in_foreach(&mut self, foreach: &'ast mago_syntax::cst::Foreach<'arena>, (): &mut ()) {
        self.found |= self.is_rooted_here(foreach.expression);
    }
}
