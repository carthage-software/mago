use mago_allocator::Arena;
use mago_codex::scanner::inference::get_literal_constant_type;
use mago_codex::scanner::inference::get_platform_constant_type;
use mago_codex::ttype::expander;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::get_mixed;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::ConstantAccess;
use mago_word::ascii_lowercase_constant_name_word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use mago_bytes::BytesDisplay;

impl<'arena> Analyzable<'_, 'arena> for ConstantAccess<'arena> {
    fn analyze<'ctx, A>(
        &self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        let name_bytes = context.resolved_names.get(self);
        let name = BytesDisplay(name_bytes);
        let unqualified_name = self.name.value();
        let resolved_names = context.resolved_names;
        let is_known = |block_context: &BlockContext<'ctx>| {
            block_context.known_constants.contains(&ascii_lowercase_constant_name_word(name_bytes))
                || self.name.is_local()
                    && !resolved_names.is_imported(&self.name)
                    && block_context.known_constants.contains(&ascii_lowercase_constant_name_word(unqualified_name))
        };

        let mut add_reference = |name: &[u8]| {
            let name = ascii_lowercase_constant_name_word(name);
            artifacts.symbol_references.add_reference_to_symbol(&block_context.scope, name, false);
        };

        add_reference(name_bytes);
        let constant_metadata =
            context.codebase.get_constant(name_bytes).map(|metadata| (metadata, name_bytes)).or_else(|| {
                if !self.name.is_local() || context.resolved_names.is_imported(&self.name) {
                    return None;
                }

                add_reference(unqualified_name);
                context.codebase.get_constant(unqualified_name).map(|metadata| (metadata, unqualified_name))
            });

        let Some((constant_metadata, name_bytes)) = constant_metadata else {
            if let Some(literal_type) = get_literal_constant_type(name_bytes) {
                artifacts.set_expression_type(self, literal_type);
                return Ok(());
            }

            if is_known(block_context) {
                artifacts.set_expression_type(self, get_mixed());
            } else {
                context.collector.report_with_code(
                    IssueCode::NonExistentConstant,
                    Issue::error(format!(
                        "Undefined constant: `{name}`."
                    ))
                    .with_annotation(
                        Annotation::primary(self.span())
                            .with_message(format!("Constant `{name}` is not defined."))
                    )
                    .with_note(
                        "The constant might be misspelled, not defined, or not imported."
                    )
                    .with_help(
                        format!(
                            "Define the constant `{name}` using `define()` or `const`, or check for typos and ensure it's available in this scope."
                        )
                    ),
                );
            }

            return Ok(());
        };

        let name = BytesDisplay(name_bytes);

        if constant_metadata.flags.is_deprecated() && !block_context.is_enclosing_scope_deprecated() {
            context.collector.report_with_code(
                IssueCode::DeprecatedConstant,
                Issue::warning(format!("Using deprecated constant: `{name}`."))
                    .with_annotation(Annotation::primary(self.span()).with_message("This constant is deprecated."))
                    .with_note("Consider using an alternative constant or variable.")
                    .with_help(format!("Check `{name}` documentation for alternatives or updates.")),
            );
        }

        crate::utils::experimental::check_experimental_constant(
            context,
            block_context,
            &constant_metadata.flags,
            name_bytes,
            self.span(),
        );

        if !is_known(block_context) {
            crate::utils::availability::check_constant_availability(context, constant_metadata, &name, self.span());
        }

        let mut constant_type =
            if let Some(t) = get_platform_constant_type(constant_metadata.name.as_bytes(), context.settings.version) {
                t
            } else {
                match &constant_metadata.type_metadata {
                    Some(t) => t.type_union.clone(),
                    None => match &constant_metadata.inferred_type {
                        Some(t) => t.clone(),
                        _ => get_mixed(),
                    },
                }
            };

        expander::expand_union(context.codebase, &mut constant_type, &TypeExpansionOptions::default());

        artifacts.set_expression_type(self, constant_type);

        Ok(())
    }
}
