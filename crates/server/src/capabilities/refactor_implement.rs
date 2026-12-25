use mago_allocator::LocalArena;
use mago_database::file::{File, FileId};
use mago_names::resolver::NameResolver;
use mago_span::HasSpan;
use mago_syntax::cst::{Node, Program};

use crate::{CodeActionItem, CodeActionKind, Range, Server, TextReplacement};

use super::refactor_edits::{
    checked_action, has_docblock_between, host_file, indentation, is_blank, line_prefix, newline, parse,
};

pub(super) fn implement_methods(server: &Server, file_id: FileId, start: u32, end: u32) -> Option<CodeActionItem> {
    let file = host_file(server, file_id, start, end)?;
    let arena = LocalArena::new();
    let program = parse(server, &arena, &file)?;
    let names = NameResolver::new(&arena).resolve(program);
    let mut nodes = vec![Node::Program(program)];
    while let Some(node) = nodes.pop() {
        let selected = match node {
            Node::Class(class) => Some((class.name.span, class.left_brace)),
            Node::Enum(enumeration) => Some((enumeration.name.span, enumeration.left_brace)),
            _ => None,
        };
        if let Some((name, left)) = selected
            && node.start_offset() <= start
            && end <= left.start.offset
        {
            let name = names.resolve(&name.start)?;
            let metadata = server.codebase().get_class_like(name)?;
            if metadata.span != node.span() {
                return None;
            }
            let stubs = server.get_method_stubs(name)?;
            let edit = insertion(&file, program, node, &stubs)?;
            let title = "Implement inherited methods".to_owned();
            return checked_action(server, &file, title, CodeActionKind::QuickFix, vec![edit]);
        }
        node.visit_children(|child| nodes.push(child));
    }
    None
}

pub(super) fn insertion(
    file: &File,
    program: &Program<'_>,
    class_node: Node<'_, '_>,
    stubs: &[String],
) -> Option<TextReplacement> {
    if stubs.is_empty() {
        return None;
    }
    let (left, right, members) = match class_node {
        Node::Class(class) => (class.left_brace, class.right_brace, &class.members),
        Node::Enum(enumeration) => (enumeration.left_brace, enumeration.right_brace, &enumeration.members),
        _ => return None,
    };
    let source = std::str::from_utf8(&file.contents).ok()?;
    let last_member_end = members.last().map_or(left.end.offset, HasSpan::end_offset);
    if has_docblock_between(program, last_member_end, right.start.offset) {
        return None;
    }
    let newline = newline(source);
    let indent = indentation(source, class_node.start_offset() as usize);
    let close = right.start.offset as usize;
    let prefix = line_prefix(source, close);
    let own_line = is_blank(prefix);
    let offset = if own_line { close - prefix.len() } else { close };
    let mut new_text = String::new();
    if !own_line || (!members.is_empty() && !source[..offset].ends_with(&format!("{newline}{newline}"))) {
        new_text.push_str(newline);
    }
    for (index, stub) in stubs.iter().enumerate() {
        if index != 0 {
            new_text.push_str(newline);
        }
        for line in stub.lines() {
            if !line.is_empty() {
                new_text.push_str(indent);
            }
            new_text.push_str(line);
            new_text.push_str(newline);
        }
    }
    if !own_line {
        new_text.push_str(indent);
    }
    Some(TextReplacement { range: Range::new(offset as u32, offset as u32), new_text })
}
