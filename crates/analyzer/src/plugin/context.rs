//! Context types for providers and hooks.

use std::cell::RefCell;
use std::rc::Rc;

use mago_codex::context::ScopeContext;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringLiteral;
use mago_codex::ttype::union::TUnion;
use mago_database::file::File;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Argument;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_syntax::cst::PartialApplication;
use mago_syntax::cst::PartialArgument;
use mago_word::Word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::ExpressionTypeCheckpoints;
use crate::code::IssueCode;
use crate::context::block::BlockContext;
use crate::invocation::Invocation;
use crate::invocation::InvocationArgument;
use crate::invocation::InvocationArgumentsSource;
use crate::settings::Settings;

pub struct ReportedIssue {
    pub code: IssueCode,
    pub issue: Issue,
}

#[allow(clippy::field_scoped_visibility_modifiers)]
pub struct ProviderContext<'codebase, 'artifacts, 'block> {
    pub(crate) codebase: &'codebase CodebaseMetadata,
    pub(crate) source_file: &'codebase File,
    pub(crate) artifacts: &'artifacts AnalysisArtifacts,
    pub(crate) block_context: &'block BlockContext<'codebase>,
    pub(crate) settings: &'codebase Settings,
    pub(crate) reported_issues: RefCell<Vec<ReportedIssue>>,
}

impl<'codebase, 'artifacts, 'block> ProviderContext<'codebase, 'artifacts, 'block> {
    pub(crate) fn new(
        codebase: &'codebase CodebaseMetadata,
        source_file: &'codebase File,
        block_context: &'block BlockContext<'codebase>,
        artifacts: &'artifacts AnalysisArtifacts,
        settings: &'codebase Settings,
    ) -> Self {
        Self { codebase, source_file, artifacts, block_context, settings, reported_issues: RefCell::new(Vec::new()) }
    }

