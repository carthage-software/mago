use mago_names::ResolvedNames;
use mago_syntax::cst::ExpressionStatement;
use mago_syntax::cst::Statement;
use std::hash::Hasher;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Statement<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            Statement::OpeningTag(tag) => tag.fingerprint_with_hasher(hasher, names, opts),
            Statement::ClosingTag(tag) => tag.fingerprint_with_hasher(hasher, names, opts),
            Statement::Inline(inline) => inline.fingerprint_with_hasher(hasher, names, opts),
            Statement::Namespace(namespace) => namespace.fingerprint_with_hasher(hasher, names, opts),
            Statement::Use(r#use) => r#use.fingerprint_with_hasher(hasher, names, opts),
            Statement::Class(class) => class.fingerprint_with_hasher(hasher, names, opts),
            Statement::Interface(interface) => interface.fingerprint_with_hasher(hasher, names, opts),
            Statement::Trait(r#trait) => r#trait.fingerprint_with_hasher(hasher, names, opts),
            Statement::Enum(r#enum) => r#enum.fingerprint_with_hasher(hasher, names, opts),
            Statement::Block(block) => block.fingerprint_with_hasher(hasher, names, opts),
            Statement::Constant(constant) => constant.fingerprint_with_hasher(hasher, names, opts),
            Statement::Function(function) => function.fingerprint_with_hasher(hasher, names, opts),
            Statement::Declare(declare) => declare.fingerprint_with_hasher(hasher, names, opts),
            Statement::Goto(goto) => goto.fingerprint_with_hasher(hasher, names, opts),
            Statement::Label(label) => label.fingerprint_with_hasher(hasher, names, opts),
            Statement::Try(r#try) => r#try.fingerprint_with_hasher(hasher, names, opts),
            Statement::Foreach(foreach) => foreach.fingerprint_with_hasher(hasher, names, opts),
            Statement::For(r#for) => r#for.fingerprint_with_hasher(hasher, names, opts),
            Statement::While(r#while) => r#while.fingerprint_with_hasher(hasher, names, opts),
            Statement::DoWhile(do_while) => do_while.fingerprint_with_hasher(hasher, names, opts),
            Statement::Continue(r#continue) => r#continue.fingerprint_with_hasher(hasher, names, opts),
            Statement::Break(r#break) => r#break.fingerprint_with_hasher(hasher, names, opts),
            Statement::Switch(switch) => switch.fingerprint_with_hasher(hasher, names, opts),
            Statement::If(r#if) => r#if.fingerprint_with_hasher(hasher, names, opts),
            Statement::Return(r#return) => r#return.fingerprint_with_hasher(hasher, names, opts),
            Statement::Expression(expr_stmt) => expr_stmt.fingerprint_with_hasher(hasher, names, opts),
            Statement::Echo(echo) => echo.fingerprint_with_hasher(hasher, names, opts),
            Statement::EchoTag(echo_tag) => echo_tag.fingerprint_with_hasher(hasher, names, opts),
            Statement::Global(global) => global.fingerprint_with_hasher(hasher, names, opts),
            Statement::Static(r#static) => r#static.fingerprint_with_hasher(hasher, names, opts),
            Statement::HaltCompiler(halt) => halt.fingerprint_with_hasher(hasher, names, opts),
            Statement::Unset(unset) => unset.fingerprint_with_hasher(hasher, names, opts),
            Statement::Noop(_) => {
                // Noop statements do not contribute to the fingerprint
            }
            _ => {
                // Defensive fallback: an unhandled variant still produces a stable hash so the
                // fingerprint stays deterministic if the CST gains a new shape we haven't covered.
                hasher.write(b"__unhandled_statement__");
            }
        }
    }
}

impl Fingerprintable for ExpressionStatement<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        self.expression.fingerprint_with_hasher(hasher, names, opts);
        self.terminator.fingerprint_with_hasher(hasher, names, opts);
    }
}
