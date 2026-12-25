use foldhash::HashMap;
use foldhash::HashSet;
use mago_names::ResolvedNames;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::*;
use mago_syntax::walker::Walker;
use mago_syntax::walker::walk_program;

use super::ImportBinding;
use super::MemberSelector;
use super::Occurrence;
use super::RuntimeVariables;
use super::ScopeKind;
use super::SelectorKind;
use super::SemanticIndex;
use super::SymbolKey;
use super::SymbolKind;
use super::callables::Callables;
use super::scope::Bindings;
use crate::Range;
use crate::symbol_resolution::same_name;
use crate::symbol_resolution::short_name;

#[derive(Default)]
struct Builder<'arena> {
    locals: Bindings<'arena>,
    occurrences: Vec<Occurrence>,
    names: HashMap<u32, (SymbolKind, bool)>,
    excluded: HashSet<u32>,
    imports: Vec<ImportBinding>,
    namespace_range: Option<Range>,
    member_selectors: Vec<MemberSelector>,
    callables: Callables,
    classes: Vec<u32>,
    runtime_variables: Vec<RuntimeVariables>,
}

pub(crate) fn build(program: &Program<'_>, resolved: &ResolvedNames<'_>, source: &[u8]) -> SemanticIndex {
    let mut builder = Builder::default();
    builder.locals.enter(Range::new(0, source.len() as u32), ScopeKind::File, false);
    walk_program(&Collector, program, &mut builder);

    let mut globals = HashMap::default();
    for (start, end, name, imported) in resolved.iter() {
        let (kind, declaration) = builder.names.get(&start).copied().unwrap_or((SymbolKind::ClassLike, false));
        let raw = &source[start as usize..end as usize];
        let first_end = raw.iter().position(|byte| *byte == b'\\').unwrap_or(raw.len());
        let import = builder.imports.iter().position(|binding| {
            binding.target_range.start == start
                || (imported
                    && !declaration
                    && binding.namespace_range.contains(start)
                    && (if first_end < raw.len() {
                        binding.kind == SymbolKind::ClassLike
                    } else {
                        binding.kind == kind
                    })
                    && same_name(binding.kind, &raw[..first_end], &binding.alias)
                    && name
                        .get(..binding.target.len())
                        .is_some_and(|prefix| same_name(binding.kind, prefix, &binding.target))
                    && (name.len() == binding.target.len() || name.get(binding.target.len()) == Some(&b'\\')))
        });
        let alias_range = import
            .filter(|id| builder.imports[*id].target_range.start != start)
            .map(|_| Range::new(start, start + first_end as u32));
        let mut name = name.to_vec();
        let insensitive_end = if kind == SymbolKind::Constant {
            name.iter().rposition(|byte| *byte == b'\\').unwrap_or(0)
        } else {
            name.len()
        };
        name[..insensitive_end].make_ascii_lowercase();
        let key = SymbolKey { kind, name: name.into_boxed_slice(), scope: None, binding: None };
        let symbol = *globals.entry(key.clone()).or_insert_with(|| {
            let id = builder.locals.symbols.len() as u32;
            builder.locals.symbols.push(key);
            id
        });
        let tail = source[start as usize..end as usize].iter().rposition(|byte| *byte == b'\\');
        builder.occurrences.push(Occurrence {
            range: Range::new(start, end),
            selection_range: Range::new(start + tail.map_or(0, |index| index as u32 + 1), end),
            symbol,
            declaration,
            imported,
            import: import.map(|id| id as u32),
            alias_range,
        });
    }
    builder.occurrences.sort_unstable_by_key(|entry| entry.range.start);
    builder.member_selectors.sort_unstable_by_key(|entry| entry.range.start);
    let (callable_references, callable_class_literals) = builder.callables.finish();
    SemanticIndex {
        symbols: builder.locals.symbols.into_boxed_slice(),
        occurrences: builder.occurrences.into_boxed_slice(),
        scopes: builder.locals.scopes.into_boxed_slice(),
        imports: builder.imports.into_boxed_slice(),
        member_selectors: builder.member_selectors.into_boxed_slice(),
        callable_references,
        callable_class_literals,
        runtime_variables: builder.runtime_variables.into_boxed_slice(),
    }
}

