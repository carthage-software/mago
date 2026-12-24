use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Statement;
use mago_syntax::walker::Walker;

use crate::artifacts::AnalysisArtifacts;

#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct TypeCleaningWalker;

impl<'ast, 'arena> Walker<'ast, 'arena, AnalysisArtifacts> for TypeCleaningWalker {
    fn walk_in_expression(&self, expression: &'ast Expression<'arena>, artifacts: &mut AnalysisArtifacts) {
        let expression_span = expression.span();
        let expression_id = (expression_span.start.offset, expression_span.end.offset);

        artifacts.remove_expression_type(&expression_id);
        artifacts.if_true_assertions.remove(&expression_id);
        artifacts.if_false_assertions.remove(&expression_id);
    }
}

pub fn clean_nodes(stmts: &[Statement<'_>], artifacts: &mut AnalysisArtifacts) {
    for stmt in stmts {
        TypeCleaningWalker.walk_statement(stmt, artifacts);
    }
}

pub fn clean_expression(expression: &Expression<'_>, artifacts: &mut AnalysisArtifacts) {
    TypeCleaningWalker.walk_expression(expression, artifacts);
}
