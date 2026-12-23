//! Shared variable-usage walker for the `no-redundant-variable`, `no-dead-store`,
//! `no-unused-static`, `no-unused-global`, and `no-unused-closure-capture` rules.

use foldhash::HashMap;
use foldhash::HashSet;

use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::*;
use mago_syntax::walker::MutWalker;

pub trait Recorder<'arena> {
    fn declare_external(&mut self, name: &'arena [u8]);
    fn record_external_rebind(&mut self, name: &'arena [u8], span: Span);
    fn record_write(&mut self, name: &'arena [u8], span: Span);
    fn record_read(&mut self, name: &'arena [u8]);
    fn record_read_then_write(&mut self, name: &'arena [u8], span: Span);
    fn record_call_argument(&mut self, name: &'arena [u8], span: Span);
    fn record_unset(&mut self, name: &'arena [u8]);
    fn enter_arm(&mut self);
    fn exit_arm(&mut self);
    fn bail(&mut self);
    fn record_terminator(&mut self) {}
    fn commit_arm_pending(&mut self) {}
    fn is_bailed(&self) -> bool;
    fn is_seen(&self, name: &[u8]) -> bool;
    fn tracked_names(&self) -> Vec<&'arena [u8]>;

    fn enter_rescan(&mut self) {}
    fn exit_rescan(&mut self) {}

    fn rescans_loops(&self) -> bool {
        false
    }
}

#[derive(Default)]
pub struct RedundantVarInfo {
    pub do_not_flag: bool,
    pub pending_write: Option<Span>,
}

#[derive(Default)]
#[allow(clippy::partial_pub_fields)]
pub struct RedundantRecorder<'arena> {
    pub info: HashMap<&'arena [u8], RedundantVarInfo>,
    pub bailed: bool,
    rescan_depth: u32,
}

impl<'arena> RedundantRecorder<'arena> {
    fn entry(&mut self, name: &'arena [u8]) -> &mut RedundantVarInfo {
        self.info.entry(name).or_default()
    }

    fn in_rescan(&self) -> bool {
        self.rescan_depth > 0
    }
}

impl<'arena> Recorder<'arena> for RedundantRecorder<'arena> {
    fn declare_external(&mut self, name: &'arena [u8]) {
        self.entry(name).do_not_flag = true;
    }

    fn record_external_rebind(&mut self, name: &'arena [u8], _span: Span) {
        self.entry(name).do_not_flag = true;
    }

    fn record_write(&mut self, name: &'arena [u8], span: Span) {
        if self.in_rescan() {
            return;
        }

        self.entry(name).pending_write = Some(span);
    }

    fn record_read(&mut self, name: &'arena [u8]) {
        self.entry(name).pending_write = None;
    }

    fn record_read_then_write(&mut self, name: &'arena [u8], span: Span) {
        if self.in_rescan() {
            self.entry(name).pending_write = None;
            return;
        }

        self.entry(name).pending_write = Some(span);
    }

    fn record_call_argument(&mut self, name: &'arena [u8], span: Span) {
        if self.is_seen(name) {
            self.record_read(name);
        } else {
            self.record_write(name, span);
        }
    }

    fn record_unset(&mut self, name: &'arena [u8]) {
        self.record_read(name);
    }

    fn enter_arm(&mut self) {}

    fn exit_arm(&mut self) {}

    fn bail(&mut self) {
        self.bailed = true;
    }

    fn is_bailed(&self) -> bool {
        self.bailed
    }

    fn is_seen(&self, name: &[u8]) -> bool {
        self.info.contains_key(name)
    }

    fn tracked_names(&self) -> Vec<&'arena [u8]> {
        self.info.keys().copied().collect()
    }

    fn enter_rescan(&mut self) {
        self.rescan_depth += 1;
    }

    fn exit_rescan(&mut self) {
        self.rescan_depth = self.rescan_depth.saturating_sub(1);
    }

    fn rescans_loops(&self) -> bool {
        !self.in_rescan()
    }
}

#[derive(Default)]
pub struct DeadStoreVarInfo {
    pub do_not_flag: bool,
    pub pending: Vec<(Span, Box<[u32]>)>,
    pub dead_stores: Vec<Span>,
}

#[derive(Default)]
#[allow(clippy::partial_pub_fields)]
pub struct DeadStoreRecorder<'arena> {
    pub info: HashMap<&'arena [u8], DeadStoreVarInfo>,
    pub bailed: bool,
    arm_counter: u32,
    arm_stack: Vec<u32>,
}

impl<'arena> DeadStoreRecorder<'arena> {
    fn entry(&mut self, name: &'arena [u8]) -> &mut DeadStoreVarInfo {
        self.info.entry(name).or_default()
    }

    fn current_path(&self) -> Box<[u32]> {
        self.arm_stack.iter().copied().collect()
    }
}

fn write_overwrites(path: &[u32], pending: &[u32]) -> bool {
    pending.starts_with(path)
}

impl<'arena> Recorder<'arena> for DeadStoreRecorder<'arena> {
    fn declare_external(&mut self, name: &'arena [u8]) {
        self.entry(name).do_not_flag = true;
    }

    fn record_external_rebind(&mut self, name: &'arena [u8], span: Span) {
        self.record_write(name, span);
        let info = self.entry(name);
        info.do_not_flag = true;
        info.pending.clear();
    }

    fn record_write(&mut self, name: &'arena [u8], span: Span) {
        let path = self.current_path();
        let info = self.entry(name);
        let flag = !info.do_not_flag;

        let mut index = 0;
        while index < info.pending.len() {
            if write_overwrites(&path, &info.pending[index].1) {
                let (dead_span, _) = info.pending.swap_remove(index);
                if flag {
                    info.dead_stores.push(dead_span);
                }
            } else {
                index += 1;
            }
        }

        info.pending.push((span, path));
    }

    fn record_read(&mut self, name: &'arena [u8]) {
        self.entry(name).pending.clear();
    }

    fn record_read_then_write(&mut self, name: &'arena [u8], span: Span) {
        let path = self.current_path();
        let info = self.entry(name);

        info.pending.clear();
        info.pending.push((span, path));
    }

    fn record_call_argument(&mut self, name: &'arena [u8], span: Span) {
        if self.is_seen(name) {
            self.record_read(name);
        } else {
            self.record_write(name, span);
        }
    }

    fn record_unset(&mut self, name: &'arena [u8]) {
        self.record_read(name);
    }

    fn record_terminator(&mut self) {
        let path = self.current_path();
        for info in self.info.values_mut() {
            info.pending.retain(|(_, p)| !p.starts_with(&path));
        }
    }

    fn commit_arm_pending(&mut self) {
        let path = self.current_path();
        for info in self.info.values_mut() {
            info.pending.retain(|(_, p)| !p.starts_with(&path));
        }
    }

    fn enter_arm(&mut self) {
        self.arm_counter += 1;
        self.arm_stack.push(self.arm_counter);
    }

    fn exit_arm(&mut self) {
        self.arm_stack.pop();
    }

    fn bail(&mut self) {
        self.bailed = true;
    }

    fn is_bailed(&self) -> bool {
        self.bailed
    }

    fn is_seen(&self, name: &[u8]) -> bool {
        self.info.contains_key(name)
    }

    fn tracked_names(&self) -> Vec<&'arena [u8]> {
        self.info.keys().copied().collect()
    }
}

