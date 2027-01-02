use mago_allocator::Arena;
use std::fmt::Write as _;
use std::rc::Rc;

use mago_word::word;

use mago_bytes::BytesDisplay;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_mixed_maybe_from_loop;
use mago_codex::ttype::get_null;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::DirectVariable;
use mago_syntax::cst::IndirectVariable;
use mago_syntax::cst::NestedVariable;
use mago_syntax::cst::Variable;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block_flags::BlockContextFlags;
use crate::error::AnalysisError;
use crate::expression::assignment;
use crate::expression::unary::cast_type_to_string;
use crate::utils::expression::get_block_expression_id;
use crate::utils::expression::get_variable_id;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for Variable<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        match self {
            Variable::Direct(var) => var.analyze(context, block_context, artifacts),
            Variable::Indirect(var) => var.analyze(context, block_context, artifacts),
            Variable::Nested(var) => var.analyze(context, block_context, artifacts),
        }
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for DirectVariable<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let resulting_type = read_variable(context, block_context, artifacts, self.name, self.span());

        artifacts.set_rc_expression_type(self, resulting_type);

        Ok(())
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for IndirectVariable<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_variable_name(self.expression, context, block_context, artifacts)?;

        let resulting_type = match artifacts.get_rc_expression_type(&self.expression).cloned() {
            Some(expression_type) => {
                let expression_id = get_block_expression_id(self.expression, context, block_context);
                let name_type = cast_type_to_string(
                    &expression_type,
                    expression_id.as_ref().map(|id| id.as_bytes()),
                    context,
                    block_context,
                    artifacts,
                    self.expression.span(),
                )?;

                match name_type.get_single_literal_string_value() {
                    Some(value) => {
                        let variable_name = format!("${}", BytesDisplay(value));

                        read_variable(context, block_context, artifacts, variable_name.as_bytes(), self.span())
                    }
                    _ => Rc::new(get_mixed()),
                }
            }
            _ => Rc::new(get_mixed()),
        };

        artifacts.set_rc_expression_type(self, resulting_type);

        Ok(())
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for NestedVariable<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_variable_name(self.variable, context, block_context, artifacts)?;

        let resulting_type = match artifacts.get_rc_expression_type(&self.variable).cloned() {
            Some(expression_type) => {
                let name_type = cast_type_to_string(
                    &expression_type,
                    get_variable_id(self.variable),
                    context,
                    block_context,
                    artifacts,
                    self.variable.span(),
                )?;

                match name_type.get_single_literal_string_value() {
                    Some(value) => {
                        let variable_name = format!("${}", BytesDisplay(value));

                        read_variable(context, block_context, artifacts, variable_name.as_bytes(), self.span())
                    }
                    _ => Rc::new(get_mixed()),
                }
            }
            _ => Rc::new(get_mixed()),
        };

        artifacts.set_rc_expression_type(self, resulting_type);

        Ok(())
    }
}

/// Analyzes the name of `${$name}` or `$$name`, which PHP reads like any other expression, even
/// under `isset()` or `??`, except as the bare operand of `isset()` or `empty()`.
fn analyze_variable_name<'ctx, 'ast, 'arena, A, T>(
    name: &'ast T,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
    T: Analyzable<'ast, 'arena>,
{
    let flags = block_context.flags;
    block_context.flags.set_inside_isset(flags.contains(BlockContextFlags::QUIET_VARIABLE_NAME));
    block_context.flags.set_inside_coalesce(false);
    block_context.flags.remove(BlockContextFlags::QUIET_VARIABLE_NAME);
    let result = name.analyze(context, block_context, artifacts);
    block_context.flags.set_inside_isset(flags.inside_isset());
    block_context.flags.set_inside_coalesce(flags.inside_coalesce());

    result
}

