use mago_database::file::File as MagoFile;
use mago_names::kind::NameKind;
use mago_php_version::PHPVersion;
use mago_syntax::token::Token;
use mago_syntax::token::TokenKind;

use crate::call_analysis::cursor::is_member_operator;
use crate::file_analysis::FileAnalysis;
use crate::lookup;
use crate::semantic_index::ScopeKind;

use super::native_type_context;

#[derive(Debug, Clone, Copy)]
pub(super) enum NameIntent {
    Declaration,
    DeclarationKeyword,
    Expression,
    Type,
    NativeType(native_type_context::NativeTypeContext),
    Instantiation,
    ClassExtends,
    Interface,
    Trait,
    Import(NameKind),
}

impl NameIntent {
    pub(super) fn includes(self, kind: NameKind) -> bool {
        match self {
            Self::Declaration | Self::DeclarationKeyword => false,
            Self::Expression => true,
            Self::Import(import) => import == kind,
            _ => kind == NameKind::Default,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Context<'a> {
    Variable { prefix: &'a [u8] },
    InstanceMember { receiver_end: u32, prefix: &'a [u8], static_access: bool },
    StaticMember { class: &'a [u8], prefix: &'a [u8] },
    Qualified { qualifier: &'a [u8], prefix: &'a [u8], intent: NameIntent },
    Bare { prefix: &'a [u8], intent: NameIntent },
}

/// Closures keep their enclosing class scope; named functions do not.
pub(super) fn has_class_scope(analysis: &FileAnalysis, offset: u32) -> bool {
    let Some(mut scope) = analysis.semantic().scope_at(offset) else { return true };
    loop {
        match scope.kind {
            ScopeKind::Function => return false,
            ScopeKind::Method | ScopeKind::PropertyHook | ScopeKind::File => return true,
            ScopeKind::Closure | ScopeKind::ArrowFunction => {}
        }
        let Some(parent) = scope.parent else { return true };
        scope = &analysis.semantic().scopes[parent as usize];
    }
}

pub(super) fn classify<'a>(
    file: &MagoFile,
    tokens: &'a [Token<'a>],
    offset: u32,
    version: PHPVersion,
) -> Option<Context<'a>> {
    let first = tokens.partition_point(|token| lookup::token_end(token) < offset);
    let current = tokens[first..]
        .iter()
        .take_while(|token| token.start.offset <= offset)
        .position(|token| !lookup::is_trivia(token.kind));
    let Some(current_idx) = current.map(|index| first + index) else {
        return classify_after_punctuation(file, tokens, offset, version);
    };

    let cur = &tokens[current_idx];
    let prev_idx = lookup::previous(tokens, current_idx);
    let prev = prev_idx.map(|j| tokens[j].kind);
    let typed = &cur.value[..(offset - cur.start.offset) as usize];
    if prev == Some(TokenKind::ColonColon)
        && let Some(prev_idx) = prev_idx
    {
        return static_member(tokens, prev_idx, typed);
    }

    if cur.kind == TokenKind::Variable {
        return Some(Context::Variable { prefix: typed.get(1..).unwrap_or_default() });
    }

    let cursor_at_end_of_cur = typed.len() == cur.value.len();
    if cursor_at_end_of_cur {
        match cur.kind {
            TokenKind::Dollar => return Some(Context::Variable { prefix: b"" }),
            TokenKind::MinusGreaterThan | TokenKind::QuestionMinusGreaterThan => {
                return instance_member(tokens, current_idx, b"");
            }
            TokenKind::ColonColon => return static_member(tokens, current_idx, b""),
            _ => {}
        }
    }

    if matches!(prev, Some(TokenKind::MinusGreaterThan) | Some(TokenKind::QuestionMinusGreaterThan))
        && let Some(prev_idx) = prev_idx
    {
        let prefix: &[u8] = if cur.kind.is_identifier_maybe_reserved() { typed } else { b"" };
        return instance_member(tokens, prev_idx, prefix);
    }

    Some(match cur.kind {
        TokenKind::Class
        | TokenKind::Interface
        | TokenKind::Trait
        | TokenKind::Enum
        | TokenKind::Function
        | TokenKind::Const
        | TokenKind::Case
            if super::snippets::has_declaration(tokens, offset, version) =>
        {
            Context::Bare { prefix: typed, intent: NameIntent::DeclarationKeyword }
        }
        kind if kind.is_identifier_maybe_reserved() => {
            Context::Bare { prefix: typed, intent: name_intent(tokens, current_idx, version) }
        }
        TokenKind::QualifiedIdentifier | TokenKind::FullyQualifiedIdentifier => match rsplit_once_byte(typed, b'\\') {
            Some((qual, last)) => {
                Context::Qualified { qualifier: qual, prefix: last, intent: name_intent(tokens, current_idx, version) }
            }
            None => Context::Bare { prefix: typed, intent: name_intent(tokens, current_idx, version) },
        },
        TokenKind::NamespaceSeparator => match prev_idx.map(|j| &tokens[j]) {
            Some(name)
                if matches!(
                    name.kind,
                    TokenKind::Identifier | TokenKind::QualifiedIdentifier | TokenKind::FullyQualifiedIdentifier
                ) =>
            {
                Context::Qualified {
                    qualifier: name.value,
                    prefix: b"",
                    intent: name_intent(tokens, prev_idx.unwrap_or(current_idx), version),
                }
            }
            _ => Context::Qualified { qualifier: b"", prefix: b"", intent: name_intent(tokens, current_idx, version) },
        },
        _ => Context::Bare {
            prefix: b"",
            intent: name_intent(tokens, current_idx + usize::from(cursor_at_end_of_cur), version),
        },
    })
}

pub(super) fn name_intent(tokens: &[Token<'_>], before: usize, version: PHPVersion) -> NameIntent {
    let mut list = false;
    for (index, token) in tokens[..before].iter().enumerate().rev() {
        if lookup::is_trivia(token.kind) {
            continue;
        }
        match token.kind {
            TokenKind::Class | TokenKind::Interface | TokenKind::Trait | TokenKind::Enum | TokenKind::Function => {
                return NameIntent::Declaration;
            }
            TokenKind::Case if super::snippets::in_enum_body(tokens, token.start.offset) => {
                return NameIntent::Declaration;
            }
            TokenKind::New if !list => return NameIntent::Instantiation,
            TokenKind::Instanceof if !list => return NameIntent::Type,
            TokenKind::Implements => return NameIntent::Interface,
            TokenKind::Use | TokenKind::Insteadof => return NameIntent::Trait,
            TokenKind::Extends => {
                let interface = tokens[..index]
                    .iter()
                    .rev()
                    .find(|token| {
                        matches!(
                            token.kind,
                            TokenKind::Interface | TokenKind::Class | TokenKind::LeftBrace | TokenKind::Semicolon
                        )
                    })
                    .is_some_and(|token| token.kind == TokenKind::Interface);
                return if interface { NameIntent::Interface } else { NameIntent::ClassExtends };
            }
            TokenKind::Comma => list = true,
            TokenKind::Identifier
            | TokenKind::QualifiedIdentifier
            | TokenKind::FullyQualifiedIdentifier
            | TokenKind::NamespaceSeparator
            | TokenKind::Ampersand => {}
            _ => break,
        }
    }
    let Some(context) = native_type_context::detect(tokens, before) else { return NameIntent::Expression };
    if context.position == native_type_context::Position::Constant {
        let declaration = &tokens[context.start_token - 1];
        let previous = tokens[context.start_token..before].iter().rev().find(|token| !lookup::is_trivia(token.kind));
        // A complete hint or a grouped declaration needs a new constant name.
        if version < PHPVersion::PHP83
            || !super::snippets::in_class_body(tokens, declaration.start.offset)
            || previous.is_some_and(|token| {
                token.kind.is_identifier_maybe_reserved()
                    || matches!(
                        token.kind,
                        TokenKind::QualifiedIdentifier
                            | TokenKind::FullyQualifiedIdentifier
                            | TokenKind::RightParenthesis
                            | TokenKind::Comma
                    )
            })
        {
            return NameIntent::Declaration;
        }
    }
    NameIntent::NativeType(context)
}

fn rsplit_once_byte(s: &[u8], byte: u8) -> Option<(&[u8], &[u8])> {
    memchr::memrchr(byte, s).map(|i| (&s[..i], &s[i + 1..]))
}

fn classify_after_punctuation<'a>(
    file: &MagoFile,
    tokens: &'a [Token<'a>],
    offset: u32,
    version: PHPVersion,
) -> Option<Context<'a>> {
    if offset.checked_sub(1).and_then(|index| file.contents.get(index as usize)) == Some(&b'$') {
        return Some(Context::Variable { prefix: b"" });
    }