/// Collects every direct variable name referenced (read, written, unset, passed
/// as a call argument, captured by a nested closure, etc.) within a body.
///
/// Unlike [`RedundantRecorder`] / [`DeadStoreRecorder`], this collector ignores
/// `declare_external`. That makes `static $x;`, `global $x;`, parameters, and
/// closure `use ($x)` captures invisible from the collector's point of view —
/// only *other* references to those names show up in [`UsageCollector::referenced`].
///
/// The collector also bails (sets `bailed = true`) when the body contains
/// variable variables (`$$x`, `${expr}`) or calls `extract()`, since those
/// introduce names the linter cannot resolve.
///
/// Populate `interest` before walking with the names the caller cares about;
/// `compact('foo')` matches against this set so any match resolves to a read
/// without the collector having to fabricate `&'arena` strings on the fly.
#[derive(Default)]
pub struct UsageCollector<'arena> {
    pub interest: HashSet<&'arena [u8]>,
    pub referenced: HashSet<&'arena [u8]>,
    pub bailed: bool,
}

impl<'arena> Recorder<'arena> for UsageCollector<'arena> {
    fn declare_external(&mut self, _name: &'arena [u8]) {}

    fn record_external_rebind(&mut self, _name: &'arena [u8], _span: Span) {}

    fn record_write(&mut self, name: &'arena [u8], _span: Span) {
        self.referenced.insert(name);
    }

    fn record_read(&mut self, name: &'arena [u8]) {
        self.referenced.insert(name);
    }

    fn record_read_then_write(&mut self, name: &'arena [u8], _span: Span) {
        self.referenced.insert(name);
    }

    fn record_call_argument(&mut self, name: &'arena [u8], _span: Span) {
        self.referenced.insert(name);
    }

    fn record_unset(&mut self, name: &'arena [u8]) {
        self.referenced.insert(name);
    }

    fn enter_arm(&mut self) {}

    fn exit_arm(&mut self) {}

    fn bail(&mut self) {
        self.bailed = true;
    }

    fn is_bailed(&self) -> bool {
        self.bailed
    }

    fn is_seen(&self, name: &[u8]) -> bool {
        self.interest.contains(name) || self.referenced.contains(name)
    }

    fn tracked_names(&self) -> Vec<&'arena [u8]> {
        self.interest.iter().copied().collect()
    }
}

