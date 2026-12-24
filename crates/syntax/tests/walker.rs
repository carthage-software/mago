#![allow(clippy::expect_used)]

use std::borrow::Cow;
use std::thread;

use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_span::HasSpan;

use mago_syntax::cst::*;
use mago_syntax::parser::parse_file;
use mago_syntax::walker::MutWalker;
use mago_syntax::walker::Walker;
use mago_syntax::walker::walk_program;
use mago_syntax::walker::walk_program_mut;

/// Records every in/out hook relevant to operator and member chains.
///
/// With `recursive` set, the five chain nodes are walked with the original recursive bodies, giving
/// a reference sequence to compare the default (iterative) walk against.
struct Recorder {
    recursive: bool,
}

macro_rules! record {
    ($($in:ident, $out:ident, $ty:ident, $tag:literal;)*) => {
        $(
            fn $in(&self, node: &'ast $ty<'arena>, log: &mut Vec<String>) {
                log.push(format!("in {} {}", $tag, node.span().start.offset));
            }
            fn $out(&self, node: &'ast $ty<'arena>, log: &mut Vec<String>) {
                log.push(format!("out {} {}", $tag, node.span().end.offset));
            }
        )*
    };
}

impl<'ast, 'arena> Walker<'ast, 'arena, Vec<String>> for Recorder {
    record! {
        walk_in_expression, walk_out_expression, Expression, "expression";
        walk_in_binary, walk_out_binary, Binary, "binary";
        walk_in_call, walk_out_call, Call, "call";
        walk_in_method_call, walk_out_method_call, MethodCall, "method_call";
        walk_in_null_safe_method_call, walk_out_null_safe_method_call, NullSafeMethodCall, "null_safe_method_call";
        walk_in_access, walk_out_access, Access, "access";
        walk_in_property_access, walk_out_property_access, PropertyAccess, "property_access";
        walk_in_null_safe_property_access, walk_out_null_safe_property_access, NullSafePropertyAccess, "null_safe_property_access";
        walk_in_class_like_member_selector, walk_out_class_like_member_selector, ClassLikeMemberSelector, "selector";
        walk_in_argument_list, walk_out_argument_list, ArgumentList, "arguments";
        walk_in_variable, walk_out_variable, Variable, "variable";
    }

    fn walk_binary(&self, binary: &'ast Binary<'arena>, log: &mut Vec<String>) {
        if !self.recursive {
            return mago_syntax::walker::walk_binary(self, binary, log);
        }

        self.walk_in_binary(binary, log);
        self.walk_expression(binary.lhs, log);
        self.walk_binary_operator(&binary.operator, log);
        self.walk_expression(binary.rhs, log);
        self.walk_out_binary(binary, log);
    }

    fn walk_method_call(&self, call: &'ast MethodCall<'arena>, log: &mut Vec<String>) {
        if !self.recursive {
            return mago_syntax::walker::walk_method_call(self, call, log);
        }

        self.walk_in_method_call(call, log);
        self.walk_expression(call.object, log);
        self.walk_class_like_member_selector(&call.method, log);
        self.walk_argument_list(&call.argument_list, log);
        self.walk_out_method_call(call, log);
    }

    fn walk_null_safe_method_call(&self, call: &'ast NullSafeMethodCall<'arena>, log: &mut Vec<String>) {
        if !self.recursive {
            return mago_syntax::walker::walk_null_safe_method_call(self, call, log);
        }

        self.walk_in_null_safe_method_call(call, log);
        self.walk_expression(call.object, log);
        self.walk_class_like_member_selector(&call.method, log);
        self.walk_argument_list(&call.argument_list, log);
        self.walk_out_null_safe_method_call(call, log);
    }

    fn walk_property_access(&self, access: &'ast PropertyAccess<'arena>, log: &mut Vec<String>) {
        if !self.recursive {
            return mago_syntax::walker::walk_property_access(self, access, log);
        }

        self.walk_in_property_access(access, log);
        self.walk_expression(access.object, log);
        self.walk_class_like_member_selector(&access.property, log);
        self.walk_out_property_access(access, log);
    }

    fn walk_null_safe_property_access(&self, access: &'ast NullSafePropertyAccess<'arena>, log: &mut Vec<String>) {
        if !self.recursive {
            return mago_syntax::walker::walk_null_safe_property_access(self, access, log);
        }

        self.walk_in_null_safe_property_access(access, log);
        self.walk_expression(access.object, log);
        self.walk_class_like_member_selector(&access.property, log);
        self.walk_out_null_safe_property_access(access, log);
    }
}

fn with_program<R>(code: &str, f: impl FnOnce(&Program<'_>) -> R) -> R {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"test.php"), Cow::Owned(code.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(program.errors.is_empty(), "failed to parse: {:?}", program.errors);

    f(program)
}

#[test]
fn chain_hooks_match_recursive_walk() {
    let cases = [
        "<?php $a + $b;",
        "<?php $a . $b . $c . $d;",
        "<?php $a + $b * $c - $d / $e;",
        "<?php ($a . $b) . ($c . $d) . $e;",
        "<?php $a->b();",
        "<?php $a->b($x)->c($y + $z)->d();",
        "<?php $a?->b()?->c($x)?->d;",
        "<?php $a->b->c->d;",
        "<?php $a?->b?->c;",
        "<?php $a->b()?->c->d?->e($f->g()->h)->i;",
        "<?php $a->{$b . $c}()->$d->e;",
        "<?php $q->select('a' . 'b' . 'c')->from($t->name)->where($x === $y && $y !== $z)->get() . $s;",
        "<?php A::b()->c()->d;",
        "<?php foo()->bar()->baz;",
        "<?php $a::$b->c()->d;",
    ];

    for code in cases {
        with_program(code, |program| {
            let mut expected = Vec::new();
            Recorder { recursive: true }.walk_program(program, &mut expected);

            let mut actual = Vec::new();
            Recorder { recursive: false }.walk_program(program, &mut actual);
            assert_eq!(actual, expected, "trait walk differs for {code}");

            let mut standalone = Vec::new();
            walk_program(&Recorder { recursive: false }, program, &mut standalone);
            assert_eq!(standalone, expected, "standalone walk differs for {code}");
        });
    }
}

struct Counter;

impl MutWalker<'_, '_, ()> for Counter {}

struct Noop;

impl Walker<'_, '_, ()> for Noop {}

/// Walks `code` on a thread with an 8 MiB stack through both walker flavours.
fn walk_deep(code: String) {
    thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            with_program(&code, |program| {
                walk_program(&Noop, program, &mut ());
                walk_program_mut(&mut Counter, program, &mut ());
            });
        })
        .expect("failed to spawn thread")
        .join()
        .expect("walk panicked");
}

const DEPTH: usize = if cfg!(miri) { 256 } else { 200_000 };

#[test]
fn deep_binary_chain_does_not_overflow() {
    walk_deep(format!("<?php return 'a'{};", " . 'a'".repeat(DEPTH)));
}

#[test]
fn deep_method_chain_does_not_overflow() {
    walk_deep(format!("<?php return $a{};", "->b()".repeat(DEPTH)));
}

#[test]
fn deep_null_safe_method_chain_does_not_overflow() {
    walk_deep(format!("<?php return $a{};", "?->b()".repeat(DEPTH)));
}

#[test]
fn deep_property_chain_does_not_overflow() {
    walk_deep(format!("<?php return $a{};", "->b".repeat(DEPTH)));
}

#[test]
fn deep_mixed_member_chain_does_not_overflow() {
    walk_deep(format!("<?php return $a{};", "->b()?->c->d?->e".repeat(DEPTH / 4)));
}
