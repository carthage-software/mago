use std::sync::Arc;

use foldhash::HashMap;
use mago_allocator::LocalArena;
use mago_database::DatabaseReader;
use mago_database::file::{File, FileId, FileType};
use mago_span::HasSpan;
use mago_syntax::cst::*;
use mago_syntax::parser::parse_file_borrowed_with_settings;

use crate::{CodeActionItem, CodeActionKind, Range, Server, TextReplacement};

/// The host file to change, if it is UTF-8 and holds the selection.
pub(super) fn host_file(server: &Server, file: FileId, start: u32, end: u32) -> Option<Arc<File>> {
    let file = server.database().get(&file).ok()?;
    let selectable = file.file_type == FileType::Host && start <= end && end <= file.size;
    (selectable && std::str::from_utf8(&file.contents).is_ok()).then_some(file)
}

pub(super) fn parse<'arena>(
    server: &Server,
    arena: &'arena LocalArena,
    file: &'arena File,
) -> Option<&'arena Program<'arena>> {
    let mut settings = server.parser_settings();
    settings.recover_incomplete = false;
    let program = parse_file_borrowed_with_settings(arena, file, settings);
    (!program.has_errors()).then_some(program)
}

/// An action for one file, unless its edits break the syntax.
pub(super) fn checked_action(
    server: &Server,
    file: &File,
    title: String,
    kind: CodeActionKind,
    edits: Vec<TextReplacement>,
) -> Option<CodeActionItem> {
    let changed = apply_ordered_edits(std::str::from_utf8(&file.contents).ok()?, &edits)?;
    let changed = File::ephemeral(file.name.clone(), changed.into_bytes().into());
    parse(server, &LocalArena::new(), &changed)?;
    Some(CodeActionItem { title, kind, edits: HashMap::from_iter([(file.id, edits)]), diagnostic: None })
}

pub(super) fn find_child<'ast, 'arena, T>(
    node: Node<'ast, 'arena>,
    mut find: impl FnMut(Node<'ast, 'arena>) -> Option<T>,
) -> Option<T> {
    let mut found = None;
    node.visit_children(|child| {
        if found.is_none() {
            found = find(child);
        }
    });
    found
}

pub(super) fn any<'ast, 'arena>(
    node: Node<'ast, 'arena>,
    predicate: &mut impl FnMut(Node<'ast, 'arena>) -> bool,
) -> bool {
    predicate(node) || find_child(node, |child| any(child, predicate).then_some(())).is_some()
}

/// Find what `pick` accepts around `selected`, directly in a method of a named class.
pub(super) fn find_in_method<'ast, 'arena, T>(
    node: Node<'ast, 'arena>,
    mut class: Option<&'ast Class<'arena>>,
    mut method: Option<&'ast Method<'arena>>,
    selected: Range,
    pick: &impl Fn(Node<'ast, 'arena>, &'ast Class<'arena>, &'ast Method<'arena>) -> Option<T>,
) -> Option<T> {
    if !covers(node, selected) {
        return None;
    }
    match node {
        Node::Class(current) => (class, method) = (Some(current), None),
        Node::Method(current) => method = Some(current),
        Node::AnonymousClass(_)
        | Node::Trait(_)
        | Node::Interface(_)
        | Node::Enum(_)
        | Node::Closure(_)
        | Node::ArrowFunction(_)
        | Node::Function(_) => return None,
        _ => {}
    }
    class
        .zip(method)
        .and_then(|(class, method)| pick(node, class, method))
        .or_else(|| find_child(node, |child| find_in_method(child, class, method, selected, pick)))
}

pub(super) fn covers(node: impl HasSpan, selected: Range) -> bool {
    node.start_offset() <= selected.start && selected.end <= node.end_offset()
}

pub(super) fn is_selected(node: impl HasSpan, selected: Range) -> bool {
    Range::from(node.span()) == selected
}

/// Whether moving code to another line changes what the program does.
pub(super) fn depends_on_lines(program: &Program<'_>) -> bool {
    any(Node::Program(program), &mut |node| match node {
        Node::MagicConstant(constant) => matches!(constant, MagicConstant::Line(_)),
        Node::Declare(declare) => declare.items.iter().any(|item| item.name.value.eq_ignore_ascii_case(b"ticks")),
        _ => false,
    })
}