pub fn analyze<'arena, R>(
    parameter_list: &FunctionLikeParameterList<'arena>,
    body: &Block<'arena>,
    use_clause: Option<&ClosureUseClause<'arena>>,
    binds_this: bool,
) -> R
where
    R: Recorder<'arena> + Default + Sync + Send,
{
    let mut walker: UsageWalker<'arena, R> =
        UsageWalker { rec: R::default(), ctx: ExprCtx::Read, excluded: Vec::new() };

    for param in parameter_list.parameters.iter() {
        walker.rec.declare_external(param.variable.name);
    }

    if let Some(use_clause) = use_clause {
        for cap in use_clause.variables.iter() {
            walker.rec.declare_external(cap.variable.name);
        }
    }

    if binds_this {
        walker.rec.declare_external(b"$this");
    }

    walker.walk_block(body, &mut ());
    walker.rec
}

/// Walks `body` with a [`UsageCollector`] pre-loaded with `interest` names so
/// that `compact('name')` resolves to a read of `$name` for any name in the set.
///
/// Returns the collector after the walk; callers should check `bailed` first
/// before consulting `referenced`.
pub fn collect_used_names<'arena>(body: &Block<'arena>, interest: HashSet<&'arena [u8]>) -> UsageCollector<'arena> {
    let collector = UsageCollector { interest, referenced: HashSet::default(), bailed: false };
    let mut walker: UsageWalker<'arena, UsageCollector<'arena>> =
        UsageWalker { rec: collector, ctx: ExprCtx::Read, excluded: Vec::new() };
    walker.walk_block(body, &mut ());
    walker.rec
}

pub struct FunctionLikeParts<'ast, 'arena> {
    pub parameter_list: &'ast FunctionLikeParameterList<'arena>,
    pub body: &'ast Block<'arena>,
    pub use_clause: Option<&'ast ClosureUseClause<'arena>>,
    pub binds_this: bool,
}

pub fn function_like_parts<'ast, 'arena>(node: Node<'ast, 'arena>) -> Option<FunctionLikeParts<'ast, 'arena>> {
    match node {
        Node::Function(f) => Some(FunctionLikeParts {
            parameter_list: &f.parameter_list,
            body: &f.body,
            use_clause: None,
            binds_this: false,
        }),
        Node::Method(m) => match &m.body {
            MethodBody::Concrete(b) => Some(FunctionLikeParts {
                parameter_list: &m.parameter_list,
                body: b,
                use_clause: None,
                binds_this: !m.is_static(),
            }),
            MethodBody::Abstract(_) => None,
        },
        Node::Closure(c) => Some(FunctionLikeParts {
            parameter_list: &c.parameter_list,
            body: &c.body,
            use_clause: c.use_clause.as_ref(),
            binds_this: c.r#static.is_none(),
        }),
        _ => None,
    }
}

pub fn is_silenced_name(name: &[u8]) -> bool {
    let bare = name.trim_prefix(b"$");
    bare.starts_with(b"_")
}

#[derive(Clone, Copy, PartialEq)]
enum ExprCtx {
    Read,
    Write,
}

struct UsageWalker<'arena, R: Recorder<'arena>> {
    rec: R,
    ctx: ExprCtx,
    excluded: Vec<&'arena [u8]>,
}

