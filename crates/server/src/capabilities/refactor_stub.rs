use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_formatter::Formatter;
use mago_names::resolver::NameResolver;
use mago_semantics::SemanticsChecker;

use crate::Server;

use super::refactor_edits::parse;

pub(super) fn format_body(server: &Server, file: &File) -> Option<String> {
    let arena = &LocalArena::new();
    let program = parse(server, arena, file)?;
    let names = NameResolver::new(arena).resolve(program);
    if !SemanticsChecker::new(server.php_version).check(file, program, &names).is_empty() {
        return None;
    }
    let formatted = Formatter::new(arena, server.php_version, server.formatter).format_file(file).ok()?;
    let start = formatted.iter().position(|byte| *byte == b'{')? + 1;
    let end = formatted.iter().rposition(|byte| *byte == b'}')?;
    Some(std::str::from_utf8(&formatted[start..end]).ok()?.trim_matches(['\r', '\n']).to_owned())
}