    let before = tokens.partition_point(|token| lookup::token_end(token) <= offset);
    let Some(prev_idx) = lookup::previous(tokens, before) else {
        return Some(Context::Bare { prefix: b"", intent: NameIntent::Expression });
    };

    match tokens[prev_idx].kind {
        TokenKind::MinusGreaterThan | TokenKind::QuestionMinusGreaterThan => instance_member(tokens, prev_idx, b""),
        TokenKind::ColonColon => static_member(tokens, prev_idx, b""),
        _ => Some(Context::Bare { prefix: b"", intent: name_intent(tokens, prev_idx + 1, version) }),
    }
}

fn instance_member<'a>(tokens: &[Token<'_>], arrow_idx: usize, prefix: &'a [u8]) -> Option<Context<'a>> {
    let receiver_end = lookup::token_end(&tokens[lookup::previous(tokens, arrow_idx)?]);
    Some(Context::InstanceMember { receiver_end, prefix, static_access: false })
}

fn static_member<'a>(tokens: &'a [Token<'a>], colon_idx: usize, prefix: &'a [u8]) -> Option<Context<'a>> {
    let index = lookup::previous(tokens, colon_idx)?;
    let receiver = &tokens[index];
    let member = receiver.kind.is_identifier_maybe_reserved()
        && lookup::previous(tokens, index).is_some_and(|index| is_member_operator(tokens[index].kind));
    match receiver.kind {
        TokenKind::Self_
        | TokenKind::Static
        | TokenKind::Parent
        | TokenKind::Identifier
        | TokenKind::QualifiedIdentifier
        | TokenKind::FullyQualifiedIdentifier
            if !member =>
        {
            Some(Context::StaticMember { class: receiver.value, prefix })
        }
        TokenKind::Variable | TokenKind::RightParenthesis | TokenKind::RightBracket => {
            Some(Context::InstanceMember { receiver_end: lookup::token_end(receiver), prefix, static_access: true })
        }
        _ => member.then(|| Context::InstanceMember {
            receiver_end: lookup::token_end(receiver),
            prefix,
            static_access: true,
        }),
    }
}