impl<'arena, R: Recorder<'arena>> UsageWalker<'arena, R> {
    fn with_ctx<F>(&mut self, ctx: ExprCtx, f: F)
    where
        F: FnOnce(&mut Self),
    {
        let saved = self.ctx;
        self.ctx = ctx;
        f(self);
        self.ctx = saved;
    }

    fn walk_compact_names<'ast>(&mut self, value: &'ast Expression<'arena>, ctx: &mut ())
    where
        R: Sync + Send,
    {
        let elements = match value {
            Expression::Literal(Literal::String(lit)) => {
                for key in self.rec.tracked_names() {
                    if key.strip_prefix(b"$").is_some_and(|name| lit.value == Some(name)) {
                        self.rec.record_read(key);
                    }
                }

                return;
            }
            Expression::Array(array) => &array.elements,
            Expression::LegacyArray(array) => &array.elements,
            _ => {
                self.walk_expression(value, ctx);
                for key in self.rec.tracked_names() {
                    self.rec.record_read(key);
                }

                return;
            }
        };

        for element in elements.iter() {
            match element {
                ArrayElement::KeyValue(element) => {
                    self.walk_expression(element.key, ctx);
                    self.walk_compact_names(element.value, ctx);
                }
                ArrayElement::Value(element) => self.walk_compact_names(element.value, ctx),
                ArrayElement::Variadic(element) => self.walk_compact_names(element.value, ctx),
                ArrayElement::Missing(_) => {}
            }
        }
    }

    fn walk_call_argument_value<'ast>(&mut self, value: &'ast Expression<'arena>, ctx: &mut ())
    where
        R: Sync + Send,
    {
        if let Expression::Variable(Variable::Direct(d)) = value
            && !self.excluded.contains(&d.name)
        {
            self.rec.record_call_argument(d.name, d.span);
        } else {
            self.walk_expression(value, ctx);
        }
    }

    fn walk_write_target<'ast>(&mut self, target: &'ast Expression<'arena>, ctx: &mut ())
    where
        R: Sync + Send,
    {
        let elements = match target {
            Expression::List(list) => &list.elements,
            Expression::Array(array) => &array.elements,
            Expression::LegacyArray(array) => &array.elements,
            Expression::Variable(_) => return self.with_ctx(ExprCtx::Write, |w| w.walk_expression(target, ctx)),
            _ => return self.with_ctx(ExprCtx::Read, |w| w.walk_expression(target, ctx)),
        };

        for element in elements.iter() {
            match element {
                ArrayElement::KeyValue(element) => {
                    self.with_ctx(ExprCtx::Read, |w| w.walk_expression(element.key, ctx));
                    self.walk_write_target(element.value, ctx);
                }
                ArrayElement::Value(element) => self.walk_write_target(element.value, ctx),
                _ => self.with_ctx(ExprCtx::Read, |w| w.walk_array_element(element, ctx)),
            }
        }
    }
}

impl<'ast, 'arena, R: Recorder<'arena> + Sync + Send> MutWalker<'ast, 'arena, ()> for UsageWalker<'arena, R> {
    fn walk_in_direct_variable(&mut self, d: &'ast DirectVariable<'arena>, _: &mut ()) {
        if self.excluded.contains(&d.name) {
            return;
        }

        match self.ctx {
            ExprCtx::Read => self.rec.record_read(d.name),
            ExprCtx::Write => self.rec.record_write(d.name, d.span),
        }
    }

    fn walk_in_indirect_variable(&mut self, _: &'ast IndirectVariable<'arena>, _: &mut ()) {
        self.rec.bail();
    }

    fn walk_in_nested_variable(&mut self, _: &'ast NestedVariable<'arena>, _: &mut ()) {
        self.rec.bail();
    }

    fn walk_assignment(&mut self, a: &'ast Assignment<'arena>, ctx: &mut ()) {
        if self.rec.is_bailed() {
            return;
        }

        self.with_ctx(ExprCtx::Read, |w| w.walk_expression(a.rhs, ctx));

        let is_simple = a.operator.is_assign();
        match a.lhs {
            Expression::Variable(Variable::Direct(d)) if !self.excluded.contains(&d.name) => {
                if is_simple {
                    self.rec.record_write(d.name, d.span);
                } else {
                    self.rec.record_read_then_write(d.name, d.span);
                }

                if let Expression::UnaryPrefix(u) = a.rhs
                    && u.operator.is_reference()
                {
                    self.rec.declare_external(d.name);
                }
            }
            Expression::Variable(Variable::Indirect(_) | Variable::Nested(_)) => {
                self.rec.bail();
            }
            Expression::List(_) | Expression::Array(_) | Expression::LegacyArray(_) => {
                self.walk_write_target(a.lhs, ctx);
            }
            _ => self.with_ctx(ExprCtx::Read, |w| w.walk_expression(a.lhs, ctx)),
        }
    }

