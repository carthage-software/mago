//! A matcher for fully qualified names. Patterns are compiled once, when the guard is created.
//!
//! # Pattern semantics
//!
//! - `*` matches one segment, or a part of one segment (`*Repository`, `My*Repository`).
//! - `**` matches any number of segments, including none.
//! - `{a,b}` matches any of its alternatives. Alternatives may nest and may contain separators.
//! - An alternative without `*` matches a namespace and the names under it when the pattern is read as a namespace
//!   or when the alternative ends with `\`, and one exact name otherwise. An empty one matches only the empty name.
//! - Names compare ASCII case-insensitively. For a constant, the last segment compares case-sensitively against an
//!   exact name or a pattern with `*`.
//! - Apart from a trailing `\` above, leading and trailing separators are ignored.

use foldhash::HashMap;
use mago_word::starts_with_ignore_case;

/// The separator for namespace segments.
pub const SEPARATOR: u8 = b'\\';

/// Patterns compiled once and looked up by their text.
#[derive(Debug)]
pub struct CompiledPatterns {
    namespaces: HashMap<Box<[u8]>, CompiledPattern>,
    symbols: HashMap<Box<[u8]>, CompiledPattern>,
}

impl CompiledPatterns {
    /// Compiles each pattern, read as a namespace if its flag is `true`.
    #[must_use]
    pub fn compile<'pattern>(patterns: impl IntoIterator<Item = (&'pattern str, bool)>) -> Self {
        let mut compiled = Self { namespaces: HashMap::default(), symbols: HashMap::default() };

        for (pattern, treat_as_namespace) in patterns {
            compiled
                .table_mut(treat_as_namespace)
                .entry(pattern.as_bytes().into())
                .or_insert_with(|| CompiledPattern::compile(pattern.as_bytes(), treat_as_namespace));
        }

        compiled
    }

    /// Returns `true` if `fqn` matches `pattern`, which must have been compiled with the same `treat_as_namespace`.
    /// A pattern that was not compiled fails a debug assertion, and is compiled for this call in release builds.
    #[must_use]
    pub fn matches(&self, fqn: &[u8], pattern: &[u8], is_constant: bool, treat_as_namespace: bool) -> bool {
        match self.table(treat_as_namespace).get(pattern) {
            Some(compiled) => compiled.is_match(fqn, is_constant),
            None => {
                debug_assert!(false, "pattern `{}` was not compiled", String::from_utf8_lossy(pattern));

                CompiledPattern::compile(pattern, treat_as_namespace).is_match(fqn, is_constant)
            }
        }
    }

    fn table(&self, treat_as_namespace: bool) -> &HashMap<Box<[u8]>, CompiledPattern> {
        if treat_as_namespace { &self.namespaces } else { &self.symbols }
    }

    fn table_mut(&mut self, treat_as_namespace: bool) -> &mut HashMap<Box<[u8]>, CompiledPattern> {
        if treat_as_namespace { &mut self.namespaces } else { &mut self.symbols }
    }
}

/// A pattern for fully qualified names.
#[derive(Debug)]
struct CompiledPattern {
    alternatives: Box<[Alternative]>,
}

/// One brace alternative of a pattern.
#[derive(Debug)]
enum Alternative {
    /// Empty once separators are trimmed: matches only the empty name.
    Empty,
    /// `App\Domain\`, or `App\Domain` read as a namespace: the namespace and the names under it.
    Namespace(Box<[u8]>),
    /// `App\Domain\User`, not read as a namespace: only this name.
    Exact(Box<[u8]>),
    /// `**`: any name.
    DoubleStar,
    /// `*`: any name without a separator.
    Star,
    /// A pattern with `*` in some segments.
    Glob(Box<[Segment]>),
}

/// One segment of a pattern with `*`.
#[derive(Debug)]
enum Segment {
    /// `**`: any number of segments, including none.
    DoubleStar,
    /// `*`: one segment.
    Star,
    /// `Domain`: one segment without `*`.
    Literal(Box<[u8]>),
    /// `*Repository`, `My*Repository`: one segment with `*` and other characters.
    Wildcard { prefix: Box<[u8]>, inner: Box<[Box<[u8]>]>, suffix: Box<[u8]> },
}

