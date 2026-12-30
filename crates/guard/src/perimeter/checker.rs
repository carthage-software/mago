use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Identifier;

use crate::SymbolTable;
use crate::context::GuardContext;
use crate::matcher::CompiledPatterns;
use crate::path::NamespacePath;
use crate::path::Path;
use crate::path::SymbolSelector;
use crate::report::breach::BoundaryBreach;
use crate::report::breach::BreachReason;
use crate::report::breach::BreachVector;
use crate::settings::DependencyRestriction;
use crate::settings::PermittedDependency;
use crate::settings::PermittedDependencyKind;
use crate::settings::Settings;

/// Checks a symbol usage and reports violations.
///
/// # Arguments
///
/// * `ctx` - The guard context
/// * `target_fqn` - The fully qualified name being used
/// * `target_type` - The type of symbol being used
/// * `usage_kind` - The kind of usage
/// * `span` - The span of the usage in the source code
pub fn check_usage(
    ctx: &mut GuardContext<'_, '_>,
    dependency_fqn: &[u8],
    dependency_kind: PermittedDependencyKind,
    vector: BreachVector,
    span: Span,
) {
    if let Some(breach) = find_breach(ctx, dependency_fqn, dependency_kind, vector, span) {
        ctx.boundary_breaches.push(breach);
    }
}

pub fn check_fallback_usage(
    ctx: &mut GuardContext<'_, '_>,
    name: &Identifier<'_>,
    dependency_kind: PermittedDependencyKind,
    vector: BreachVector,
) {
    let Some(fqn) = ctx.try_lookup_name(name) else {
        return;
    };

    let breach = find_breach(ctx, fqn, dependency_kind, vector, name.span()).and_then(|breach| {
        let is_built_in = match dependency_kind {
            PermittedDependencyKind::Constant => ctx.symbols.is_built_in_constant(name.value()),
            _ => ctx.symbols.is_built_in_function(name.value()),
        };
        let falls_back = name.is_local() && !ctx.resolved_names.is_imported(name) && is_built_in;
        if falls_back { find_breach(ctx, name.value(), dependency_kind, vector, name.span()) } else { Some(breach) }
    });

    ctx.boundary_breaches.extend(breach);
}

/// Returns the boundary breach when a usage violates the configured perimeter.
fn find_breach(
    ctx: &GuardContext<'_, '_>,
    target_fqn: &[u8],
    dependency_kind: PermittedDependencyKind,
    vector: BreachVector,
    span: Span,
) -> Option<BoundaryBreach> {
    let breach = |reason, explanation| BoundaryBreach {
        source_namespace: ctx.get_current_namespace().to_vec(),
        dependency_fqn: target_fqn.to_vec(),
        dependency_kind,
        vector,
        span,
        reason,
        explanation,
    };

    if let Some(restriction) = ctx.settings.perimeter.restrictions.iter().find(|restriction| {
        violates_restriction(ctx.patterns, restriction, ctx.get_current_namespace(), target_fqn, dependency_kind)
    }) {
        return Some(breach(
            BreachReason::ForbiddenByRestriction { dependency: restriction.dependency.clone() },
            restriction.reason.clone(),
        ));
    }

    let rule = ctx
        .settings
        .perimeter
        .rules
        .iter()
        .filter_map(|rule| {
            let specificity = match &rule.namespace {
                NamespacePath::Global if ctx.get_current_namespace().is_empty() => 0,
                NamespacePath::Specific(rule_namespace)
                    if ctx.patterns.matches(ctx.get_current_namespace(), rule_namespace.as_bytes(), false, true) =>
                {
                    rule_namespace.len()
                }
                _ => return None,
            };

            Some((rule, specificity))
        })
        .max_by_key(|(_, specificity)| *specificity)
        .map(|(rule, _)| rule);

    if let Some(rule) = rule {
        for allowed in &rule.permit {
            match allowed {
                PermittedDependency::Dependency(path) => {
                    if is_path_allowed(ctx.patterns, ctx.symbols, ctx.settings, path, &rule.namespace, target_fqn) {
                        return None;
                    }
                }
                PermittedDependency::DependencyOfKind { path, kinds } => {
                    if kinds.contains(&dependency_kind)
                        && is_path_allowed(ctx.patterns, ctx.symbols, ctx.settings, path, &rule.namespace, target_fqn)
                    {
                        return None;
                    }
                }
            }
        }
    }

    if !ctx.settings.perimeter.layering.is_empty() {
        let source_layer_index = get_layer_index(ctx.patterns, ctx.get_current_namespace(), ctx.settings);
        let target_layer_index = get_layer_index(ctx.patterns, target_fqn, ctx.settings);

        if let (Some(src_idx), Some(tgt_idx)) = (source_layer_index, target_layer_index) {
            if src_idx >= tgt_idx {
                return None;
            }
            return Some(breach(
                BreachReason::Layering {
                    source_layer: ctx.settings.perimeter.layering[src_idx].clone(),
                    target_layer: ctx.settings.perimeter.layering[tgt_idx].clone(),
                },
                ctx.settings.perimeter.layering_reason.clone(),
            ));
        }
    }

    match rule {
        None if ctx.settings.perimeter.rules.is_empty() && ctx.settings.perimeter.layering.is_empty() => None,
        None => Some(breach(BreachReason::NoMatchingRule, None)),
        Some(rule) => Some(breach(
            BreachReason::ForbiddenByRule { rule_namespaces: vec![rule.namespace.clone()] },
            rule.reason.clone(),
        )),
    }
}