    fn walk_unary_prefix(&mut self, u: &'ast UnaryPrefix<'arena>, ctx: &mut ()) {
        use UnaryPrefixOperator::PreDecrement;
        use UnaryPrefixOperator::PreIncrement;
        if self.rec.is_bailed() {
            return;
        }

        let is_inc_dec = matches!(u.operator, PreIncrement(_) | PreDecrement(_));
        match (is_inc_dec, u.operand) {
            (true, Expression::Variable(Variable::Direct(d))) if !self.excluded.contains(&d.name) => {
                self.rec.record_read_then_write(d.name, d.span);
            }
            (true, Expression::Variable(Variable::Indirect(_) | Variable::Nested(_))) => {
                self.rec.bail();
            }
            _ => {
                if u.operator.is_reference()
                    && let Expression::Variable(Variable::Direct(d)) = u.operand
                    && !self.excluded.contains(&d.name)
                {
                    self.rec.declare_external(d.name);
                }

                self.with_ctx(ExprCtx::Read, |w| w.walk_expression(u.operand, ctx));
            }
        }
    }

    fn walk_unary_postfix(&mut self, u: &'ast UnaryPostfix<'arena>, ctx: &mut ()) {
        use UnaryPostfixOperator::PostDecrement;
        use UnaryPostfixOperator::PostIncrement;
        if self.rec.is_bailed() {
            return;
        }

        let is_inc_dec = matches!(u.operator, PostIncrement(_) | PostDecrement(_));
        match (is_inc_dec, u.operand) {
            (true, Expression::Variable(Variable::Direct(d))) if !self.excluded.contains(&d.name) => {
                self.rec.record_read_then_write(d.name, d.span);
            }
            (true, Expression::Variable(Variable::Indirect(_) | Variable::Nested(_))) => {
                self.rec.bail();
            }
            _ => self.with_ctx(ExprCtx::Read, |w| w.walk_expression(u.operand, ctx)),
        }
    }

    fn walk_foreach(&mut self, fe: &'ast Foreach<'arena>, ctx: &mut ()) {
        if self.rec.is_bailed() {
            return;
        }

        self.with_ctx(ExprCtx::Read, |w| w.walk_expression(fe.expression, ctx));

        match &fe.target {
            ForeachTarget::Value(v) => {
                if let Expression::Variable(Variable::Direct(d)) = v.value
                    && !self.excluded.contains(&d.name)
                {
                    self.rec.record_read(d.name);
                }
            }
            ForeachTarget::KeyValue(kv) => {
                if let Expression::Variable(Variable::Direct(d)) = kv.key
                    && !self.excluded.contains(&d.name)
                {
                    self.rec.record_read(d.name);
                }

                if let Expression::Variable(Variable::Direct(d)) = kv.value
                    && !self.excluded.contains(&d.name)
                {
                    self.rec.record_read(d.name);
                }
            }
        }

        match &fe.target {
            ForeachTarget::Value(v) => self.walk_write_target(v.value, ctx),
            ForeachTarget::KeyValue(kv) => {
                self.walk_write_target(kv.key, ctx);
                self.walk_write_target(kv.value, ctx);
            }
        }

        self.rec.enter_arm();
        let mut walk_body = |w: &mut Self| match &fe.body {
            ForeachBody::Statement(s) => w.walk_statement(s, ctx),
            ForeachBody::ColonDelimited(b) => {
                for s in b.statements.iter() {
                    w.walk_statement(s, ctx);
                }
            }
        };

        walk_body(self);

        if self.rec.rescans_loops() {
            self.rec.enter_rescan();
            walk_body(self);
            self.rec.exit_rescan();
        }

        self.rec.commit_arm_pending();
        self.rec.exit_arm();
    }

    fn walk_binary(&mut self, binary: &'ast Binary<'arena>, ctx: &mut ()) {
        let mut spine = vec![binary];
        let mut current = binary.lhs;
        while let Expression::Binary(inner) = current {
            spine.push(inner);
            current = inner.lhs;
        }

        self.walk_expression(current, ctx);
        for binary in spine.into_iter().rev() {
            let short_circuits = matches!(
                binary.operator,
                BinaryOperator::And(_)
                    | BinaryOperator::Or(_)
                    | BinaryOperator::LowAnd(_)
                    | BinaryOperator::LowOr(_)
                    | BinaryOperator::NullCoalesce(_)
            );

            if short_circuits {
                self.rec.enter_arm();
            }

            self.walk_expression(binary.rhs, ctx);
            if short_circuits {
                self.rec.exit_arm();
            }
        }
    }