impl CompiledPattern {
    /// Compiles `pattern`, read as a namespace if `treat_as_namespace` is `true`.
    fn compile(pattern: &[u8], treat_as_namespace: bool) -> Self {
        let alternatives = expand_braces(pattern)
            .iter()
            .map(|alternative| Alternative::compile(alternative, treat_as_namespace))
            .collect();

        Self { alternatives }
    }

    /// Returns `true` if `fqn` matches any alternative of the pattern.
    ///
    /// If `is_constant` is `true`, the last segment of `fqn` is matched case-sensitively against an exact name
    /// or a pattern with `*`.
    fn is_match(&self, fqn: &[u8], is_constant: bool) -> bool {
        let fqn = trim_separator(fqn);

        self.alternatives.iter().any(|alternative| alternative.is_match(fqn, is_constant))
    }
}

impl Alternative {
    fn compile(pattern: &[u8], treat_as_namespace: bool) -> Self {
        let trimmed = trim_separator(pattern);

        if !pattern.contains(&b'*') {
            return if trimmed.is_empty() {
                Self::Empty
            } else if treat_as_namespace || pattern.last() == Some(&SEPARATOR) {
                Self::Namespace(trimmed.into())
            } else {
                Self::Exact(trimmed.into())
            };
        }

        match trimmed {
            b"**" => Self::DoubleStar,
            b"*" => Self::Star,
            _ => Self::Glob(trimmed.split(|&byte| byte == SEPARATOR).map(Segment::compile).collect()),
        }
    }

    /// Returns `true` if `fqn` matches the alternative. `fqn` must already be trimmed of separators.
    fn is_match(&self, fqn: &[u8], is_constant: bool) -> bool {
        match self {
            Self::Empty => fqn.is_empty(),
            Self::Namespace(namespace) => {
                starts_with_ignore_case(fqn, namespace)
                    && (fqn.len() == namespace.len() || fqn.get(namespace.len()) == Some(&SEPARATOR))
            }
            Self::Exact(name) if is_constant => match (rsplit_once_separator(fqn), rsplit_once_separator(name)) {
                (Some((fqn_namespace, fqn_name)), Some((namespace, name))) => {
                    fqn_namespace.eq_ignore_ascii_case(namespace) && fqn_name == name
                }
                (None, None) => fqn == name.as_ref(),
                _ => false,
            },
            Self::Exact(name) => fqn.eq_ignore_ascii_case(name),
            Self::DoubleStar => true,
            Self::Star => !fqn.contains(&SEPARATOR),
            Self::Glob(segments) => !fqn.is_empty() && match_segments(Some(fqn), segments, is_constant),
        }
    }
}

impl Segment {
    fn compile(segment: &[u8]) -> Self {
        if segment == b"**" {
            return Self::DoubleStar;
        }

        if segment == b"*" {
            return Self::Star;
        }

        if !segment.contains(&b'*') {
            return Self::Literal(segment.into());
        }

        let mut chunks = segment.split(|&byte| byte == b'*');
        let prefix = chunks.next().unwrap_or_default().into();
        let suffix = chunks.next_back().unwrap_or_default().into();
        let inner = chunks.filter(|chunk| !chunk.is_empty()).map(Into::into).collect();

        Self::Wildcard { prefix, inner, suffix }
    }

    /// Returns `true` if `part`, one segment of a name, matches this segment.
    fn is_match(&self, part: &[u8], case_sensitive: bool) -> bool {
        let eq = |left: &[u8], right: &[u8]| {
            if case_sensitive { left == right } else { left.eq_ignore_ascii_case(right) }
        };

        match self {
            Self::DoubleStar | Self::Star => true,
            Self::Literal(literal) => eq(part, literal),
            Self::Wildcard { prefix, inner, suffix } => {
                if part.len() < prefix.len() + suffix.len() {
                    return false;
                }

                let (head, rest) = part.split_at(prefix.len());
                let (mut rest, tail) = rest.split_at(rest.len() - suffix.len());
                if !eq(head, prefix) || !eq(tail, suffix) {
                    return false;
                }

                for chunk in inner {
                    let Some(position) = rest.windows(chunk.len()).position(|window| eq(window, chunk)) else {
                        return false;
                    };

                    rest = &rest[position + chunk.len()..];
                }

                true
            }
        }
    }
}

