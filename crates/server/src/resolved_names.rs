use foldhash::HashMap;

use crate::Range;

#[derive(Debug)]
struct Entry {
    start: u32,
    end: u32,
    name: std::ops::Range<usize>,
    imported: bool,
}

#[derive(Debug, Default)]
pub(crate) struct ResolvedNames {
    entries: Box<[Entry]>,
    names: Box<[u8]>,
}

impl From<&mago_names::ResolvedNames<'_>> for ResolvedNames {
    fn from(resolved: &mago_names::ResolvedNames<'_>) -> Self {
        let mut names = Vec::new();
        let mut ranges = HashMap::default();
        let mut entries = Vec::with_capacity(resolved.len());

        for (start, end, name, imported) in resolved.iter() {
            let range = ranges.entry(name).or_insert_with(|| {
                let start = names.len();
                names.extend_from_slice(name);
                start..names.len()
            });
            entries.push(Entry { start, end, name: range.clone(), imported });
        }

        entries.sort_unstable_by_key(|entry| entry.start);
        Self { entries: entries.into_boxed_slice(), names: names.into_boxed_slice() }
    }
}

impl ResolvedNames {
    /// The name that fills `range`, and whether an import resolved it.
    pub(crate) fn at(&self, range: Range) -> Option<(&[u8], bool)> {
        let index = self.entries.partition_point(|entry| entry.start <= range.start).checked_sub(1)?;
        let entry = &self.entries[index];
        (Range::new(entry.start, entry.end) == range).then(|| (&self.names[entry.name.clone()], entry.imported))
    }
}

#[cfg(test)]
mod tests {
    use mago_allocator::LocalArena;
    use mago_database::file::File;
    use mago_names::resolver::NameResolver;
    use mago_syntax::parser::parse_file_borrowed_with_settings;
    use mago_syntax::settings::ParserSettings;

    use super::*;

    #[test]
    fn owned_names_answer_like_the_resolver() {
        let source = b"<?php
namespace App;
use Library\\{Thing as Alias, Other, By\xfftes};
use function Library\\work as run;
use const Library\\VALUE;
class Local extends Alias {}
function process(Other $value): Local { run(); return new Local(); }
$a = new Alias(); $b = new Alias(); $c = new By\xfftes(); echo VALUE;
";
        let file = File::ephemeral(b"names.php".as_slice().into(), source.as_slice().into());
        let arena = LocalArena::new();
        let program = parse_file_borrowed_with_settings(&arena, &file, ParserSettings::default());
        assert!(!program.has_errors());
        let original = NameResolver::new(&arena).resolve(program);
        let owned = ResolvedNames::from(&original);
        for (start, end, name, imported) in original.iter() {
            assert_eq!(owned.at(Range::new(start, end)), Some((name, imported)));
            assert_eq!(owned.at(Range::new(start, end - 1)), None);
            assert_eq!(owned.at(Range::new(start + 1, end)), None);
        }
        assert_eq!(ResolvedNames::default().at(Range::new(0, 0)), None);
    }
}