    fn walk_conditional(&mut self, conditional: &'ast Conditional<'arena>, ctx: &mut ()) {
        self.walk_expression(conditional.condition, ctx);
        if let Some(then) = conditional.then {
            self.rec.enter_arm();
            self.walk_expression(then, ctx);
            self.rec.exit_arm();
        }

        self.rec.enter_arm();
        self.walk_expression(conditional.r#else, ctx);
        self.rec.exit_arm();
    }

    fn walk_if(&mut self, if_stmt: &'ast If<'arena>, ctx: &mut ()) {
        if self.rec.is_bailed() {
            return;
        }

        self.walk_expression(if_stmt.condition, ctx);
        match &if_stmt.body {
            IfBody::Statement(body) => {
                self.rec.enter_arm();
                self.walk_statement(body.statement, ctx);
                self.rec.exit_arm();
                for elseif in body.else_if_clauses.iter() {
                    self.walk_expression(elseif.condition, ctx);
                    self.rec.enter_arm();
                    self.walk_statement(elseif.statement, ctx);
                    self.rec.exit_arm();
                }

                if let Some(else_clause) = &body.else_clause {
                    self.rec.enter_arm();
                    self.walk_statement(else_clause.statement, ctx);
                    self.rec.exit_arm();
                }
            }
            IfBody::ColonDelimited(body) => {
                self.rec.enter_arm();
                for s in body.statements.iter() {
                    self.walk_statement(s, ctx);
                }

                self.rec.exit_arm();
                for elseif in body.else_if_clauses.iter() {
                    self.walk_expression(elseif.condition, ctx);
                    self.rec.enter_arm();
                    for s in elseif.statements.iter() {
                        self.walk_statement(s, ctx);
                    }
                    self.rec.exit_arm();
                }

                if let Some(else_clause) = &body.else_clause {
                    self.rec.enter_arm();
                    for s in else_clause.statements.iter() {
                        self.walk_statement(s, ctx);
                    }
                    self.rec.exit_arm();
                }
            }
        }
    }

    fn walk_while(&mut self, w: &'ast While<'arena>, ctx: &mut ()) {
        self.walk_expression(w.condition, ctx);
        self.rec.enter_arm();

        match &w.body {
            WhileBody::Statement(s) => self.walk_statement(s, ctx),
            WhileBody::ColonDelimited(b) => {
                for s in b.statements.iter() {
                    self.walk_statement(s, ctx);
                }
            }
        }

        if self.rec.rescans_loops() {
            self.rec.enter_rescan();
            self.walk_expression(w.condition, ctx);
            match &w.body {
                WhileBody::Statement(s) => self.walk_statement(s, ctx),
                WhileBody::ColonDelimited(b) => {
                    for s in b.statements.iter() {
                        self.walk_statement(s, ctx);
                    }
                }
            }
            self.rec.exit_rescan();
        }

        self.rec.commit_arm_pending();
        self.rec.exit_arm();
    }

    fn walk_do_while(&mut self, d: &'ast DoWhile<'arena>, ctx: &mut ()) {
        self.rec.enter_arm();
        self.walk_statement(d.statement, ctx);

        if self.rec.rescans_loops() {
            self.rec.enter_rescan();
            self.walk_statement(d.statement, ctx);
            self.rec.exit_rescan();
        }

        self.rec.commit_arm_pending();
        self.rec.exit_arm();
        self.walk_expression(d.condition, ctx);
    }

    fn walk_for(&mut self, f: &'ast For<'arena>, ctx: &mut ()) {
        for e in f.initializations.iter() {
            self.walk_expression(e, ctx);
        }

        for e in f.conditions.iter() {
            self.walk_expression(e, ctx);
        }

        self.rec.enter_arm();

        for e in f.increments.iter() {
            self.walk_expression(e, ctx);
        }

        match &f.body {
            ForBody::Statement(s) => self.walk_statement(s, ctx),
            ForBody::ColonDelimited(b) => {
                for s in b.statements.iter() {
                    self.walk_statement(s, ctx);
                }
            }
        }

        if self.rec.rescans_loops() {
            self.rec.enter_rescan();
            for e in f.conditions.iter() {
                self.walk_expression(e, ctx);
            }

            for e in f.increments.iter() {
                self.walk_expression(e, ctx);
            }

            match &f.body {
                ForBody::Statement(s) => self.walk_statement(s, ctx),
                ForBody::ColonDelimited(b) => {
                    for s in b.statements.iter() {
                        self.walk_statement(s, ctx);
                    }
                }
            }
            self.rec.exit_rescan();
        }

        self.rec.commit_arm_pending();
        self.rec.exit_arm();
    }

    fn walk_try(&mut self, tr: &'ast Try<'arena>, ctx: &mut ()) {
        self.rec.enter_arm();
        for statement in tr.block.statements.iter() {
            self.rec.enter_arm();
            self.walk_statement(statement, ctx);
            self.rec.exit_arm();
        }

        self.rec.exit_arm();
        for catch in tr.catch_clauses.iter() {
            self.rec.enter_arm();
            if let Some(var) = &catch.variable {
                self.rec.record_write(var.name, var.span);
            }

            self.walk_block(&catch.block, ctx);
            self.rec.exit_arm();
        }

        if let Some(finally) = &tr.finally_clause {
            self.rec.enter_arm();
            self.walk_block(&finally.block, ctx);
            self.rec.exit_arm();
        }
    }

    fn walk_switch(&mut self, sw: &'ast Switch<'arena>, ctx: &mut ()) {
        self.walk_expression(sw.expression, ctx);
        for case in sw.body.cases() {
            self.rec.enter_arm();
            if let Some(cond) = case.expression() {
                self.walk_expression(cond, ctx);
            }

            for s in case.statements() {
                self.walk_statement(s, ctx);
            }

            self.rec.exit_arm();
        }
    }

    fn walk_match(&mut self, m: &'ast Match<'arena>, ctx: &mut ()) {
        self.walk_expression(m.expression, ctx);
        for arm in m.arms.iter() {
            self.rec.enter_arm();
            match arm {
                MatchArm::Expression(ea) => {
                    for cond in ea.conditions.iter() {
                        self.walk_expression(cond, ctx);
                    }
                    self.walk_expression(ea.expression, ctx);
                }
                MatchArm::Default(da) => {
                    self.walk_expression(da.expression, ctx);
                }
            }

            self.rec.exit_arm();
        }
    }

    fn walk_break(&mut self, b: &'ast Break<'arena>, ctx: &mut ()) {
        if self.rec.is_bailed() {
            return;
        }

        if let Some(level) = &b.level {
            self.with_ctx(ExprCtx::Read, |w| w.walk_expression(level, ctx));
        }

        self.rec.record_terminator();
    }

    fn walk_continue(&mut self, c: &'ast Continue<'arena>, ctx: &mut ()) {
        if self.rec.is_bailed() {
            return;
        }

        if let Some(level) = &c.level {
            self.with_ctx(ExprCtx::Read, |w| w.walk_expression(level, ctx));
        }

        self.rec.record_terminator();
    }

    fn walk_return(&mut self, r: &'ast Return<'arena>, ctx: &mut ()) {
        if self.rec.is_bailed() {
            return;
        }

        if let Some(value) = &r.value {
            self.with_ctx(ExprCtx::Read, |w| w.walk_expression(value, ctx));
        }

        self.rec.record_terminator();
    }

    fn walk_throw(&mut self, t: &'ast Throw<'arena>, ctx: &mut ()) {
        if self.rec.is_bailed() {
            return;
        }

        self.with_ctx(ExprCtx::Read, |w| w.walk_expression(t.exception, ctx));
        self.rec.record_terminator();
    }

    fn walk_unset(&mut self, u: &'ast Unset<'arena>, ctx: &mut ()) {
        for v in u.values.iter() {
            if let Expression::Variable(Variable::Direct(d)) = v {
                self.rec.record_unset(d.name);
            } else {
                self.walk_expression(v, ctx);
            }
        }
    }

    fn walk_global(&mut self, g: &'ast Global<'arena>, _: &mut ()) {
        for v in g.variables.iter() {
            if let Variable::Direct(d) = v {
                self.rec.record_external_rebind(d.name, d.span);
            } else {
                self.rec.bail();
                return;
            }
        }
    }

    fn walk_static(&mut self, s: &'ast Static<'arena>, ctx: &mut ()) {
        for item in s.items.iter() {
            let variable = item.variable();
            self.rec.record_external_rebind(variable.name, variable.span);
            if let StaticItem::Concrete(c) = item {
                self.walk_expression(c.value, ctx);
            }
        }
    }

    fn walk_argument_list(&mut self, args: &'ast ArgumentList<'arena>, ctx: &mut ()) {
        for arg in args.arguments.iter() {
            let value = match arg {
                Argument::Positional(p) => p.value,
                Argument::Named(n) => n.value,
            };

            self.walk_call_argument_value(value, ctx);
        }
    }

    // An included file or eval'd code may read any variable in scope.
    fn walk_in_include_construct(&mut self, _: &'ast IncludeConstruct<'arena>, _: &mut ()) {
        self.rec.bail();
    }

    fn walk_in_include_once_construct(&mut self, _: &'ast IncludeOnceConstruct<'arena>, _: &mut ()) {
        self.rec.bail();
    }

    fn walk_in_require_construct(&mut self, _: &'ast RequireConstruct<'arena>, _: &mut ()) {
        self.rec.bail();
    }

    fn walk_in_require_once_construct(&mut self, _: &'ast RequireOnceConstruct<'arena>, _: &mut ()) {
        self.rec.bail();
    }

    fn walk_in_eval_construct(&mut self, _: &'ast EvalConstruct<'arena>, _: &mut ()) {
        self.rec.bail();
    }

    fn walk_function_call(&mut self, fc: &'ast FunctionCall<'arena>, ctx: &mut ()) {
        if let Some(name) = simple_function_name(fc.function) {
            if name.eq_ignore_ascii_case(b"extract") || name.eq_ignore_ascii_case(b"get_defined_vars") {
                self.rec.bail();
                return;
            }

            if name.eq_ignore_ascii_case(b"compact") {
                for arg in fc.argument_list.arguments.iter() {
                    let value = match arg {
                        Argument::Positional(p) => p.value,
                        Argument::Named(n) => n.value,
                    };

                    self.walk_compact_names(value, ctx);
                }

                return;
            }
        }

        self.walk_expression(fc.function, ctx);
        self.walk_argument_list(&fc.argument_list, ctx);
    }

    fn walk_closure(&mut self, c: &'ast Closure<'arena>, _: &mut ()) {
        if let Some(use_clause) = &c.use_clause {
            for cap in use_clause.variables.iter() {
                self.rec.record_read(cap.variable.name);

                // A closure that captures by reference may read the variable after any later write.
                if cap.ampersand.is_some() {
                    self.rec.record_external_rebind(cap.variable.name, cap.span());
                }
            }
        }
    }

    fn walk_arrow_function(&mut self, a: &'ast ArrowFunction<'arena>, ctx: &mut ()) {
        let added = a.parameter_list.parameters.iter().map(|p| p.variable.name).collect::<Vec<_>>();
        let saved_len = self.excluded.len();
        self.excluded.extend(added);
        self.walk_expression(a.expression, ctx);
        self.excluded.truncate(saved_len);
    }

    fn walk_anonymous_class(&mut self, anonymous_class: &'ast AnonymousClass<'arena>, ctx: &mut ()) {
        let Some(argument_list) = &anonymous_class.argument_list else {
            return;
        };

        for argument in argument_list.arguments.iter() {
            let value = match argument {
                PartialArgument::Positional(positional) => positional.value,
                PartialArgument::Named(named) => named.value,
                PartialArgument::NamedPlaceholder(_)
                | PartialArgument::Placeholder(_)
                | PartialArgument::VariadicPlaceholder(_) => continue,
            };

            self.walk_call_argument_value(value, ctx);
        }
    }

    fn walk_function(&mut self, _: &'ast Function<'arena>, _: &mut ()) {}
    fn walk_method(&mut self, _: &'ast Method<'arena>, _: &mut ()) {}
    fn walk_class(&mut self, _: &'ast Class<'arena>, _: &mut ()) {}
    fn walk_interface(&mut self, _: &'ast Interface<'arena>, _: &mut ()) {}
    fn walk_trait(&mut self, _: &'ast Trait<'arena>, _: &mut ()) {}
    fn walk_enum(&mut self, _: &'ast Enum<'arena>, _: &mut ()) {}
}

fn simple_function_name<'arena>(expr: &Expression<'arena>) -> Option<&'arena [u8]> {
    if let Expression::Identifier(Identifier::Local(local)) = expr { Some(local.value) } else { None }
}