/// Returns `true` if the segments of `fqn` match `segments`. `fqn` is `None` once every segment of the name
/// is consumed.
fn match_segments(fqn: Option<&[u8]>, segments: &[Segment], is_constant: bool) -> bool {
    match (fqn.map(split_first_separator), segments.split_first()) {
        (None, None) => true,
        (_, Some((Segment::DoubleStar, rest))) => {
            rest.is_empty()
                || match_segments(fqn, rest, is_constant)
                || fqn.is_some_and(|fqn| match_segments(split_first_separator(fqn).1, segments, is_constant))
        }
        (Some((part, fqn_rest)), Some((segment, rest))) => {
            let is_last = fqn_rest.is_none() && rest.is_empty();

            segment.is_match(part, is_constant && is_last) && match_segments(fqn_rest, rest, is_constant)
        }
        _ => false,
    }
}

/// Expands brace expressions in a pattern into all possible variants.
///
/// For example, `App\{Domain,Infrastructure}\*` expands to:
/// - `App\Domain\*`
/// - `App\Infrastructure\*`
///
/// Supports nested and multiple brace groups.
fn expand_braces(pattern: &[u8]) -> Vec<Vec<u8>> {
    let Some(open) = pattern.iter().position(|&b| b == b'{') else {
        return vec![pattern.to_vec()];
    };

    let mut depth = 0i32;
    let mut close = None;
    for (i, &b) in pattern[open..].iter().enumerate() {
        match b {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + i);
                    break;
                }
            }
            _ => {}
        }
    }

    let Some(close) = close else {
        return vec![pattern.to_vec()];
    };

    let prefix = &pattern[..open];
    let suffix = &pattern[close + 1..];
    let alternatives = &pattern[open + 1..close];

    let mut parts: Vec<&[u8]> = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, &b) in alternatives.iter().enumerate() {
        match b {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b',' if depth == 0 => {
                parts.push(&alternatives[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }

    parts.push(&alternatives[start..]);

    let mut results = Vec::with_capacity(parts.len());
    for part in parts {
        let mut expanded = Vec::with_capacity(prefix.len() + part.len() + suffix.len());
        expanded.extend_from_slice(prefix);
        expanded.extend_from_slice(part);
        expanded.extend_from_slice(suffix);
        results.extend(expand_braces(&expanded));
    }

    results
}

fn trim_separator(s: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = s.len();
    while start < end && s[start] == SEPARATOR {
        start += 1;
    }
    while end > start && s[end - 1] == SEPARATOR {
        end -= 1;
    }
    &s[start..end]
}

fn split_first_separator(s: &[u8]) -> (&[u8], Option<&[u8]>) {
    match s.iter().position(|&b| b == SEPARATOR) {
        Some(position) => (&s[..position], Some(&s[position + 1..])),
        None => (s, None),
    }
}

fn rsplit_once_separator(s: &[u8]) -> Option<(&[u8], &[u8])> {
    let pos = s.iter().rposition(|&b| b == SEPARATOR)?;
    Some((&s[..pos], &s[pos + 1..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(fqn: &[u8], pattern: &[u8], is_constant: bool, treat_as_namespace: bool) -> bool {
        CompiledPattern::compile(pattern, treat_as_namespace).is_match(fqn, is_constant)
    }

    #[test]
    fn test_exact_match() {
        assert!(matches(b"App\\User", b"App\\User", false, false));
        assert!(matches(b"App\\User", b"app\\user", false, false));
        assert!(!matches(b"App\\User", b"App\\Role", false, false));
    }

    #[test]
    fn test_exact_match_constant() {
        assert!(matches(b"App\\USER", b"App\\USER", true, false));
        assert!(matches(b"App\\USER", b"app\\USER", true, false));
        assert!(!matches(b"App\\USER", b"App\\User", true, false));
        assert!(!matches(b"App\\User", b"App\\Role", true, false));
    }

    #[test]
    fn test_single_wildcard() {
        assert!(matches(b"App\\User", b"App\\*", false, false));
        assert!(matches(b"App\\Role", b"App\\*", false, false));
        assert!(!matches(b"App\\User\\Profile", b"App\\*", false, false));
        assert!(matches(b"App\\User\\Profile", b"App\\User\\*", false, false));
        assert!(matches(b"App\\User", b"*\\User", false, false));
        assert!(!matches(b"App\\User", b"*\\Role", false, false));
    }

    #[test]
    fn test_double_wildcard() {
        assert!(matches(b"App\\User", b"App\\**", false, false));
        assert!(matches(b"App\\User\\Role", b"App\\**", false, false));
        assert!(matches(b"App\\User\\Role\\Permission", b"App\\**", false, false));
        assert!(!matches(b"Domain\\User", b"App\\**", false, false));

        assert!(matches(b"User\\Role", b"**\\Role", false, false));
        assert!(matches(b"App\\User\\Role", b"**\\Role", false, false));
        assert!(!matches(b"App\\User\\Roles", b"**\\Role", false, false));

        assert!(matches(b"App\\Services\\Notifier", b"App\\**\\Notifier", false, false));
        assert!(matches(b"App\\Notifier", b"App\\**\\Notifier", false, false));
        assert!(matches(b"App\\Domain\\Services\\Notifier", b"App\\**\\Services\\**", false, false));
    }

    #[test]
    fn test_partial_wildcard_segment() {
        assert!(matches(b"UserRepository", b"*Repository", false, false));
        assert!(matches(b"DoctrineUserRepository", b"*Repository", false, false));
        assert!(!matches(b"UserRepository", b"*Repo", false, false));

        assert!(matches(b"UserModel", b"User*", false, false));
        assert!(matches(b"User", b"User*", false, false));
        assert!(!matches(b"RoleModel", b"User*", false, false));

        assert!(matches(b"JsonUserRepository", b"*User*", false, false));
        assert!(matches(b"UserRepository", b"*User*", false, false));
        assert!(matches(b"UserModel", b"*User*", false, false));

        assert!(matches(b"MyUserRepository", b"My*Repository", false, false));
        assert!(matches(b"MyOtherRepository", b"My*Repository", false, false));
    }

    #[test]
    fn test_partial_wildcard_with_case() {
        assert!(!matches(b"USER_REPOSITORY", b"*Repository", true, false));
        assert!(matches(b"USER_REPOSITORY", b"*REPOSITORY", true, false));
        assert!(!matches(b"USER_REPOSITORY", b"*repository", true, false));
        assert!(matches(b"USER_REPOSITORY", b"*repository", false, false));
    }

    #[test]
    fn test_constant_with_wildcard() {
        assert!(matches(b"App\\USER", b"App\\*", true, false));
        assert!(matches(b"App\\Services\\USER", b"App\\**\\*", true, false));
        assert!(matches(b"App\\Services\\USER", b"App\\**\\USER", true, false));
        assert!(!matches(b"App\\Services\\USER", b"App\\**\\User", true, false));
    }

    #[test]
    fn test_edge_cases() {
        assert!(matches(b"User", b"*", false, false));
        assert!(!matches(b"App\\User", b"*", false, false));
        assert!(matches(b"App\\User", b"**", false, false));
        assert!(matches(b"", b"", false, false));
        assert!(!matches(b"A", b"", false, false));
        assert!(!matches(b"", b"A", false, false));
        assert!(matches(b"A", b"A", false, false));
        assert!(matches(b"\\App\\User\\", b"App\\User", false, false));
        assert!(matches(b"App\\User", b"\\App\\User\\", false, false));
    }

    #[test]
    fn test_empty_segments_and_repeated_wildcards() {
        for (name, pattern, is_constant, expected) in [
            (b"A\\\\B".as_slice(), b"A\\*\\B".as_slice(), false, true),
            (b"A\\\\B", b"A\\B", false, false),
            (b"A\\B", b"A\\**\\**\\B", false, true),
            (b"A\\B\\C\\B", b"A\\**\\B", false, true),
            (b"A\\B\\C", b"A\\**\\B", false, false),
            (b"A\\USER", b"a\\**\\USER", true, true),
            (b"A\\USER", b"a\\**\\User", true, false),
            (b"PrefixMiddleSuffix", b"Prefix**Middle***Suffix", false, true),
            (b"PrefixSuffixMiddle", b"Prefix**Middle***Suffix", false, false),
            (b"PrefixSuffix", b"Prefix**Suffix", false, true),
            (b"Prefix", b"Prefix*Prefix", false, false),
        ] {
            assert_eq!(matches(name, pattern, is_constant, false), expected, "{name:?} against {pattern:?}");
        }
    }

    #[test]
    fn test_complex_middle_wildcard() {
        assert!(matches(b"A\\B\\C\\D", b"A\\**\\D", false, false));
        assert!(matches(b"A\\D", b"A\\**\\D", false, false));
        assert!(!matches(b"A\\B\\C\\E", b"A\\**\\D", false, false));
        assert!(matches(b"A\\B\\C\\D\\E", b"A\\**\\D\\**", false, false));
    }

    #[test]
    fn test_namespace_match() {
        assert!(matches(b"App\\Domain\\User", b"App\\", false, false));
        assert!(matches(b"App\\Domain\\User", b"App\\Domain\\", false, false));
        assert!(!matches(b"Apples\\Domain\\User", b"App\\", false, false));
        assert!(matches(b"App", b"App\\", false, false));
        assert!(matches(b"App\\", b"App\\", false, false));
        assert!(!matches(b"App", b"Application\\", false, false));
    }

    #[test]
    fn test_brace_expansion() {
        assert!(matches(b"App\\Domain\\User", b"App\\{Domain,Infrastructure}\\User", false, false));
        assert!(matches(b"App\\Infrastructure\\User", b"App\\{Domain,Infrastructure}\\User", false, false));
        assert!(!matches(b"App\\Application\\User", b"App\\{Domain,Infrastructure}\\User", false, false));
    }

    #[test]
    fn test_brace_expansion_namespace() {
        assert!(matches(b"App\\Gateway\\DTO\\Foo", b"App\\Gateway\\{DTO,Doctrine}\\", false, false));
        assert!(matches(b"App\\Gateway\\Doctrine\\Bar", b"App\\Gateway\\{DTO,Doctrine}\\", false, false));
        assert!(!matches(b"App\\Gateway\\Service\\Baz", b"App\\Gateway\\{DTO,Doctrine}\\", false, false));
    }

    #[test]
    fn test_brace_expansion_with_wildcards() {
        assert!(matches(b"App\\Domain\\UserRepository", b"App\\{Domain,Infrastructure}\\*Repository", false, false));
        assert!(matches(
            b"App\\Infrastructure\\OrderRepository",
            b"App\\{Domain,Infrastructure}\\*Repository",
            false,
            false
        ));
        assert!(!matches(
            b"App\\Application\\UserRepository",
            b"App\\{Domain,Infrastructure}\\*Repository",
            false,
            false
        ));
    }

    #[test]
    fn test_brace_expansion_multiple_groups() {
        assert!(matches(b"App\\Domain\\User\\Query", b"App\\{Domain,Infrastructure}\\{User,Order}\\*", false, false));
        assert!(matches(
            b"App\\Infrastructure\\Order\\Command",
            b"App\\{Domain,Infrastructure}\\{User,Order}\\*",
            false,
            false
        ));
        assert!(!matches(
            b"App\\Domain\\Product\\Query",
            b"App\\{Domain,Infrastructure}\\{User,Order}\\*",
            false,
            false
        ));
    }

    #[test]
    fn test_brace_expansion_single_alternative() {
        assert!(matches(b"App\\Domain\\User", b"App\\{Domain}\\User", false, false));
    }

    #[test]
    fn test_unclosed_brace_does_not_expand() {
        assert!(!matches(b"App\\Foo", b"App\\{Foo", false, false));
        assert!(!matches(b"App\\Foo", b"App\\{Foo", false, true));
        assert!(!matches(b"App\\Foo\\Bar", b"App\\{Foo*", false, false));
        assert!(!matches(b"App\\Foo\\Bar", b"App\\{Foo,Bar}\\{", false, false));
    }

    #[test]
    fn test_no_braces_unchanged() {
        assert!(matches(b"App\\User", b"App\\User", false, false));
        assert!(matches(b"App\\User", b"App\\*", false, false));
    }

    #[test]
    fn test_expand_braces_fn() {
        assert_eq!(expand_braces(b"A\\{B,C}\\D"), vec![b"A\\B\\D".to_vec(), b"A\\C\\D".to_vec()]);
        assert_eq!(expand_braces(b"no-braces"), vec![b"no-braces".to_vec()]);
        assert_eq!(expand_braces(b"{A,B}"), vec![b"A".to_vec(), b"B".to_vec()]);
        assert_eq!(
            expand_braces(b"{A,B}\\{C,D}"),
            vec![b"A\\C".to_vec(), b"A\\D".to_vec(), b"B\\C".to_vec(), b"B\\D".to_vec()]
        );
    }

    #[test]
    fn test_whole_pattern_wildcards() {
        assert!(matches(b"", b"**", false, false));
        assert!(matches(b"", b"*", false, false));
        assert!(!matches(b"", b"App\\*", false, false));
    }

    #[test]
    fn test_namespace_mode_does_not_apply_to_wildcard_patterns() {
        assert!(matches(b"App\\User", b"App", false, true));
        assert!(!matches(b"App\\User\\Role", b"App\\*", false, true));
        assert!(!matches(b"App\\User", b"*", false, true));
    }

    #[test]
    fn test_brace_expansion_with_separators() {
        assert!(matches(b"App\\Domain\\Model\\User", b"App\\{Domain\\Model,Services}\\*", false, false));
        assert!(matches(b"App\\Services\\Mailer", b"App\\{Domain\\Model,Services}\\*", false, false));
        assert!(!matches(b"App\\Domain\\User", b"App\\{Domain\\Model,Services}\\*", false, false));
    }

    #[test]
    fn test_brace_expansion_nested() {
        assert!(matches(b"App\\Domain\\User\\Created", b"App\\{Domain\\{User,Order},Infrastructure}\\*", false, false));
        assert!(matches(b"App\\Domain\\Order\\Placed", b"App\\{Domain\\{User,Order},Infrastructure}\\*", false, false));
        assert!(matches(
            b"App\\Infrastructure\\Mailer",
            b"App\\{Domain\\{User,Order},Infrastructure}\\*",
            false,
            false
        ));
        assert!(!matches(b"App\\Domain\\Invoice", b"App\\{Domain\\{User,Order},Infrastructure}\\*", false, false));
    }

    #[test]
    fn test_compiled_patterns_keep_namespace_and_symbol_readings_apart() {
        let patterns = CompiledPatterns::compile([("App\\Domain", true), ("App\\Domain", false)]);
        assert!(patterns.matches(b"App\\Domain\\User", b"App\\Domain", false, true));
        assert!(!patterns.matches(b"App\\Domain\\User", b"App\\Domain", false, false));
        assert!(patterns.matches(b"App\\Domain", b"App\\Domain", false, false));
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "was not compiled")]
    fn test_uncompiled_pattern_fails_debug_assertion() {
        let patterns = CompiledPatterns::compile([("App\\Domain", true)]);
        let _ = patterns.matches(b"App\\Domain\\User", b"App\\Domain", false, false);
    }
}