fn read_variable<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    variable_name_bytes: &[u8],
    variable_span: Span,
) -> Rc<TUnion>
where
    A: Arena,
{
    let variable_atom = word(variable_name_bytes);
    let variable_name = BytesDisplay(variable_name_bytes);
    block_context.add_conditionally_referenced_variable_atom(variable_name_bytes, variable_atom);

    let mut variable_type = match block_context.locals.get(&variable_atom) {
        Some(variable_type) => Rc::clone(variable_type),
        None => {
            let is_possibly_in_scope = block_context.variables_possibly_in_scope.contains(&variable_atom);
            if (is_possibly_in_scope || block_context.flags.may_have_included_variables())
                && !block_context.flags.inside_variable_reference()
            {
                if !block_context.flags.inside_isset()
                    && !block_context.flags.inside_unset()
                    && !block_context.flags.inside_variable_reference()
                    && !block_context.flags.has_extracted_variables()
                {
                    context.collector.report_with_code(
                        IssueCode::PossiblyUndefinedVariable,
                        Issue::warning(format!(
                            "Variable `{variable_name}` might not have been defined on all execution paths leading to this point.",
                        ))
                        .with_annotation(
                            Annotation::primary(variable_span)
                                .with_message(format!("`{variable_name}` might be undefined here")),
                        )
                        .with_note(if is_possibly_in_scope {
                            "This can happen if the variable is assigned within a conditional block and there's an execution path to this usage where that block is skipped."
                        } else {
                            "Nothing in this scope defines the variable, but a file included before this point might."
                        })
                        .with_note("Accessing an undefined variable will result in an `E_WARNING` (PHP 8+) or `E_NOTICE` (PHP 7) and it will be treated as `null`.")
                        .with_help(format!("Initialize `{variable_name}` before conditional paths, or use `isset()` to check its existence."))
                    );
                }

                Rc::new(get_mixed_maybe_from_loop(
                    block_context.flags.inside_loop() && block_context.flags.inside_isset(),
                ))
            } else if block_context.flags.inside_variable_reference() {
                if !is_possibly_in_scope {
                    context.collector.report_with_code(
                    IssueCode::ReferenceToUndefinedVariable,
                    Issue::help(format!("Reference created from a previously undefined variable `{variable_name}`.",))
                        .with_annotation(
                            Annotation::primary(variable_span)
                                .with_message(format!("`{variable_name}` is created here and initialized to `null` because it's used as a reference")),
                        )
                        .with_note(
                            "When a reference is taken from an undefined variable, PHP creates it with a `null` value."
                        )
                        .with_note(
                            "This is often used for output parameters but can hide typos if you intended to use an existing variable."
                        )
                        .with_help(
                            format!("If this is intentional, consider initializing `{variable_name}` to `null` first for code clarity. Otherwise, check for typos.")
                        ),
                );
                }

                // This variable does not currently exist, but is being referenced.
                // therefore, we need to analyze it as if it was being assigned `null`.
                assignment::analyze_assignment_to_variable(
                    context,
                    block_context,
                    artifacts,
                    variable_span,
                    None,
                    Rc::new(get_null()),
                    variable_atom,
                    false,
                );

                Rc::new(get_null())
            } else if block_context.flags.inside_unset() {
                Rc::new(get_null())
            } else if block_context.flags.inside_isset() || block_context.flags.has_extracted_variables() {
                Rc::new(get_mixed_maybe_from_loop(
                    block_context.flags.inside_loop() && block_context.flags.inside_isset(),
                ))
            } else if context.collector.report_ignored(IssueCode::UndefinedVariable.as_str(), variable_span) {
                Rc::new(get_mixed())
            } else {
                let mut issue = Issue::error(format!("Undefined variable: `{variable_name}`.")).with_annotation(
                    Annotation::primary(variable_span)
                        .with_message(format!("Variable `{variable_name}` used here but not defined")),
                );

                let mut has_confusable_characters = false;
                if let Some(confusable_note) = generate_confusable_character_note(variable_name_bytes) {
                    has_confusable_characters = true;
                    issue = issue.with_note(confusable_note);
                }

                let similar_suggestions = find_similar_variable_names(block_context, variable_name_bytes);

                let mut help_message =
                    format!("Ensure `{variable_name}` is assigned a value before this use, or check its scope.");
                if !similar_suggestions.is_empty() {
                    let suggestions_str = similar_suggestions.join("`, `");
                    issue = issue.with_note(format!(
                        "Did you perhaps mean one of these defined variables: `{suggestions_str}`?"
                    ));

                    help_message = format!(
                        "Check for typos (like those suggested above), ensure `{variable_name}` is assigned, or verify its scope."
                    );
                } else if !has_confusable_characters {
                    // Only add generic typo help if no confusable chars and no specific suggestions.
                    help_message = format!(
                        "Ensure `{variable_name}` is assigned before use, or check for typos and variable scope."
                    );
                }

                context.collector.report_with_code(IssueCode::UndefinedVariable, issue.with_help(help_message));

                Rc::new(get_mixed())
            }
        }
    };

    let is_read = !block_context.flags.inside_isset() && !block_context.flags.inside_variable_reference();
    if variable_type.possibly_undefined()
        && block_context.possibly_undefined_variable_ids.contains(&variable_atom)
        && is_read
        && !block_context.flags.inside_unset()
        && !block_context.flags.has_extracted_variables()
    {
        if !context.collector.report_ignored(IssueCode::PossiblyUndefinedVariable.as_str(), variable_span) {
            context.collector.report_with_code(
                IssueCode::PossiblyUndefinedVariable,
                Issue::warning(format!(
                    "Variable `{variable_name}` might not have been defined on all execution paths leading to this point.",
                ))
                .with_annotation(
                    Annotation::primary(variable_span).with_message(format!("`{variable_name}` might be undefined here")),
                )
                .with_note("This can happen if the variable is assigned within a conditional block and there's an execution path to this usage where that block is skipped.")
                .with_note("Accessing an undefined variable will result in an `E_WARNING` (PHP 8+) or `E_NOTICE` (PHP 7) and it will be treated as `null`.")
                .with_help(format!("Initialize `{variable_name}` before conditional paths, or use `isset()` to check its existence.")),
            );
        }

        if block_context.flags.inside_conditional() {
            variable_type = Rc::new(Rc::unwrap_or_clone(variable_type).as_nullable());
        }
    } else if variable_type.possibly_undefined_from_try() && is_read {
        context.collector.report_with_code(
            IssueCode::PossiblyUndefinedVariable,
            Issue::warning(format!(
                "Variable `{variable_name}` might be undefined here because its assignment occurs within a `try` block.",
            ))
            .with_annotation(
                Annotation::primary(variable_span)
                    .with_message(format!("`{variable_name}` might be undefined due to an exception in the preceding `try` block")),
            )
            .with_note(
                "This variable is assigned inside a `try` block. If an exception was thrown before this assignment was reached, the variable would not be defined in this context."
            )
            .with_note(
                "Accessing an undefined variable will result in an `E_WARNING` (PHP 8+) or `E_NOTICE` (PHP 7) and it will be treated as `null`."
            )
            .with_help(format!(
                "Initialize `{variable_name}` before the `try` block if it should always exist, or use `isset()` to check its existence.",
            )),
        );
    }

    variable_type
}