fn matches_source_namespace(patterns: &CompiledPatterns, namespace: &[u8], pattern: &str) -> bool {
    if pattern.eq_ignore_ascii_case("@global") {
        namespace.is_empty()
    } else {
        patterns.matches(namespace, pattern.as_bytes(), false, true)
    }
}

fn violates_restriction(
    patterns: &CompiledPatterns,
    restriction: &DependencyRestriction,
    source_namespace: &[u8],
    target_fqn: &[u8],
    dependency_kind: PermittedDependencyKind,
) -> bool {
    if (!restriction.kinds.is_empty() && !restriction.kinds.contains(&dependency_kind))
        || !matches_selector(patterns, target_fqn, &restriction.dependency)
        || restriction.not_dependency.iter().any(|excluded| matches_selector(patterns, target_fqn, excluded))
    {
        return false;
    }

    let explicitly_denied =
        restriction.deny_from.iter().any(|pattern| matches_source_namespace(patterns, source_namespace, pattern));
    let allowed = restriction.allow_from.is_empty()
        || restriction.allow_from.iter().any(|pattern| matches_source_namespace(patterns, source_namespace, pattern));

    explicitly_denied || !allowed
}

fn matches_selector(patterns: &CompiledPatterns, target_fqn: &[u8], selector: &SymbolSelector) -> bool {
    match selector {
        SymbolSelector::Namespace(namespace) => match namespace {
            NamespacePath::Global => !target_fqn.contains(&b'\\'),
            NamespacePath::Specific(pattern) => patterns.matches(target_fqn, pattern.as_bytes(), false, true),
        },
        SymbolSelector::Symbol(symbol) => target_fqn.eq_ignore_ascii_case(symbol.as_bytes()),
        SymbolSelector::Pattern(pattern) => patterns.matches(target_fqn, pattern.as_bytes(), false, false),
    }
}

fn get_layer_index(patterns: &CompiledPatterns, namespace: &[u8], settings: &Settings) -> Option<usize> {
    for (i, layer_namespace) in settings.perimeter.layering.iter().enumerate() {
        match layer_namespace {
            NamespacePath::Global if namespace.is_empty() => {
                return Some(i);
            }
            NamespacePath::Specific(ns) if patterns.matches(namespace, ns.as_bytes(), false, true) => {
                return Some(i);
            }
            _ => {}
        }
    }

    None
}

/// Checks if a target FQN is allowed based on a specific path configuration.
fn is_path_allowed(
    patterns: &CompiledPatterns,
    symbols: &dyn SymbolTable,
    settings: &Settings,
    path: &Path,
    rule_namespace: &NamespacePath,
    target_fqn: &[u8],
) -> bool {
    match path {
        Path::All => true,
        Path::Native => symbols.is_built_in(target_fqn),
        Path::Self_ => match rule_namespace {
            NamespacePath::Global => !target_fqn.contains(&b'\\'),
            NamespacePath::Specific(namespace) => patterns.matches(target_fqn, namespace.as_bytes(), false, true),
        },
        Path::Layer(layer_name) => settings.perimeter.layers.get(layer_name).is_some_and(|layer_patterns| {
            layer_patterns
                .iter()
                .any(|pattern| is_path_allowed(patterns, symbols, settings, pattern, rule_namespace, target_fqn))
        }),
        Path::Selector(selector) => matches_selector(patterns, target_fqn, selector),
    }
}
