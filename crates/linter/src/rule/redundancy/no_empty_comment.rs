use indoc::indoc;
use mago_allocator::Arena;
use mago_span::HasSpan;
use mago_span::Span;
use schemars::JsonSchema;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_syntax::comments::comment_lines;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Trivia;
use mago_syntax::cst::TriviaKind;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

/// The words which, alone between parentheses, make a cast.
const CAST_WORDS: [&[u8]; 13] = [
    b"int", b"integer", b"double", b"float", b"real", b"bool", b"boolean", b"string", b"binary", b"array", b"object",
    b"unset", b"void",
];

#[derive(Debug, Clone)]
pub struct NoEmptyCommentRule {
    meta: &'static RuleMeta,
    cfg: NoEmptyCommentConfig,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, JsonSchema)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, rename_all = "kebab-case", deny_unknown_fields))]
pub struct NoEmptyCommentConfig {
    pub level: Level,
    #[cfg_attr(feature = "serde", serde(alias = "preserve-single-line-comments"))]
    pub preserve_single_line_comments: bool,
}

impl Default for NoEmptyCommentConfig {
    fn default() -> Self {
        Self { level: Level::Note, preserve_single_line_comments: false }
    }
}

impl Config for NoEmptyCommentConfig {
    fn level(&self) -> Level {
        self.level
    }
}