fn find_similar_variable_names(context: &BlockContext<'_>, target: &[u8]) -> Vec<String> {
    fn levenshtein_distance(s1: &[u8], s2: &[u8]) -> usize {
        const MAX_LEN: usize = 128;

        if s1 == s2 {
            return 0;
        }

        if s1.is_empty() {
            return s2.len();
        }

        if s2.is_empty() {
            return s1.len();
        }

        if s2.len() > MAX_LEN {
            return usize::MAX;
        }

        let mut row = [0usize; MAX_LEN + 1];
        for (i, c) in row.iter_mut().enumerate().take(s2.len() + 1) {
            *c = i;
        }

        for (i, c1) in s1.iter().enumerate() {
            let mut prev_sub = row[0];
            row[0] = i + 1;

            let mut row_min = row[0];
            for j in 0..s2.len() {
                let c2 = s2[j];
                let prev_val = row[j + 1];

                let substitution = prev_sub + usize::from(*c1 != c2);
                let deletion = prev_val + 1;
                let insertion = row[j] + 1;

                let dist = substitution.min(deletion).min(insertion);

                prev_sub = prev_val;
                row[j + 1] = dist;

                if dist < row_min {
                    row_min = dist;
                }
            }

            if row_min > 3 {
                return usize::MAX;
            }
        }

        row[s2.len()]
    }

    let mut suggestions: Vec<(usize, &[u8])> = Vec::new();

    for local in context.locals.keys() {
        let local_str = local.as_bytes();
        if local_str.is_empty() {
            continue;
        }

        let distance = levenshtein_distance(target, local_str);

        if distance > 0 && distance <= 3 {
            suggestions.push((distance, local_str));
        }
    }

    suggestions.sort_unstable();
    suggestions.into_iter().map(|(_, name)| BytesDisplay(name).to_string()).collect()
}