    /// The analyzer settings of this run, for providers whose answer depends on them (`strict_arithmetic`).
    pub fn settings(&self) -> &'codebase Settings {
        self.settings
    }

    pub fn report(&self, code: IssueCode, issue: Issue) {
        self.reported_issues.borrow_mut().push(ReportedIssue { code, issue });
    }

    pub(crate) fn take_issues(&self) -> Vec<ReportedIssue> {
        std::mem::take(&mut *self.reported_issues.borrow_mut())
    }

    #[inline]
    pub fn codebase(&self) -> &'codebase CodebaseMetadata {
        self.codebase
    }

    #[inline]
    pub fn get_expression_type<T>(&self, expr: &T) -> Option<&TUnion>
    where
        T: HasSpan,
    {
        self.artifacts.get_expression_type(expr)
    }

    #[inline]
    pub fn get_rc_expression_type<T>(&self, expr: &T) -> Option<&Rc<TUnion>>
    where
        T: HasSpan,
    {
        self.artifacts.get_rc_expression_type(expr)
    }

    #[inline]
    pub fn get_variable_type(&self, name: &[u8]) -> Option<&Rc<TUnion>> {
        self.block_context.locals.get(&word(name))
    }

    #[inline]
    pub fn scope(&self) -> &ScopeContext<'codebase> {
        &self.block_context.scope
    }

    #[inline]
    pub fn is_instance_of(&self, class: &[u8], parent: &[u8]) -> bool {
        self.codebase.is_instance_of(class, parent)
    }

    #[inline]
    pub fn get_closure_metadata<'arena>(&self, expr: &Expression<'arena>) -> Option<&'codebase FunctionLikeMetadata> {
        match expr {
            Expression::ArrowFunction(arrow_fn) => self.codebase.get_closure_at(self.source_file, arrow_fn.span()),
            Expression::Closure(closure) => self.codebase.get_closure_at(self.source_file, closure.span()),
            _ => None,
        }
    }

    /// Get metadata for a callable expression (closure, arrow function, or first-class callable).
    ///
    /// This method extends `get_closure_metadata` to also handle first-class callables
    /// like `is_string(...)` or `SomeClass::method(...)`, as well as string literals representing callables.
    #[inline]
    pub fn get_callable_metadata<'arena>(&self, expr: &Expression<'arena>) -> Option<&'codebase FunctionLikeMetadata> {
        match expr {
            Expression::ArrowFunction(arrow_fn) => self.codebase.get_closure_at(self.source_file, arrow_fn.span()),
            Expression::Closure(closure) => self.codebase.get_closure_at(self.source_file, closure.span()),
            Expression::PartialApplication(_) if let Some(metadata) = self.get_first_class_callable_source(expr) => {
                Some(metadata)
            }
            Expression::PartialApplication(partial) => match partial {
                PartialApplication::Function(func_partial) => {
                    if !func_partial.argument_list.is_first_class_callable() {
                        return None;
                    }

                    if let Expression::Identifier(identifier) = func_partial.function {
                        self.codebase.get_function(identifier.value())
                    } else {
                        None
                    }
                }
                PartialApplication::StaticMethod(static_partial) => {
                    if !static_partial.argument_list.is_first_class_callable() {
                        return None;
                    }

                    if let Expression::Identifier(class_id) = static_partial.class {
                        if let ClassLikeMemberSelector::Identifier(method_id) = &static_partial.method {
                            self.codebase.get_method(class_id.value(), method_id.value)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
                PartialApplication::Method(method_partial) => {
                    if !method_partial.argument_list.is_first_class_callable() {
                        return None;
                    }

                    let ClassLikeMemberSelector::Identifier(method_id) = &method_partial.method else {
                        return None;
                    };

                    let object_type = self.get_rc_expression_type(method_partial.object)?;
                    let single_object = object_type.get_single_named_object()?;
                    let class_name = single_object.get_name();

                    self.codebase.get_method(class_name.as_bytes(), method_id.value)
                }
            },
            _ => {
                let expr_type = self.get_rc_expression_type(expr)?;
                if !expr_type.is_single() {
                    return None;
                }

                match expr_type.get_single() {
                    TAtomic::Callable(first_callable) => {
                        if let Some(identifier) = first_callable.get_alias() {
                            self.codebase.get_function_like(identifier)
                        } else {
                            None
                        }
                    }
                    TAtomic::Scalar(TScalar::String(TString {
                        literal: Some(TStringLiteral::Value(literal_string)),
                        ..
                    })) => {
                        let bytes = literal_string.as_bytes();
                        if let Some(pos) = memchr::memmem::find(bytes, b"::") {
                            self.codebase.get_method(&bytes[..pos], &bytes[pos + 2..])
                        } else {
                            self.codebase.get_function(bytes)
                        }
                    }
                    _ => None,
                }
            }
        }
    }

    fn get_first_class_callable_source(&self, expr: &Expression<'_>) -> Option<&'codebase FunctionLikeMetadata> {
        let [TAtomic::Callable(callable)] = self.get_rc_expression_type(expr)?.types.as_ref() else {
            return None;
        };

        let identifier = match callable {
            TCallable::Alias(identifier) => *identifier,
            TCallable::Signature(signature) => signature.get_source()?,
        };

        match identifier {
            FunctionLikeIdentifier::Method(class, method) => {
                self.codebase.get_declaring_method(class.as_bytes(), method.as_bytes())
            }
            _ => self.codebase.get_function_like(&identifier),
        }
    }

    #[inline]
    pub fn get_class_like(&self, name: Word) -> Option<&ClassLikeMetadata> {
        self.codebase.get_class_like(name.as_bytes())
    }

    #[inline]
    pub fn current_class_name(&self) -> Option<Word> {
        self.block_context.scope.get_class_like_name()
    }
}

/// Context for hooks that provides mutable access to analysis state.
///
/// Unlike `ProviderContext` which is read-only, `HookContext` allows hooks
/// to modify the analysis state (expression types, variable types, assertions).
#[allow(clippy::field_scoped_visibility_modifiers)]
pub struct HookContext<'ctx, 'block> {
    pub(crate) codebase: &'ctx CodebaseMetadata,
    pub(crate) source_file: &'ctx File,
    pub(crate) block_context: &'block mut BlockContext<'ctx>,
    pub(crate) artifacts: &'block mut AnalysisArtifacts,
    pub(crate) reported_issues: RefCell<Vec<ReportedIssue>>,
    expression_type_checkpoints: Option<ExpressionTypeCheckpoints>,
    resolved_function: Option<Word>,
}

impl<'ctx, 'block> HookContext<'ctx, 'block> {
    pub(crate) fn new(
        codebase: &'ctx CodebaseMetadata,
        source_file: &'ctx File,
        block_context: &'block mut BlockContext<'ctx>,
        artifacts: &'block mut AnalysisArtifacts,
    ) -> Self {
        Self {
            codebase,
            source_file,
            artifacts,
            block_context,
            reported_issues: RefCell::new(Vec::new()),
            expression_type_checkpoints: None,
            resolved_function: None,
        }
    }

    pub(crate) fn with_resolved_function(mut self, resolved_function: Option<Word>) -> Self {
        self.resolved_function = resolved_function;
        self
    }

    /// The name of the function an analyzed function call resolved to, in an `after_function_call` hook.
    #[inline]
    pub fn resolved_function(&self) -> Option<Word> {
        self.resolved_function
    }

    /// Report an issue from a hook.
    pub fn report(&self, code: IssueCode, issue: Issue) {
        self.reported_issues.borrow_mut().push(ReportedIssue { code, issue });
    }

    pub(crate) fn take_issues(self) -> Vec<ReportedIssue> {
        std::mem::take(&mut *self.reported_issues.borrow_mut())
    }

    /// Get access to the codebase metadata.
    #[inline]
    pub fn codebase(&self) -> &'ctx CodebaseMetadata {
        self.codebase
    }

    /// Get the type of an expression.
    #[inline]
    pub fn get_expression_type<T>(&self, expr: &T) -> Option<&TUnion>
    where
        T: HasSpan,
    {
        self.artifacts.get_expression_type(expr)
    }

    /// Get the type of an expression as an Rc.
    #[inline]
    pub fn get_rc_expression_type<T>(&self, expr: &T) -> Option<&Rc<TUnion>>
    where
        T: HasSpan,
    {
        self.artifacts.get_rc_expression_type(expr)
    }

    /// Get the type of a variable.
    #[inline]
    pub fn get_variable_type(&self, name: &[u8]) -> Option<&Rc<TUnion>> {
        self.block_context.locals.get(&word(name))
    }

    /// Get the current scope context.
    #[inline]
    pub fn scope(&self) -> &ScopeContext<'ctx> {
        &self.block_context.scope
    }

    /// Check if a class is an instance of another class.
    #[inline]
    pub fn is_instance_of(&self, class: &[u8], parent: &[u8]) -> bool {
        self.codebase.is_instance_of(class, parent)
    }

    /// Get metadata for a closure expression.
    #[inline]
    pub fn get_closure_metadata<'arena>(&self, expr: &Expression<'arena>) -> Option<&'ctx FunctionLikeMetadata> {
        match expr {
            Expression::ArrowFunction(arrow_fn) => self.codebase.get_closure_at(self.source_file, arrow_fn.span()),
            Expression::Closure(closure) => self.codebase.get_closure_at(self.source_file, closure.span()),
            _ => None,
        }
    }

    /// Get metadata for a class-like by name.
    #[inline]
    pub fn get_class_like(&self, name: Word) -> Option<&ClassLikeMetadata> {
        self.codebase.get_class_like(name.as_bytes())
    }

    /// Get the current class name if inside a class.
    #[inline]
    pub fn current_class_name(&self) -> Option<Word> {
        self.block_context.scope.get_class_like_name()
    }

    /// Set the type of an expression.
    #[inline]
    pub fn set_expression_type<T>(&mut self, expr: &T, ty: TUnion)
    where
        T: HasSpan,
    {
        self.artifacts.set_expression_type(expr, ty);
    }

    /// Set the type of a variable.
    #[inline]
    pub fn set_variable_type(&mut self, name: &[u8], ty: TUnion) {
        self.block_context.locals.insert(word(name), Rc::new(ty));
    }

    /// Get mutable access to the analysis artifacts.
    #[inline]
    pub fn artifacts_mut(&mut self) -> &mut AnalysisArtifacts {
        if self.expression_type_checkpoints.is_none() {
            self.expression_type_checkpoints = self.artifacts.detach_expression_type_checkpoints();
        }
        self.artifacts
    }

    /// Get immutable access to the analysis artifacts.
    #[inline]
    pub fn artifacts(&self) -> &AnalysisArtifacts {
        self.artifacts
    }

    /// Get mutable access to the block context.
    #[inline]
    pub fn block_context_mut(&mut self) -> &mut BlockContext<'ctx> {
        self.block_context
    }

    /// Get immutable access to the block context.
    #[inline]
    pub fn block_context(&self) -> &BlockContext<'ctx> {
        self.block_context
    }
}