impl<'arena> Builder<'arena> {
    fn selector(&mut self, span: Span, receiver: Option<Span>, kind: SelectorKind, dynamic: bool) {
        self.member_selectors.push(MemberSelector {
            range: Range::from(span),
            receiver: receiver.map(Range::from),
            owner: self.classes.last().copied(),
            kind,
            dynamic,
        });
    }

    fn method(&mut self, name: &ClassLikeMemberSelector<'arena>, receiver: Span) {
        self.selector(name.span(), Some(receiver), SelectorKind::Method, !name.is_identifier());
    }

    fn property(&mut self, name: &ClassLikeMemberSelector<'arena>, receiver: Span) {
        self.selector(name.span(), Some(receiver), SelectorKind::Property, !name.is_identifier());
    }

    fn class(&mut self, span: Span, name: Span) {
        self.classes.push(span.start.offset);
        self.classify(name, SymbolKind::ClassLike, true);
    }

    fn import(
        &mut self,
        item: &UseItem<'arena>,
        kind: Option<&UseType<'arena>>,
        namespace: Option<&Identifier<'arena>>,
    ) {
        let kind = match kind {
            Some(UseType::Function(_)) => SymbolKind::Function,
            Some(UseType::Const(_)) => SymbolKind::Constant,
            None => SymbolKind::ClassLike,
        };
        self.classify(item.name.span(), kind, false);
        let absolute = |name: &Identifier<'arena>| name.value().strip_prefix(b"\\").unwrap_or(name.value());
        let mut target = namespace.map_or_else(Vec::new, |name| [absolute(name), b"\\"].concat());
        target.extend_from_slice(absolute(&item.name));
        let alias = item.alias.as_ref();
        self.imports.push(ImportBinding {
            target_range: Range::from(item.name.span()),
            alias_range: alias.map(|alias| Range::from(alias.identifier.span)),
            alias: alias.map_or_else(|| short_name(item.name.value()), |alias| alias.identifier.value).into(),
            kind,
            namespace_range: self.namespace_range.unwrap_or(self.locals.scopes[0].range),
            target: target.into_boxed_slice(),
        });
    }

    fn classify(&mut self, span: Span, kind: SymbolKind, declaration: bool) {
        self.names.insert(span.start.offset, (kind, declaration));
    }

    fn variable(&mut self, name: &'arena [u8], range: Range, selection_range: Range) {
        if crate::variables::is_builtin_variable(name) {
            return;
        }
        let (symbol, declaration) = self.locals.occurrence(name, range.start);
        self.occurrences.push(Occurrence {
            range,
            selection_range,
            symbol,
            declaration,
            imported: false,
            import: None,
            alias_range: None,
        });
    }

    fn runtime(&mut self, span: Span, name: Option<&[u8]>) {
        self.runtime_variables.push(RuntimeVariables {
            range: Range::from(span),
            scope: self.locals.scope(),
            name: name.map(Into::into),
        });
    }

    fn runtime_call(&mut self, call: &FunctionCall<'arena>, name: &[u8]) {
        let name = name.strip_prefix(b"\\").unwrap_or(name);
        if name.eq_ignore_ascii_case(b"extract") || name.eq_ignore_ascii_case(b"get_defined_vars") {
            self.runtime(call.span(), None);
        } else if name.eq_ignore_ascii_case(b"compact") {
            for argument in &call.argument_list.arguments {
                match argument {
                    Argument::Positional(argument) if argument.ellipsis.is_none() => {
                        self.compacted(call.span(), argument.value);
                    }
                    _ => self.runtime(call.span(), None),
                }
            }
        }
    }