fn generate_confusable_character_note(variable_name_bytes: &[u8]) -> Option<String> {
    let mut has_non_std_ascii_alphanumeric = false;
    let mut confusable_examples = Vec::new();

    let s = std::str::from_utf8(variable_name_bytes).ok()?;
    for c in s.chars().skip(1) {
        if !c.is_ascii_alphanumeric() && c != '_' {
            if c.is_alphabetic() {
                has_non_std_ascii_alphanumeric = true;
                if c == '\u{0430}' {
                    confusable_examples.push("'а' (Cyrillic 'a')");
                } else if c == '\u{03BF}' {
                    confusable_examples.push("'ο' (Greek 'o')");
                }
            } else if c > '\x7F' {
                has_non_std_ascii_alphanumeric = true;
            }
        }
    }

    if has_non_std_ascii_alphanumeric {
        let variable_name = BytesDisplay(variable_name_bytes);
        let mut note = format!("Variable name `{variable_name}` contains non-standard ASCII alphanumeric characters.");
        if !confusable_examples.is_empty() {
            let _ = write!(note, " For example, it might contain {}.", confusable_examples.join(" or "));
        }

        note.push_str(" Please verify all characters are intended.");

        Some(note)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = possibly_undefined_variable_from_foreach,
        code = indoc! {r#"
            <?php

            /**
             * @param array<string, string> $arr
             */
            function iter(array $arr)
            {
                $value = 1;
                unset($value);
                foreach ($arr as $key => $value) {
                    $y = 1;
                    echo 'Key: ' . $key . ', Value: ' . $value . "\n";
                    echo 'Y: ' . $y . "\n";
                }

                echo $key;
                echo $value;
                echo (string) $y;
            }
        "#},
        issues = [
            IssueCode::PossiblyUndefinedVariable, // $key
            IssueCode::PossiblyUndefinedVariable, // $value
            IssueCode::PossiblyUndefinedVariable, // $y
        ]
    }

    test_analysis! {
        name = undefined_variable_in_nested_loop_is_reported_once,
        code = indoc! {"
            <?php

            final class Box
            {
                public mixed $value = null;
            }

            /** @param list<int> $rows */
            function nested(array $rows, Box $box): void
            {
                foreach ($rows as $row) {
                    do {
                        if ($box->value !== null) {
                            for ($i = 1; $i < 3; $i++) {
                                switch ($alpha) {
                                    case 1:
                                        if ($map) {
                                            break;
                                        }
                                }
                            }
                        }
                    } while ($alpha && $beta);
                }
            }
        "},
        issues = [
            IssueCode::UndefinedVariable, // $map
            IssueCode::PossiblyUndefinedVariable, // $alpha
            IssueCode::PossiblyUndefinedVariable, // $alpha
            IssueCode::PossiblyUndefinedVariable, // $beta
            IssueCode::MixedOperand,
            IssueCode::MixedOperand,
        ]
    }

    test_analysis! {
        name = defined_variable_from_foreach,
        code = indoc! {r#"
            <?php

            /**
             * @param non-empty-array<string, string> $arr
             */
            function iter(array $arr)
            {
                $value = 1;
                unset($value);
                foreach ($arr as $key => $value) {
                    $y = 1;
                    echo 'Key: ' . $key . ', Value: ' . $value . "\n";
                    echo 'Y: ' . $y . "\n";
                }

                echo (string) $key;
                echo (string) $value;
                echo (string) $y;
            }
        "#},
        issues = [
            IssueCode::RedundantCast, // $key is known to be a string
            IssueCode::RedundantCast, // $value is known to be a string
        ]
    }
}
