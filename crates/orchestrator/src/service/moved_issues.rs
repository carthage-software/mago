use foldhash::HashMap;
use foldhash::HashSet;

use mago_database::DatabaseReader;
use mago_database::ReadDatabase;
use mago_database::file::FileId;
use mago_reporting::IssueCollection;
use mago_span::Span;

struct Edit {
    start: u32,
    end: u32,
    shift: i64,
}

impl Edit {
    fn between(old: &[u8], new: &[u8]) -> Self {
        let start = old.iter().zip(new).take_while(|(old, new)| old == new).count();
        let kept = old[start..].iter().rev().zip(new[start..].iter().rev()).take_while(|(old, new)| old == new).count();
        Self { start: start as u32, end: (old.len() - kept) as u32, shift: new.len() as i64 - old.len() as i64 }
    }

    fn follow(&self, span: &mut Span) -> bool {
        let moved = |offset: u32| (i64::from(offset) + self.shift) as u32;
        if span.end.offset <= self.start {
            return true;
        }
        if span.start.offset >= self.end {
            span.start.offset = moved(span.start.offset);
        } else if span.start.offset > self.start || span.end.offset < self.end {
            return false;
        }
        span.end.offset = moved(span.end.offset);
        true
    }
}

pub(super) fn follow_edits(issues: &mut IssueCollection, old: &ReadDatabase, new: &ReadDatabase) {
    let files: HashSet<FileId> = issues
        .iter()
        .flat_map(|issue| issue.annotations.iter().map(|note| note.span.file_id).chain(issue.edits.keys().copied()))
        .collect();
    let edits: HashMap<FileId, Option<Edit>> = files
        .into_iter()
        .filter_map(|id| match (old.get_ref(&id), new.get_ref(&id)) {
            (Ok(old), Ok(new)) if std::ptr::eq(old, new) => None,
            (Ok(old), Ok(new)) => Some((id, Some(Edit::between(&old.contents, &new.contents)))),
            (Ok(_), Err(_)) => Some((id, None)),
            (Err(_), _) => None,
        })
        .collect();
    if edits.is_empty() {
        return;
    }

    *issues = std::mem::take(issues)
        .into_iter()
        .filter_map(|mut issue| {
            let kept = issue.annotations.iter_mut().all(|note| match edits.get(&note.span.file_id) {
                Some(Some(edit)) => edit.follow(&mut note.span),
                Some(None) => false,
                None => true,
            });
            if issue.edits.keys().any(|file| edits.contains_key(file)) {
                issue.edits.clear();
            }
            kept.then_some(issue)
        })
        .collect();
}

#[cfg(test)]
mod tests {
    use mago_span::Position;

    use super::*;

    #[test]
    fn spans_follow_the_text_around_an_edit() {
        let old = b"aa bb cc";
        for (new, (start, end), expected) in [
            (b"aa bb cc".as_slice(), (3, 5), Some((3, 5))),
            (b"xaa bb cc", (3, 5), Some((4, 6))),
            (b"aa bb ccx", (3, 5), Some((3, 5))),
            (b"bb cc", (3, 5), Some((0, 2))),
            (b"aa bxb cc", (3, 5), Some((3, 6))),
            (b"aa cc", (3, 5), None),
            (b"aa b", (3, 5), None),
            (b"aa bb bb cc", (6, 8), Some((9, 11))),
            (b"", (3, 5), None),
        ] {
            let mut span = Span::new(FileId::zero(), Position::new(start), Position::new(end));
            let found = Edit::between(old, new).follow(&mut span).then_some((span.start.offset, span.end.offset));
            assert_eq!(found, expected, "{}", String::from_utf8_lossy(new));
        }
    }
}