impl Drop for HookContext<'_, '_> {
    fn drop(&mut self) {
        if let Some(checkpoints) = self.expression_type_checkpoints.take() {
            self.artifacts.restore_expression_type_checkpoints(checkpoints);
        }
    }
}

#[allow(clippy::field_scoped_visibility_modifiers)]
pub struct InvocationInfo<'ctx, 'ast, 'arena> {
    pub(crate) invocation: &'ctx Invocation<'ctx, 'ast, 'arena>,
}

impl<'ctx, 'ast, 'arena> InvocationInfo<'ctx, 'ast, 'arena> {
    pub(crate) fn new(invocation: &'ctx Invocation<'ctx, 'ast, 'arena>) -> Self {
        Self { invocation }
    }

    #[inline]
    #[must_use]
    pub fn get_argument(&self, index: usize, names: &[&[u8]]) -> Option<&'ast Expression<'arena>> {
        get_argument(self.invocation.arguments_source, index, names)
    }

    #[inline]
    #[must_use]
    pub fn arguments(&self) -> Vec<InvocationArgument<'ast, 'arena>> {
        self.invocation.arguments_source.get_arguments()
    }

    #[inline]
    #[must_use]
    pub fn argument_count(&self) -> usize {
        self.invocation.arguments_source.argument_count()
    }