    fn compacted(&mut self, call: Span, value: &Expression<'arena>) {
        let elements = match value.unparenthesized() {
            Expression::Literal(Literal::String(string)) => return self.runtime(call, string.value),
            Expression::Array(array) => &array.elements,
            Expression::LegacyArray(array) => &array.elements,
            _ => return self.runtime(call, None),
        };
        for element in elements {
            match element {
                ArrayElement::Value(entry) => self.compacted(call, entry.value),
                ArrayElement::KeyValue(entry) => self.compacted(call, entry.value),
                ArrayElement::Variadic(_) => self.runtime(call, None),
                ArrayElement::Missing(_) => {}
            }
        }
    }

    fn write(&mut self, expression: &Expression<'arena>) {
        let elements = match expression.unparenthesized() {
            Expression::Variable(Variable::Direct(variable)) => {
                self.locals.write(variable.span.start.offset);
                return;
            }
            Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::Reference(_), operand }) => {
                self.write(operand);
                return;
            }
            Expression::Array(array) => &array.elements,
            Expression::List(list) => &list.elements,
            _ => return,
        };
        for element in elements {
            match element {
                ArrayElement::Value(entry) => self.write(entry.value),
                ArrayElement::KeyValue(entry) => self.write(entry.value),
                ArrayElement::Variadic(_) | ArrayElement::Missing(_) => {}
            }
        }
    }
}

struct Collector;

macro_rules! walk {
    ($($method:ident($type:ident) |$node:pat_param, $builder:ident| $body:expr;)*) => {
        $(fn $method(&self, $node: &'ast $type<'arena>, $builder: &mut Builder<'arena>) {
            $body;
        })*
    };
}

