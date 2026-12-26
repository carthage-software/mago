use foldhash::HashSet;
use mago_allocator::LocalArena;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_database::file::{File, FileId};
use mago_names::resolver::NameResolver;
use mago_span::HasSpan;
use mago_syntax::cst::*;

use crate::{CodeActionItem, CodeActionKind, Range, Server};

use super::refactor_edits::{checked_action, covers, find_in_method, host_file, parse};

mod parameter_types;

pub(super) fn generate_method(server: &Server, file_id: FileId, start: u32, end: u32) -> Option<CodeActionItem> {
    let file = host_file(server, file_id, start, end)?;
    let arena = LocalArena::new();
    let program = parse(server, &arena, &file)?;
    let selected = Range::new(start, end);
    let target = find_in_method(Node::Program(program), None, None, selected, &|node, class, method| {
        unknown_call(node, class, method, selected)
    })?;
    let names = NameResolver::new(&arena).resolve(program);
    let class = server.codebase().get_class_like(names.resolve(&target.class.name.span.start)?)?;
    let name = target.name.value;
    if class.span != target.class.span()
        || !class.kind.is_class()
        || class.has_incomplete_hierarchy()
        || magic_name(name)
        || blocked(server, class, name)
        || name.eq_ignore_ascii_case(class.original_name.as_bytes().rsplit(|byte| *byte == b'\\').next()?)
    {
        return None;
    }
    if server.codebase().all_class_like_descendants.get(&class.name).into_iter().flatten().any(|descendant| {
        server.codebase().get_class_like_by_name(*descendant).is_none_or(|class| blocked(server, class, name))
    }) {
        return None;
    }
    let editor = server.editor_file(file_id);
    let parameters = parameter_names(target.arguments)?
        .into_iter()
        .zip(target.arguments.arguments.iter())
        .map(|(name, argument)| match parameter_types::hint(server, editor.as_deref(), argument.value()) {
            Some(hint) => format!("{hint} ${name}"),
            None => format!("${name}"),
        })
        .collect::<Vec<_>>()
        .join(", ");
    let name = std::str::from_utf8(name).ok()?;
    let source = format!(
        "<?php class MagoStub {{ private {}function {name}({parameters}) {{ throw new \\LogicException('Not implemented.'); }} }}",
        if target.is_static { "static " } else { "" }
    );
    let stub_file = File::ephemeral(b"generated-method.php".as_slice().into(), source.into_bytes().into());
    let stub = super::refactor_stub::format_body(server, &stub_file)?;
    let edit = super::refactor_implement::insertion(&file, program, Node::Class(target.class), &[stub])?;
    checked_action(server, &file, format!("Generate method {name}"), CodeActionKind::QuickFix, vec![edit])
}

fn blocked(server: &Server, class: &ClassLikeMetadata, name: &[u8]) -> bool {
    class.has_incomplete_hierarchy()
        || !class.mixins.is_empty()
        || server.codebase().get_declaring_method(class.name.as_bytes(), name).is_some()
        || [b"__call".as_slice(), b"__callStatic".as_slice()]
            .iter()
            .any(|magic| server.codebase().get_declaring_method(class.name.as_bytes(), magic).is_some())
        || class
            .pseudo_methods
            .iter()
            .chain(&class.static_pseudo_methods)
            .any(|method| method.as_bytes().eq_ignore_ascii_case(name))
        || class.all_parent_classes.iter().any(|parent| {
            [name, b"__call", b"__callStatic"]
                .iter()
                .any(|method| server.codebase().get_method(parent.as_bytes(), method).is_some())
        })
}

fn magic_name(name: &[u8]) -> bool {
    [
        "__construct",
        "__destruct",
        "__clone",
        "__call",
        "__callStatic",
        "__get",
        "__set",
        "__isset",
        "__unset",
        "__sleep",
        "__wakeup",
        "__serialize",
        "__unserialize",
        "__toString",
        "__invoke",
        "__set_state",
        "__debugInfo",
    ]
    .iter()
    .any(|magic| name.eq_ignore_ascii_case(magic.as_bytes()))
}

struct Target<'ast, 'arena> {
    class: &'ast Class<'arena>,
    name: &'ast LocalIdentifier<'arena>,
    arguments: &'ast ArgumentList<'arena>,
    is_static: bool,
}

fn unknown_call<'ast, 'arena>(
    node: Node<'ast, 'arena>,
    class: &'ast Class<'arena>,
    method: &'ast Method<'arena>,
    selected: Range,
) -> Option<Target<'ast, 'arena>> {
    let (selector, arguments, is_static) = match node {
        Node::MethodCall(call) if matches!(call.object, Expression::Variable(Variable::Direct(variable)) if variable.name == b"$this") => {
            (&call.method, &call.argument_list, false)
        }
        Node::StaticMethodCall(call) if matches!(call.class, Expression::Self_(_)) => {
            (&call.method, &call.argument_list, true)
        }
        _ => return None,
    };
    let ClassLikeMemberSelector::Identifier(name) = selector else { return None };
    (covers(name, selected)
        && selected.start < name.end_offset()
        && !method.is_abstract()
        && method.body.start_offset() <= selected.start
        && (is_static || !method.is_static()))
    .then_some(Target { class, name, arguments, is_static })
}

fn parameter_names(arguments: &ArgumentList<'_>) -> Option<Vec<String>> {
    let mut used = HashSet::default();
    for argument in &arguments.arguments {
        if let Argument::Named(argument) = argument
            && (matches!(argument.name.value, b"this" | b"GLOBALS") || !used.insert(argument.name.value.to_vec()))
        {
            return None;
        }
    }
    let mut named = false;
    let mut suffix = 1;
    arguments
        .arguments
        .iter()
        .map(|argument| match argument {
            Argument::Named(argument) => {
                named = true;
                Some(std::str::from_utf8(argument.name.value).ok()?.to_owned())
            }
            Argument::Positional(argument) => {
                if named || argument.ellipsis.is_some() {
                    return None;
                }
                if let Expression::Variable(Variable::Direct(variable)) = argument.value.unparenthesized() {
                    let name = &variable.name[1..];
                    if !crate::variables::is_builtin_variable(name) && used.insert(name.to_vec()) {
                        return Some(std::str::from_utf8(name).ok()?.to_owned());
                    }
                }
                loop {
                    let name = format!("arg{suffix}");
                    suffix += 1;
                    if used.insert(name.as_bytes().to_vec()) {
                        return Some(name);
                    }
                }
            }
        })
        .collect()
}