/// Whether only comments and space separate the statement at `start` from a PHPDoc before it.
pub(super) fn is_documented(program: &Program<'_>, source: &str, start: u32) -> bool {
    let mut preceding = start as usize;
    for trivia in program.trivia.iter().rev().filter(|trivia| trivia.end_offset() <= start) {
        if !source.as_bytes()[trivia.end_offset() as usize..preceding].iter().all(u8::is_ascii_whitespace) {
            return false;
        }
        if trivia.kind.is_docblock() {
            return true;
        }
        preceding = trivia.start_offset() as usize;
    }
    false
}

/// Whether a PHPDoc stands in the range, where it could become the documentation of a new member.
pub(super) fn has_docblock_between(program: &Program<'_>, start: u32, end: u32) -> bool {
    program
        .trivia
        .iter()
        .any(|trivia| trivia.kind.is_docblock() && start <= trivia.start_offset() && trivia.end_offset() <= end)
}

pub(super) fn fresh_name(base: &str, separator: &str, used: impl Fn(&[u8]) -> bool) -> String {
    let mut name = base.to_owned();
    let mut suffix = 2;
    while used(name.as_bytes()) {
        name = format!("{base}{separator}{suffix}");
        suffix += 1;
    }
    name
}

pub(super) fn newline(source: &str) -> &'static str {
    if source.contains("\r\n") {
        "\r\n"
    } else if source.contains('\r') && !source.contains('\n') {
        "\r"
    } else {
        "\n"
    }
}

/// The text between the start of the line and `offset`.
pub(super) fn line_prefix(source: &str, offset: usize) -> &str {
    source[..offset].rsplit(['\r', '\n']).next().unwrap_or_default()
}

pub(super) fn is_blank(text: &str) -> bool {
    text.bytes().all(|byte| matches!(byte, b' ' | b'\t'))
}

/// The indentation of the line that holds `offset`.
pub(super) fn indentation(source: &str, offset: usize) -> &str {
    let prefix = line_prefix(source, offset);
    &prefix[..prefix.len() - prefix.trim_start_matches([' ', '\t']).len()]
}

/// Apply edits in their given order, preserving untouched bytes.
/// Adjacent edits and repeated insertions at one offset keep that order.
pub(super) fn apply_ordered_edits(source: &str, edits: &[TextReplacement]) -> Option<String> {
    let mut changed = String::with_capacity(source.len() + edits.iter().map(|edit| edit.new_text.len()).sum::<usize>());
    let mut cursor = 0;
    for edit in edits {
        let start = edit.range.start as usize;
        let end = edit.range.end as usize;
        source.get(start..end)?;
        changed.push_str(source.get(cursor..start)?);
        changed.push_str(&edit.new_text);
        cursor = end;
    }
    changed.push_str(source.get(cursor..)?);
    Some(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(start: u32, end: u32, text: &str) -> TextReplacement {
        TextReplacement { range: Range::new(start, end), new_text: text.into() }
    }

    #[test]
    fn adjacent_edits_and_insertions_keep_order_and_untouched_bytes() {
        let source = "é\r\nabc🙂";
        let edits = [
            edit(4, 4, "first"),
            edit(4, 4, "second"),
            edit(4, 5, "A"),
            edit(5, 6, "B"),
            edit(6, 6, "!"),
            edit(11, 11, "\nend"),
        ];
        assert_eq!(apply_ordered_edits(source, &edits).as_deref(), Some("é\r\nfirstsecondAB!c🙂\nend"));
        assert_eq!(apply_ordered_edits(source, &[]).as_deref(), Some(source));
    }

    #[test]
    fn overlapping_or_unordered_edits_are_rejected() {
        for edits in
            [[edit(0, 2, "x"), edit(1, 3, "y")], [edit(1, 3, "x"), edit(2, 2, "y")], [edit(2, 2, "x"), edit(1, 1, "y")]]
        {
            assert!(apply_ordered_edits("abcd", &edits).is_none(), "{edits:?}");
        }
    }

    #[test]
    fn invalid_ranges_and_split_utf8_characters_are_rejected() {
        for (start, end) in [(0, 1), (1, 2), (2, 3), (3, 3), (0, 7), (7, 7), (4, 2)] {
            assert!(apply_ordered_edits("é🙂", &[edit(start, end, "x")]).is_none(), "{start}..{end}");
        }
        assert_eq!(apply_ordered_edits("é🙂", &[edit(0, 2, "界")]).as_deref(), Some("界🙂"));
    }
}