impl LintRule for NoEmptyCommentRule {
    type Config = NoEmptyCommentConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "No Empty Comment",
            code: "no-empty-comment",
            description: indoc! {"
                Detects empty comments in the codebase. Empty comments are not useful and should be removed
                to keep the codebase clean and maintainable.
            "},
            good_example: indoc! {r"
                <?php

                // This is a useful comment.
                //
                // And so is this whole single line comment block, including the enclosed empty line.
                # This is also a useful comment.
                /**
                 * This is a docblock.
                 */
            "},
            bad_example: indoc! {r"
                <?php

                //
                #
                /**/
            "},
            category: Category::Redundancy,

            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::Program]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::Program(program) = node else {
            return;
        };

        // Keep track of ongoing blocks of single line comments and only complain about empty
        // single line comments if they are at the start or end of such a block
        let mut current_block = None;
        let mut pending = Vec::new();
        let mut submit = |pending: &mut Vec<Span>| {
            for span in pending.drain(..) {
                let issue = Issue::new(self.cfg.level(), "Empty comments are not allowed.")
                    .with_code(self.meta.code)
                    .with_annotation(Annotation::primary(span).with_message("This is an empty comment"))
                    .with_help("Consider removing this comment.");

                ctx.collector.propose(issue, |edits| {
                    edits.extend(removal_edit(&ctx.source_file.contents, program.trivia.as_slice(), span));
                });
            }
        };

        for trivia in &program.trivia {
            // Check if we're still in the same block of single line comments
            if let Some((kind, end)) = &mut current_block {
                if (trivia.kind == *kind || trivia.kind == TriviaKind::WhiteSpace) && trivia.start_position() == *end {
                    *end = trivia.end_position();
                } else {
                    current_block = None;
                }
            }

            if current_block.is_none() {
                submit(&mut pending);
            }

            if !trivia.kind.is_comment() {
                continue;
            }

            if trivia.kind.is_single_line_comment() && self.cfg.preserve_single_line_comments {
                continue;
            }

            let is_empty = comment_lines(trivia).iter().all(|(_, line)| line.iter().all(|b| b.is_ascii_whitespace()));
            if !is_empty {
                if trivia.kind.is_single_line_comment() {
                    current_block = Some((trivia.kind, trivia.end_position()));
                    pending.clear();
                }
                continue;
            }

            pending.push(trivia.span);
        }

        submit(&mut pending);
    }
}

/// Returns the edit which removes the comment at `span`, or `None` if removing it would make a cast.
fn removal_edit(source: &[u8], trivia: &[Trivia<'_>], span: Span) -> Option<TextEdit> {
    if would_make_cast(source, trivia, span) {
        return None;
    }

    // Next to whitespace or one of these, the code around the comment cannot run together. Anywhere
    // else a space takes its place, even if the neighbor is another comment which is removed too.
    let separates =
        |byte: Option<&u8>| byte.is_none_or(|byte| byte.is_ascii_whitespace() || b"()[]{},;".contains(byte));

    let before = source[..span.start.offset as usize].last();
    let after = source.get(span.end.offset as usize);

    Some(if separates(before) || separates(after) { TextEdit::delete(span) } else { TextEdit::replace(span, " ") })
}

/// Checks whether the comment is all that keeps something like `(INT/**/)` from being a cast. A space
/// does not help there, as `( int )` is a cast too.
fn would_make_cast(source: &[u8], trivia: &[Trivia<'_>], span: Span) -> bool {
    let start_of_trivia = |mut offset: usize| {
        while let Ok(index) = trivia.binary_search_by_key(&offset, |trivia| trivia.span.end.offset as usize) {
            offset = trivia[index].span.start.offset as usize;
        }

        offset
    };
    let end_of_trivia = |mut offset: usize| {
        while let Ok(index) = trivia.binary_search_by_key(&offset, |trivia| trivia.span.start.offset as usize) {
            offset = trivia[index].span.end.offset as usize;
        }

        offset
    };

    let left = start_of_trivia(span.start.offset as usize);
    let right = end_of_trivia(span.end.offset as usize);

    // The word is either after the comment, as in `(/**/int)`, or before it, as in `(int/**/)`.
    let (word_start, word_end) = if source.get(right).is_some_and(u8::is_ascii_alphabetic) {
        (right, right + source[right..].iter().take_while(|byte| byte.is_ascii_alphabetic()).count())
    } else {
        (left - source[..left].iter().rev().take_while(|byte| byte.is_ascii_alphabetic()).count(), left)
    };

    CAST_WORDS.iter().any(|word| source[word_start..word_end].eq_ignore_ascii_case(word))
        && source[..start_of_trivia(word_start)].ends_with(b"(")
        && source.get(end_of_trivia(word_end)) == Some(&b')')
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::NoEmptyCommentRule;
    use crate::test_lint_fix;

    test_lint_fix! {
        name = fix_leaves_a_space_between_words,
        rule = NoEmptyCommentRule,
        code = indoc! {r"
            <?php

            $a = new/**/Foo();
            $b = new/**/\Foo();
            $c = new/**//**//** */Foo();
            $d = -/**/-$e;
            return/**/A;

            class Bar
            {
                public/**/static $x;

                public function __construct(private/**/int $a) {}
            }
        "},
        fixed = indoc! {r"
            <?php

            $a = new Foo();
            $b = new \Foo();
            $c = new   Foo();
            $d = - -$e;
            return A;

            class Bar
            {
                public static $x;

                public function __construct(private int $a) {}
            }
        "}
    }

    test_lint_fix! {
        name = fix_deletes_a_comment_which_separates_nothing,
        rule = NoEmptyCommentRule,
        code = indoc! {r"
            <?php

            foo(/**/);
            $a = [1, /**/ 2];
            $b = new /**//**/Foo();
            return//
            A;
            return#
            B;
        "},
        fixed = indoc! {r"
            <?php

            foo();
            $a = [1,  2];
            $b = new  Foo();
            return
            A;
            return
            B;
        "}
    }

    test_lint_fix! {
        name = fix_does_not_make_a_cast,
        rule = NoEmptyCommentRule,
        code = indoc! {r"
            <?php

            $a = (INT/**/) + 1;
            $b = (/**/int/**/) + 1;
            $c = ( Object /**//**/ ) + 1;
            $d = (FOO/**/) + 1;
            $e = foo(/**/INT);
        "},
        fixed = indoc! {r"
            <?php

            $a = (INT/**/) + 1;
            $b = (/**/int/**/) + 1;
            $c = ( Object /**//**/ ) + 1;
            $d = (FOO) + 1;
            $e = foo(/**/INT);
        "}
    }
}