    #[inline]
    #[must_use]
    pub fn has_no_arguments(&self) -> bool {
        self.invocation.arguments_source.is_empty()
    }

    #[inline]
    #[must_use]
    pub fn span(&self) -> Span {
        self.invocation.span
    }

    #[inline]
    #[must_use]
    pub fn inner(&self) -> &'ctx Invocation<'ctx, 'ast, 'arena> {
        self.invocation
    }

    #[inline]
    #[must_use]
    pub fn function_name(&self) -> String {
        self.invocation.target.get_function_like_identifier().map(|identifier| identifier.as_string()).unwrap_or_else(
            || {
                if self.invocation.target.is_non_closure_callable() {
                    "callable".to_string()
                } else {
                    "Closure".to_string()
                }
            },
        )
    }
}

impl HasSpan for InvocationInfo<'_, '_, '_> {
    fn span(&self) -> Span {
        self.invocation.span
    }
}

fn get_argument<'ast, 'arena>(
    call_arguments: InvocationArgumentsSource<'ast, 'arena>,
    index: usize,
    names: &[&[u8]],
) -> Option<&'ast Expression<'arena>> {
    match call_arguments {
        InvocationArgumentsSource::ArgumentList(argument_list) => {
            if argument_list
                .arguments
                .iter()
                .take(index + 1)
                .any(|argument| matches!(argument, Argument::Positional(positional) if positional.ellipsis.is_some()))
            {
                return None;
            }

            if let Some(Argument::Positional(argument)) = argument_list.arguments.get(index) {
                return Some(argument.value);
            }

            for argument in &argument_list.arguments {
                if let Argument::Named(named_argument) = argument
                    && names.contains(&named_argument.name.value)
                {
                    return Some(named_argument.value);
                }
            }

            None
        }
        InvocationArgumentsSource::PartialArgumentList(partial_argument_list)
        | InvocationArgumentsSource::AttributeArgumentList(partial_argument_list) => {
            if let Some(PartialArgument::Positional(argument)) = partial_argument_list.arguments.get(index) {
                return Some(argument.value);
            }

            for argument in &partial_argument_list.arguments {
                if let PartialArgument::Named(named_argument) = argument
                    && names.contains(&named_argument.name.value)
                {
                    return Some(named_argument.value);
                }
            }

            None
        }
        InvocationArgumentsSource::PipeInput(pipe) => {
            if index == 0 {
                Some(pipe.input)
            } else {
                None
            }
        }
        InvocationArgumentsSource::None(_) => None,
    }
}