impl<'ast, 'arena> Walker<'ast, 'arena, Builder<'arena>> for Collector {
    walk! {
        walk_in_array(Array) |node, b| b.callables.array(&node.elements, b.classes.last().copied());
        walk_in_legacy_array(LegacyArray) |node, b| b.callables.array(&node.elements, b.classes.last().copied());
        walk_in_literal_string(LiteralString) |node, b| b.callables.literal(node, b.classes.last().copied());

        walk_in_function(Function) |node, b| {
            b.classify(node.name.span, SymbolKind::Function, true);
            b.locals.enter(node.span().into(), ScopeKind::Function, false);
        };
        walk_in_method(Method) |node, b| {
            b.locals.enter(node.span().into(), ScopeKind::Method, node.modifiers.contains_static());
        };
        walk_in_closure(Closure) |node, b| {
            b.locals.enter(node.span().into(), ScopeKind::Closure, node.r#static.is_some());
        };
        walk_in_arrow_function(ArrowFunction) |node, b| {
            b.locals.enter(node.span().into(), ScopeKind::ArrowFunction, node.r#static.is_some());
        };
        walk_out_function(Function) |_, b| b.locals.leave();
        walk_out_method(Method) |_, b| b.locals.leave();
        walk_out_closure(Closure) |_, b| b.locals.leave();
        walk_out_arrow_function(ArrowFunction) |_, b| b.locals.leave();
        walk_out_property_hook(PropertyHook) |_, b| b.locals.leave();

        walk_in_function_like_parameter(FunctionLikeParameter) |node, b| {
            b.locals.parameter(&node.variable.name[1..], node.variable.span.start.offset, node.is_promoted_property());
        };
        walk_in_closure_use_clause_variable(ClosureUseClauseVariable) |node, b| {
            b.locals.capture(&node.variable.name[1..]);
        };
        walk_in_eval_construct(EvalConstruct) |node, b| b.runtime(node.span(), None);
        walk_in_assignment(Assignment) |node, b| b.write(node.lhs);
        walk_in_foreach_value_target(ForeachValueTarget) |node, b| b.write(node.value);
        walk_in_foreach_key_value_target(ForeachKeyValueTarget) |node, b| { b.write(node.key); b.write(node.value) };
        walk_in_static_item(StaticItem) |node, b| b.locals.write(node.variable().span.start.offset);
        walk_in_property_item(PropertyItem) |node, b| b.excluded.insert(node.variable().span.start.offset);

        walk_in_class(Class) |node, b| b.class(node.span(), node.name.span);
        walk_in_interface(Interface) |node, b| b.class(node.span(), node.name.span);
        walk_in_trait(Trait) |node, b| b.class(node.span(), node.name.span);
        walk_in_enum(Enum) |node, b| b.class(node.span(), node.name.span);
        walk_in_anonymous_class(AnonymousClass) |node, b| b.classes.push(node.start_offset());
        walk_out_class(Class) |_, b| b.classes.pop();
        walk_out_interface(Interface) |_, b| b.classes.pop();
        walk_out_trait(Trait) |_, b| b.classes.pop();
        walk_out_enum(Enum) |_, b| b.classes.pop();
        walk_out_anonymous_class(AnonymousClass) |_, b| b.classes.pop();
        walk_out_namespace(Namespace) |_, b| b.namespace_range = None;

        walk_in_method_call(MethodCall) |node, b| b.method(&node.method, node.object.span());
        walk_in_null_safe_method_call(NullSafeMethodCall) |node, b| b.method(&node.method, node.object.span());
        walk_in_static_method_call(StaticMethodCall) |node, b| b.method(&node.method, node.class.span());
        walk_in_method_partial_application(MethodPartialApplication) |node, b| {
            b.method(&node.method, node.object.span());
        };
        walk_in_static_method_partial_application(StaticMethodPartialApplication) |node, b| {
            b.method(&node.method, node.class.span());
        };
        walk_in_property_access(PropertyAccess) |node, b| b.property(&node.property, node.object.span());
        walk_in_null_safe_property_access(NullSafePropertyAccess) |node, b| {
            b.property(&node.property, node.object.span());
        };
        walk_in_static_property_access(StaticPropertyAccess) |node, b| {
            let dynamic = !matches!(node.property, Variable::Direct(_));
            b.selector(node.property.span(), Some(node.class.span()), SelectorKind::Property, dynamic);
            b.excluded.insert(node.property.span().start.offset);
        };
        walk_in_class_constant_access(ClassConstantAccess) |node, b| {
            let dynamic = !node.constant.is_identifier();
            b.selector(node.constant.span(), Some(node.class.span()), SelectorKind::Constant, dynamic);
        };
        walk_in_trait_use_precedence_adaptation(TraitUsePrecedenceAdaptation) |node, b| {
            let TraitUseAbsoluteMethodReference { trait_name, method_name, .. } = &node.method_reference;
            b.selector(method_name.span, Some(trait_name.span()), SelectorKind::TraitAdaptation, false);
        };
        walk_in_constant_access(ConstantAccess) |node, b| b.classify(node.name.span(), SymbolKind::Constant, false);
    }

    fn walk_in_property_hook(&self, node: &'ast PropertyHook<'arena>, b: &mut Builder<'arena>) {
        b.locals.enter(node.span().into(), ScopeKind::PropertyHook, false);
        if node.parameter_list.is_none() && node.name.value.eq_ignore_ascii_case(b"set") {
            b.locals.implicit_parameter(b"value");
        }
    }

    fn walk_in_direct_variable(&self, node: &'ast DirectVariable<'arena>, b: &mut Builder<'arena>) {
        if !b.excluded.contains(&node.span.start.offset) {
            let selection = Range::new(node.span.start.offset + 1, node.span.end.offset);
            b.variable(&node.name[1..], node.span.into(), selection);
        }
    }

    fn walk_in_indirect_variable(&self, node: &'ast IndirectVariable<'arena>, b: &mut Builder<'arena>) {
        let span = node.span();
        if b.excluded.contains(&span.start.offset) {
            return;
        }
        let label = match node.expression {
            Expression::ArrayAccess(access) => access.array,
            expression => expression,
        };
        match (label, node.expression) {
            (Expression::Identifier(Identifier::Local(label)), _) => {
                b.variable(label.value, label.span.into(), label.span.into());
            }
            (_, Expression::Literal(Literal::String(string))) => b.runtime(span, string.value),
            _ => b.runtime(span, None),
        }
    }

    fn walk_in_nested_variable(&self, node: &'ast NestedVariable<'arena>, b: &mut Builder<'arena>) {
        let span = node.span();
        if !b.excluded.contains(&span.start.offset) {
            b.runtime(span, None);
        }
    }

    fn walk_in_try_catch_clause(&self, node: &'ast TryCatchClause<'arena>, b: &mut Builder<'arena>) {
        if let Some(variable) = &node.variable {
            b.locals.write(variable.span.start.offset);
        }
    }

    fn walk_in_global(&self, node: &'ast Global<'arena>, b: &mut Builder<'arena>) {
        for variable in &node.variables {
            if let Variable::Direct(variable) = variable {
                b.locals.global(&variable.name[1..]);
            }
        }
    }

    fn walk_in_namespace(&self, node: &'ast Namespace<'arena>, b: &mut Builder<'arena>) {
        b.namespace_range = Some(node.span().into());
        if let Some(name) = &node.name {
            b.classify(name.span(), SymbolKind::Namespace, true);
        }
    }

    fn walk_in_trait_use_alias_adaptation(&self, node: &'ast TraitUseAliasAdaptation<'arena>, b: &mut Builder<'arena>) {
        let (name, receiver) = match &node.method_reference {
            TraitUseMethodReference::Identifier(name) => (name.span, None),
            TraitUseMethodReference::Absolute(reference) => {
                (reference.method_name.span, Some(reference.trait_name.span()))
            }
        };
        b.selector(name, receiver, SelectorKind::TraitAdaptation, false);
        if let Some(alias) = node.alias {
            b.selector(alias.span, receiver, SelectorKind::TraitAlias, false);
        }
    }

    fn walk_in_constant(&self, node: &'ast Constant<'arena>, b: &mut Builder<'arena>) {
        for item in &node.items {
            b.classify(item.name.span, SymbolKind::Constant, true);
        }
    }

    fn walk_in_function_call(&self, node: &'ast FunctionCall<'arena>, b: &mut Builder<'arena>) {
        if let Expression::Identifier(name) = node.function {
            b.classify(name.span(), SymbolKind::Function, false);
            if !name.is_qualified() {
                b.runtime_call(node, name.value());
            }
        }
    }

    fn walk_in_function_partial_application(
        &self,
        node: &'ast FunctionPartialApplication<'arena>,
        b: &mut Builder<'arena>,
    ) {
        if let Expression::Identifier(name) = node.function {
            b.classify(name.span(), SymbolKind::Function, false);
        }
    }

    fn walk_in_use(&self, node: &'ast Use<'arena>, b: &mut Builder<'arena>) {
        let namespace = match &node.items {
            UseItems::TypedList(items) => Some(&items.namespace),
            UseItems::MixedList(items) => Some(&items.namespace),
            UseItems::Sequence(_) | UseItems::TypedSequence(_) => None,
        };
        if let Some(namespace) = namespace {
            b.classify(namespace.span(), SymbolKind::Namespace, false);
        }
        match &node.items {
            UseItems::Sequence(uses) => uses.items.iter().for_each(|item| b.import(item, None, None)),
            UseItems::TypedSequence(uses) => {
                uses.items.iter().for_each(|item| b.import(item, Some(&uses.r#type), None));
            }
            UseItems::TypedList(uses) => {
                uses.items.iter().for_each(|item| b.import(item, Some(&uses.r#type), namespace));
            }
            UseItems::MixedList(uses) => {
                uses.items.iter().for_each(|item| b.import(&item.item, item.r#type.as_ref(), namespace));
            }
        }
    }
}
