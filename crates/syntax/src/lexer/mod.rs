#![allow(clippy::unreachable)]

use core::hint::unreachable_unchecked;

use std::collections::VecDeque;
use std::fmt::Debug;

use memchr::memchr2;
use memchr::memmem;

/// Lookup table for single-character tokens that are ALWAYS single-char
/// (i.e., they can never be part of a multi-character token).
/// Maps byte -> Option<TokenKind>
const SIMPLE_TOKEN_TABLE: [Option<TokenKind>; 256] = {
    let mut table: [Option<TokenKind>; 256] = [None; 256];
    table[b';' as usize] = Some(TokenKind::Semicolon);
    table[b',' as usize] = Some(TokenKind::Comma);
    table[b')' as usize] = Some(TokenKind::RightParenthesis);
    table[b'[' as usize] = Some(TokenKind::LeftBracket);
    table[b']' as usize] = Some(TokenKind::RightBracket);
    table[b'{' as usize] = Some(TokenKind::LeftBrace);
    table[b'}' as usize] = Some(TokenKind::RightBrace);
    table[b'~' as usize] = Some(TokenKind::Tilde);
    table[b'@' as usize] = Some(TokenKind::At);
    table
};

/// Lookup table for identifier start characters (a-z, A-Z, _, 0x80-0xFF)
const IDENT_START_TABLE: [bool; 256] = {
    let mut table = [false; 256];
    let mut i = 0usize;
    while i < 256 {
        table[i] = matches!(i as u8, b'a'..=b'z' | b'A'..=b'Z' | b'_' | 0x80..=0xFF);
        i += 1;
    }

    table
};

use mago_database::file::FileId;
use mago_database::file::HasFileId;
use mago_span::Position;
use mago_syntax_core::float_exponent;
use mago_syntax_core::float_separator;
use mago_syntax_core::input::Input;
use mago_syntax_core::number_sign;
use mago_syntax_core::start_of_binary_number;
use mago_syntax_core::start_of_float_number;
use mago_syntax_core::start_of_hexadecimal_number;
use mago_syntax_core::start_of_identifier;
use mago_syntax_core::start_of_number;
use mago_syntax_core::start_of_octal_number;
use mago_syntax_core::start_of_octal_or_float_number;
use mago_syntax_core::utils::is_part_of_identifier;
use mago_syntax_core::utils::is_start_of_identifier;
use mago_syntax_core::utils::read_digits_of_base;

use crate::error::SyntaxError;
use crate::lexer::internal::mode::HaltStage;
use crate::lexer::internal::mode::Interpolation;
use crate::lexer::internal::mode::LexerMode;
use crate::lexer::internal::utils::NumberKind;
use crate::settings::LexerSettings;
use crate::token::DocumentKind;
use crate::token::Token;
use crate::token::TokenKind;

mod internal;

/// The `Lexer` struct is responsible for tokenizing input source code into discrete tokens
/// based on PHP language syntax. It is designed to work with PHP code from version 7.0 up to 8.4.
///
/// The lexer reads through the provided input and processes it accordingly.
///
/// It identifies PHP-specific tokens, including operators, keywords, comments, strings, and other syntax elements,
/// and produces a sequence of [`Token`] objects that are used in further stages of compilation or interpretation.
///
/// The lexer is designed to be used in a streaming fashion, where it reads the input source code in chunks
/// and produces tokens incrementally. This allows for efficient processing of large source files and
/// minimizes memory usage.
#[derive(Debug, Clone)]
pub struct Lexer<'input> {
    input: Input<'input>,
    settings: LexerSettings,
    mode: LexerMode<'input>,
    interpolating: bool,
    brace_interpolating: bool,
    var_offset_depth: u32,
    expect_string_varname: bool,
    interpolation_depth: u16,
    object_operator_end: Option<u32>,
    buffer: VecDeque<Token<'input>>,
}

impl<'input> Lexer<'input> {
    /// Nested interpolations recurse through `advance`; keep enough stack headroom for debug builds.
    const MAX_INTERPOLATION_DEPTH: u16 = 64;

    /// Creates a new `Lexer` instance.
    ///
    /// # Parameters
    ///
    /// - `input`: The input source code to tokenize.
    /// - `settings`: The lexer settings.
    ///
    /// # Returns
    ///
    /// A new `Lexer` instance that reads from the provided byte slice.
    #[must_use]
    pub fn new(input: Input<'input>, settings: LexerSettings) -> Lexer<'input> {
        Lexer {
            input,
            settings,
            mode: LexerMode::Inline,
            interpolating: false,
            brace_interpolating: false,
            var_offset_depth: 0,
            expect_string_varname: false,
            interpolation_depth: 0,
            object_operator_end: None,
            buffer: VecDeque::new(),
        }
    }

    /// Creates a new `Lexer` instance for parsing a script block.
    ///
    /// # Parameters
    ///
    /// - `input`: The input source code to tokenize.
    /// - `settings`: The lexer settings.
    ///
    /// # Returns
    ///
    /// A new `Lexer` instance that reads from the provided byte slice.
    #[must_use]
    pub fn scripting(input: Input<'input>, settings: LexerSettings) -> Lexer<'input> {
        Lexer {
            input,
            settings,
            mode: LexerMode::Script,
            interpolating: false,
            brace_interpolating: false,
            var_offset_depth: 0,
            expect_string_varname: false,
            interpolation_depth: 0,
            object_operator_end: None,
            buffer: VecDeque::new(),
        }
    }

    /// Check if the lexer has reached the end of the input.
    ///
    /// If this method returns `true`, the lexer will not produce any more tokens.
    #[must_use]
    pub fn has_reached_eof(&self) -> bool {
        self.input.has_reached_eof()
    }

    /// Get the current position of the lexer in the input source code.
    #[inline]
    #[must_use]
    pub const fn current_position(&self) -> Position {
        self.input.current_position()
    }

    /// Tokenizes the next input from the source code.
    ///
    /// This method reads from the input and produces the next [`Token`] based on the current [`LexerMode`].
    /// It handles various lexical elements such as inline text, script code, strings with interpolation,
    /// comments, and different PHP-specific constructs.
    ///
    /// # Returns
    ///
    /// - `Some(Ok(Token))` if a token was successfully parsed.
    /// - `Some(Err(SyntaxError))` if a syntax error occurred while parsing the next token.
    /// - `None` if the end of the input has been reached.
    ///
    /// # Notes
    ///
    /// - It efficiently handles tokenization by consuming input based on patterns specific to PHP syntax.
    /// - The lexer supports complex features like string interpolation and different numeric formats.
    ///
    /// # Errors
    ///
    /// Returns `Some(Err(SyntaxError))` in cases such as:
    ///
    /// - Unrecognized tokens that do not match any known PHP syntax.
    /// - Unexpected tokens in a given context, such as an unexpected end of string.
    ///
    /// # Panics
    ///
    /// This method should not panic under normal operation. If it does, it indicates a bug in the lexer implementation.
    ///
    /// # See Also
    ///
    /// - [`Token`]: Represents a lexical token with its kind, value, and span.
    /// - [`SyntaxError`]: Represents errors that can occur during lexing.
    #[inline]
    pub fn advance(&mut self) -> Option<Result<Token<'input>, SyntaxError>> {
        // Check if there are buffered tokens from string interpolation.
        if !self.interpolating
            && let Some(token) = self.buffer.pop_front()
        {
            return Some(Ok(token));
        }

        if self.input.has_reached_eof() {
            return None;
        }

        match self.mode {
            LexerMode::Inline => {
                let start = self.input.current_position();
                let offset = self.input.current_offset();

                // Shebang is only valid at the absolute start of the file (offset 0).
                if offset == 0
                    && self.input.len() >= 2
                    // SAFETY: `self.input.len() >= 2` was just checked, so indices 0 and 1 are in bounds.
                    && unsafe { *self.input.read_at_unchecked(0) } == b'#'
                    // SAFETY: same as above.
                    && unsafe { *self.input.read_at_unchecked(1) } == b'!'
                {
                    let buffer = self.input.consume_through(b'\n');
                    let end = self.input.current_position();

                    return Some(Ok(self.token(TokenKind::InlineShebang, buffer, start, end)));
                }

                // Get the remaining bytes to scan.
                let bytes = self.input.read_remaining();

                if self.settings.enable_short_tags {
                    if let Some(pos) = memchr::memmem::find(bytes, b"<?") {
                        if pos > 0 {
                            let buffer = self.input.consume(pos);
                            let end = self.input.current_position();

                            return Some(Ok(self.token(TokenKind::InlineText, buffer, start, end)));
                        }

                        if self.input.is_at(b"<?php", true) {
                            let buffer = self.input.consume(5);
                            self.mode = LexerMode::Script;
                            return Some(Ok(self.token(
                                TokenKind::OpenTag,
                                buffer,
                                start,
                                self.input.current_position(),
                            )));
                        }

                        if self.input.is_at(b"<?=", false) {
                            let buffer = self.input.consume(3);
                            self.mode = LexerMode::Script;
                            return Some(Ok(self.token(
                                TokenKind::EchoTag,
                                buffer,
                                start,
                                self.input.current_position(),
                            )));
                        }

                        let buffer = self.input.consume(2);
                        self.mode = LexerMode::Script;
                        return Some(Ok(self.token(
                            TokenKind::ShortOpenTag,
                            buffer,
                            start,
                            self.input.current_position(),
                        )));
                    }
                } else {
                    let iter = memchr::memmem::find_iter(bytes, b"<?");

                    for pos in iter {
                        // SAFETY: `pos` is guaranteed to be within `bytes` by `find_iter`.
                        let candidate = unsafe { bytes.get_unchecked(pos..) };

                        if candidate.len() >= 5
                            // SAFETY: `candidate.len() >= 5` was just checked, so indices 2, 3, 4 are in bounds.
                            && (unsafe { *candidate.get_unchecked(2) } | 0x20) == b'p'
                            // SAFETY: same as above.
                            && (unsafe { *candidate.get_unchecked(3) } | 0x20) == b'h'
                            // SAFETY: same as above.
                            && (unsafe { *candidate.get_unchecked(4) } | 0x20) == b'p'
                        {
                            if pos > 0 {
                                let buffer = self.input.consume(pos);
                                let end = self.input.current_position();
                                return Some(Ok(self.token(TokenKind::InlineText, buffer, start, end)));
                            }

                            let buffer = self.input.consume(5);
                            self.mode = LexerMode::Script;
                            return Some(Ok(self.token(
                                TokenKind::OpenTag,
                                buffer,
                                start,
                                self.input.current_position(),
                            )));
                        }

                        // SAFETY: index 2 is in bounds because the right-hand side is only evaluated when
                        // `candidate.len() >= 3` holds.
                        if candidate.len() >= 3 && unsafe { *candidate.get_unchecked(2) } == b'=' {
                            if pos > 0 {
                                let buffer = self.input.consume(pos);
                                let end = self.input.current_position();
                                return Some(Ok(self.token(TokenKind::InlineText, buffer, start, end)));
                            }

                            let buffer = self.input.consume(3);
                            self.mode = LexerMode::Script;
                            return Some(Ok(self.token(
                                TokenKind::EchoTag,
                                buffer,
                                start,
                                self.input.current_position(),
                            )));
                        }
                    }
                }

                if self.input.has_reached_eof() {
                    return None;
                }

                let buffer = self.input.consume_remaining();
                let end = self.input.current_position();
                Some(Ok(self.token(TokenKind::InlineText, buffer, start, end)))
            }
            LexerMode::Script => {
                let start = self.input.current_position();

                if self.expect_string_varname {
                    self.expect_string_varname = false;
                    let (length, _) = self.input.scan_identifier(0);
                    let buffer = self.input.consume(length);
                    let end = self.input.current_position();

                    return Some(Ok(self.token(TokenKind::StringVariableName, buffer, start, end)));
                }

                let whitespaces = self.input.consume_whitespaces();
                if !whitespaces.is_empty() {
                    return Some(Ok(self.token(
                        TokenKind::Whitespace,
                        whitespaces,
                        start,
                        self.input.current_position(),
                    )));
                }

                let Some(&first_byte) = self.input.read(1).first() else {
                    // SAFETY: we check for EOF before entering scripting section,
                    unsafe { unreachable_unchecked() }
                };

                if let Some(kind) = SIMPLE_TOKEN_TABLE[first_byte as usize] {
                    let buffer = self.input.consume(1);
                    let end = self.input.current_position();
                    return Some(Ok(self.token(kind, buffer, start, end)));
                }

                if self.var_offset_depth > 0 && IDENT_START_TABLE[first_byte as usize] {
                    let (length, _) = self.input.scan_identifier(0);
                    let buffer = self.input.consume(length);
                    let end = self.input.current_position();
                    return Some(Ok(self.token(TokenKind::OffsetString, buffer, start, end)));
                }

                if IDENT_START_TABLE[first_byte as usize] {
                    let is_binary_string_prefix = !self.interpolating
                        && matches!(first_byte, b'b' | b'B')
                        && matches!(self.input.read(4), [_, b'\'' | b'"', ..] | [_, b'<', b'<', b'<']);

                    if !is_binary_string_prefix {
                        let (token_kind, len) = self.scan_identifier_or_keyword_info();

                        if token_kind == TokenKind::HaltCompiler && !self.follows_object_operator(start) {
                            self.mode = LexerMode::Halt(HaltStage::LookingForLeftParenthesis);
                        }

                        let buffer = self.input.consume(len);
                        let end = self.input.current_position();
                        return Some(Ok(self.token(token_kind, buffer, start, end)));
                    }

                    // Fall through to handle b-prefix strings in the match block below
                }

                if first_byte == b'$'
                    && let Some(&next) = self.input.read(2).get(1)
                    && IDENT_START_TABLE[next as usize]
                {
                    let (ident_len, _) = self.input.scan_identifier(1);
                    let buffer = self.input.consume(1 + ident_len);
                    let end = self.input.current_position();
                    return Some(Ok(self.token(TokenKind::Variable, buffer, start, end)));
                }

                let mut document_label: &[u8] = &[];

                let (token_kind, len) = match self.input.read(3) {
                    [b'!', b'=', b'='] => (TokenKind::BangEqualEqual, 3),
                    [b'?', b'?', b'='] => (TokenKind::QuestionQuestionEqual, 3),
                    [b'?', b'-', b'>'] => {
                        self.object_operator_end = Some(start.offset + 3);
                        (TokenKind::QuestionMinusGreaterThan, 3)
                    }
                    [b'=', b'=', b'='] => (TokenKind::EqualEqualEqual, 3),
                    [b'.', b'.', b'.'] => (TokenKind::DotDotDot, 3),
                    [b'<', b'=', b'>'] => (TokenKind::LessThanEqualGreaterThan, 3),
                    [b'<', b'<', b'='] => (TokenKind::LeftShiftEqual, 3),
                    [b'>', b'>', b'='] => (TokenKind::RightShiftEqual, 3),
                    [b'*', b'*', b'='] => (TokenKind::AsteriskAsteriskEqual, 3),
                    [b'<', b'<', b'<'] if matches_start_of_heredoc_document(&self.input, 0) => {
                        let (length, whitespaces, label_length) = read_start_of_heredoc_document(&self.input, false, 0);

                        document_label = self.input.peek(3 + whitespaces, label_length);

                        (TokenKind::DocumentStart(DocumentKind::Heredoc), length)
                    }
                    [b'<', b'<', b'<'] if matches_start_of_double_quote_heredoc_document(&self.input, 0) => {
                        let (length, whitespaces, label_length) = read_start_of_heredoc_document(&self.input, true, 0);

                        document_label = self.input.peek(4 + whitespaces, label_length);

                        (TokenKind::DocumentStart(DocumentKind::Heredoc), length)
                    }
                    [b'<', b'<', b'<'] if matches_start_of_nowdoc_document(&self.input, 0) => {
                        let (length, whitespaces, label_length) = read_start_of_nowdoc_document(&self.input, 0);

                        document_label = self.input.peek(4 + whitespaces, label_length);

                        (TokenKind::DocumentStart(DocumentKind::Nowdoc), length)
                    }
                    [b'!', b'=', ..] => (TokenKind::BangEqual, 2),
                    [b'&', b'&', ..] => (TokenKind::AmpersandAmpersand, 2),
                    [b'&', b'=', ..] => (TokenKind::AmpersandEqual, 2),
                    [b'.', b'=', ..] => (TokenKind::DotEqual, 2),
                    [b'?', b'?', ..] => (TokenKind::QuestionQuestion, 2),
                    [b'?', b'>', ..] => (TokenKind::CloseTag, 2),
                    [b'=', b'>', ..] => (TokenKind::EqualGreaterThan, 2),
                    [b'=', b'=', ..] => (TokenKind::EqualEqual, 2),
                    [b'+', b'+', ..] => (TokenKind::PlusPlus, 2),
                    [b'+', b'=', ..] => (TokenKind::PlusEqual, 2),
                    [b'%', b'=', ..] => (TokenKind::PercentEqual, 2),
                    [b'-', b'-', ..] => (TokenKind::MinusMinus, 2),
                    [b'-', b'>', ..] => {
                        self.object_operator_end = Some(start.offset + 2);
                        (TokenKind::MinusGreaterThan, 2)
                    }
                    [b'-', b'=', ..] => (TokenKind::MinusEqual, 2),
                    [b'<', b'<', ..] => (TokenKind::LeftShift, 2),
                    [b'<', b'=', ..] => (TokenKind::LessThanEqual, 2),
                    [b'<', b'>', ..] => (TokenKind::LessThanGreaterThan, 2),
                    [b'>', b'>', ..] => (TokenKind::RightShift, 2),
                    [b'>', b'=', ..] => (TokenKind::GreaterThanEqual, 2),
                    [b':', b':', ..] => (TokenKind::ColonColon, 2),
                    [b'#', b'[', ..] => (TokenKind::HashLeftBracket, 2),
                    [b'|', b'=', ..] => (TokenKind::PipeEqual, 2),
                    [b'|', b'|', ..] => (TokenKind::PipePipe, 2),
                    [b'/', b'=', ..] => (TokenKind::SlashEqual, 2),
                    [b'^', b'=', ..] => (TokenKind::CaretEqual, 2),
                    [b'*', b'*', ..] => (TokenKind::AsteriskAsterisk, 2),
                    [b'*', b'=', ..] => (TokenKind::AsteriskEqual, 2),
                    [b'|', b'>', ..] => (TokenKind::PipeGreaterThan, 2),
                    [b'/', b'/', ..] => {
                        let remaining = self.input.peek(2, self.input.len() - self.input.current_offset());
                        let comment_len = scan_single_line_comment(remaining);
                        (TokenKind::SingleLineComment, 2 + comment_len)
                    }
                    [b'/', b'*', asterisk] => {
                        let remaining = self.input.peek(2, self.input.len() - self.input.current_offset());
                        match scan_multi_line_comment(remaining) {
                            Some(len) => {
                                let is_docblock = asterisk == &b'*' && len > 2;
                                if is_docblock {
                                    (TokenKind::DocBlockComment, len + 2)
                                } else {
                                    (TokenKind::MultiLineComment, len + 2)
                                }
                            }
                            None => {
                                self.input.consume(remaining.len() + 2);
                                return Some(Err(SyntaxError::UnexpectedEndOfFile(
                                    self.file_id(),
                                    self.input.current_position(),
                                )));
                            }
                        }
                    }
                    [b'\\', start_of_identifier!(), ..] => {
                        let mut length = 1;
                        loop {
                            let (ident_len, ends_with_ns) = self.input.scan_identifier(length);
                            length += ident_len;
                            if ends_with_ns {
                                length += 1; // Include the backslash
                            } else {
                                break;
                            }
                        }

                        (TokenKind::FullyQualifiedIdentifier, length)
                    }
                    [b'$', b'{', ..] => (TokenKind::DollarLeftBrace, 2),
                    [b'$', ..] => (TokenKind::Dollar, 1),
                    [b'!', ..] => (TokenKind::Bang, 1),
                    [b'&', ..] => (TokenKind::Ampersand, 1),
                    [b'?', ..] => (TokenKind::Question, 1),
                    [b'=', ..] => (TokenKind::Equal, 1),
                    [b'`', ..] => (TokenKind::Backtick, 1),
                    [b'+', ..] => (TokenKind::Plus, 1),
                    [b'%', ..] => (TokenKind::Percent, 1),
                    [b'-', ..] => (TokenKind::Minus, 1),
                    [b'<', ..] => (TokenKind::LessThan, 1),
                    [b'>', ..] => (TokenKind::GreaterThan, 1),
                    [b':', ..] => (TokenKind::Colon, 1),
                    [b'|', ..] => (TokenKind::Pipe, 1),
                    [b'^', ..] => (TokenKind::Caret, 1),
                    [b'*', ..] => (TokenKind::Asterisk, 1),
                    [b'/', ..] => (TokenKind::Slash, 1),
                    [b'b' | b'B', b'\'', ..] => read_literal_string(&self.input, b'\'', 1),
                    [b'b' | b'B', b'"', ..] => {
                        read_literal_double_quote_string(&self.input, 1).unwrap_or((TokenKind::DoubleQuote, 2))
                    }
                    [b'b' | b'B', b'<', b'<']
                        if self.input.read(4).len() == 4
                            && self.input.read(4)[3] == b'<'
                            && matches_start_of_heredoc_document(&self.input, 1) =>
                    {
                        let (length, whitespaces, label_length) = read_start_of_heredoc_document(&self.input, false, 1);

                        document_label = self.input.peek(4 + whitespaces, label_length);

                        (TokenKind::DocumentStart(DocumentKind::Heredoc), length)
                    }
                    [b'b' | b'B', b'<', b'<']
                        if self.input.read(4).len() == 4
                            && self.input.read(4)[3] == b'<'
                            && matches_start_of_double_quote_heredoc_document(&self.input, 1) =>
                    {
                        let (length, whitespaces, label_length) = read_start_of_heredoc_document(&self.input, true, 1);

                        document_label = self.input.peek(5 + whitespaces, label_length);

                        (TokenKind::DocumentStart(DocumentKind::Heredoc), length)
                    }
                    [b'b' | b'B', b'<', b'<']
                        if self.input.read(4).len() == 4
                            && self.input.read(4)[3] == b'<'
                            && matches_start_of_nowdoc_document(&self.input, 1) =>
                    {
                        let (length, whitespaces, label_length) = read_start_of_nowdoc_document(&self.input, 1);

                        document_label = self.input.peek(5 + whitespaces, label_length);

                        (TokenKind::DocumentStart(DocumentKind::Nowdoc), length)
                    }
                    // Regular string literals
                    [quote @ b'\'', ..] => read_literal_string(&self.input, *quote, 0),
                    [b'"', ..] => {
                        read_literal_double_quote_string(&self.input, 0).unwrap_or((TokenKind::DoubleQuote, 1))
                    }
                    [b'(', ..] => 'parenthesis: {
                        let mut peek_offset = 1;
                        while let Some(&b) = self.input.read(peek_offset + 1).get(peek_offset) {
                            if b.is_ascii_whitespace() {
                                peek_offset += 1;
                            } else {
                                // Check if this byte could start a cast type (case-insensitive)
                                let lower = b | 0x20; // ASCII lowercase
                                if !matches!(lower, b'i' | b'b' | b'f' | b'd' | b'r' | b's' | b'a' | b'o' | b'u' | b'v')
                                {
                                    break 'parenthesis (TokenKind::LeftParenthesis, 1);
                                }
                                break;
                            }
                        }

                        for (value, kind) in internal::consts::CAST_TYPES {
                            if let Some(length) = self.input.match_sequence_ignore_whitespace(value, true) {
                                break 'parenthesis (kind, length);
                            }
                        }

                        (TokenKind::LeftParenthesis, 1)
                    }
                    [b'#', ..] => {
                        let remaining = self.input.peek(1, self.input.len() - self.input.current_offset());
                        let comment_len = scan_single_line_comment(remaining);
                        (TokenKind::HashComment, 1 + comment_len)
                    }
                    [b'\\', ..] => (TokenKind::NamespaceSeparator, 1),
                    [start_of_number!(), ..] if self.var_offset_depth > 0 => {
                        let mut length = 1;
                        let base = match self.input.read(2) {
                            [b'0', b'x' | b'X'] => {
                                length = 2;
                                16
                            }
                            [b'0', b'b' | b'B'] => {
                                length = 2;
                                2
                            }
                            [b'0', b'o' | b'O'] => {
                                length = 2;
                                8
                            }
                            _ => 10,
                        };

                        (TokenKind::OffsetNumber, read_digits_of_base(&self.input, length, base))
                    }
                    [b'.', start_of_number!(), ..] if self.var_offset_depth == 0 => {
                        let mut length = read_digits_of_base(&self.input, 2, 10);
                        if let float_exponent!() = self.input.peek(length, 1) {
                            let mut exp_length = length + 1;
                            if let number_sign!() = self.input.peek(exp_length, 1) {
                                exp_length += 1;
                            }

                            let after_exp = read_digits_of_base(&self.input, exp_length, 10);
                            if after_exp > exp_length {
                                length = after_exp;
                            }
                        }

                        (TokenKind::LiteralFloat, length)
                    }
                    [start_of_number!(), ..] => 'number: {
                        let mut length = 1;

                        let (base, kind): (u8, NumberKind) = match self.input.read(3) {
                            start_of_binary_number!() => {
                                length += 1;

                                (2, NumberKind::Integer)
                            }
                            start_of_octal_number!() => {
                                length += 1;

                                (8, NumberKind::Integer)
                            }
                            start_of_hexadecimal_number!() => {
                                length += 1;

                                (16, NumberKind::Integer)
                            }
                            start_of_octal_or_float_number!() => (10, NumberKind::OctalOrFloat),
                            start_of_float_number!() => (10, NumberKind::Float),
                            _ => (10, NumberKind::IntegerOrFloat),
                        };

                        if kind != NumberKind::Float {
                            length = read_digits_of_base(&self.input, length, base);

                            if kind == NumberKind::Integer {
                                break 'number (TokenKind::LiteralInteger, length);
                            }
                        }

                        let is_float = matches!(self.input.peek(length, 3), float_separator!());

                        if !is_float {
                            if kind == NumberKind::OctalOrFloat
                                && let Some(invalid_idx) =
                                    (1..length).find(|&i| matches!(self.input.peek(i, 1), [b'8' | b'9']))
                            {
                                let invalid_byte = self.input.peek(invalid_idx, 1)[0];
                                let start = self.input.current_position();
                                let invalid_position = Position { offset: start.offset + invalid_idx as u32 };
                                self.input.consume(length);
                                return Some(Err(SyntaxError::UnexpectedToken(
                                    self.file_id(),
                                    invalid_byte,
                                    invalid_position,
                                )));
                            }
                            break 'number (TokenKind::LiteralInteger, length);
                        }

                        if let [b'.'] = self.input.peek(length, 1) {
                            length += 1;
                            length = read_digits_of_base(&self.input, length, 10);
                        }

                        if let float_exponent!() = self.input.peek(length, 1) {
                            // Only include exponent if there are digits after it
                            let mut exp_length = length + 1;
                            if let number_sign!() = self.input.peek(exp_length, 1) {
                                exp_length += 1;
                            }
                            let after_exp = read_digits_of_base(&self.input, exp_length, 10);
                            if after_exp > exp_length {
                                // There are digits after the exponent marker
                                length = after_exp;
                            }
                        }

                        (TokenKind::LiteralFloat, length)
                    }
                    [b'.', ..] => (TokenKind::Dot, 1),
                    [unknown_byte, ..] => {
                        let position = self.input.current_position();
                        self.input.consume(1);

                        return Some(Err(SyntaxError::UnrecognizedToken(self.file_id(), *unknown_byte, position)));
                    }
                    [] => {
                        // We check for EOF before entering scripting section, so this should be
                        // unreachable. If we ever land here it means an upstream invariant broke,
                        // so signal EOF gracefully rather than panicking inside the lexer.
                        return None;
                    }
                };

                self.mode = match token_kind {
                    TokenKind::DoubleQuote => LexerMode::DoubleQuoteString(Interpolation::None),
                    TokenKind::Backtick => LexerMode::ShellExecuteString(Interpolation::None),
                    TokenKind::CloseTag => LexerMode::Inline,
                    TokenKind::HaltCompiler => LexerMode::Halt(HaltStage::LookingForLeftParenthesis),
                    TokenKind::DocumentStart(document_kind) => {
                        let body_offset = self.input.current_offset() + len;
                        let interpolated = matches!(document_kind, DocumentKind::Heredoc);
                        let indent = read_document_indentation(&self.input, body_offset, document_label, interpolated);

                        LexerMode::DocumentString(document_kind, document_label, indent, Interpolation::None)
                    }
                    _ => LexerMode::Script,
                };

                let buffer = self.input.consume(len);
                let end = self.input.current_position();

                Some(Ok(self.token(token_kind, buffer, start, end)))
            }
            LexerMode::DoubleQuoteString(interpolation) => match &interpolation {
                Interpolation::None => {
                    let start = self.input.current_position();

                    let mut length = 0;
                    let mut last_was_slash = false;
                    let mut token_kind = TokenKind::StringPart;
                    loop {
                        match self.input.peek(length, 2) {
                            [b'$', start_of_identifier!(), ..] if !last_was_slash => {
                                let until_offset = read_until_end_of_variable_interpolation(&self.input, length + 2);

                                self.mode =
                                    LexerMode::DoubleQuoteString(Interpolation::Until(start.offset + until_offset));

                                break;
                            }
                            [b'{', b'$', ..] | [b'$', b'{', ..] if !last_was_slash => {
                                self.mode = LexerMode::DoubleQuoteString(Interpolation::Brace);

                                break;
                            }
                            [b'\\', ..] => {
                                length += 1;

                                last_was_slash = !last_was_slash;
                            }
                            [b'"', ..] if !last_was_slash => {
                                if length == 0 {
                                    length += 1;
                                    token_kind = TokenKind::DoubleQuote;

                                    break;
                                }

                                break;
                            }
                            [_, ..] => {
                                length += 1;
                                last_was_slash = false;
                            }
                            [] => {
                                break;
                            }
                        }
                    }

                    let buffer = self.input.consume(length);
                    let end = self.input.current_position();

                    if TokenKind::DoubleQuote == token_kind {
                        self.mode = LexerMode::Script;
                    }

                    Some(Ok(self.token(token_kind, buffer, start, end)))
                }
                Interpolation::Until(offset) => {
                    self.interpolation(Some(*offset), LexerMode::DoubleQuoteString(Interpolation::None))
                }
                Interpolation::Brace => self.interpolation(None, LexerMode::DoubleQuoteString(Interpolation::None)),
            },
            LexerMode::ShellExecuteString(interpolation) => match &interpolation {
                Interpolation::None => {
                    let start = self.input.current_position();

                    let mut length = 0;
                    let mut last_was_slash = false;
                    let mut token_kind = TokenKind::StringPart;
                    loop {
                        match self.input.peek(length, 2) {
                            [b'$', start_of_identifier!(), ..] if !last_was_slash => {
                                let until_offset = read_until_end_of_variable_interpolation(&self.input, length + 2);

                                self.mode =
                                    LexerMode::ShellExecuteString(Interpolation::Until(start.offset + until_offset));

                                break;
                            }
                            [b'{', b'$', ..] | [b'$', b'{', ..] if !last_was_slash => {
                                self.mode = LexerMode::ShellExecuteString(Interpolation::Brace);

                                break;
                            }
                            [b'\\', ..] => {
                                length += 1;
                                last_was_slash = !last_was_slash;
                            }
                            [b'`', ..] if !last_was_slash => {
                                if length == 0 {
                                    length += 1;
                                    token_kind = TokenKind::Backtick;

                                    break;
                                }

                                break;
                            }
                            [_, ..] => {
                                length += 1;
                                last_was_slash = false;
                            }
                            [] => {
                                break;
                            }
                        }
                    }

                    let buffer = self.input.consume(length);
                    let end = self.input.current_position();

                    if TokenKind::Backtick == token_kind {
                        self.mode = LexerMode::Script;
                    }

                    Some(Ok(self.token(token_kind, buffer, start, end)))
                }
                Interpolation::Until(offset) => {
                    self.interpolation(Some(*offset), LexerMode::ShellExecuteString(Interpolation::None))
                }
                Interpolation::Brace => self.interpolation(None, LexerMode::ShellExecuteString(Interpolation::None)),
            },
            LexerMode::DocumentString(kind, label, indent, interpolation) => match &kind {
                DocumentKind::Heredoc => match &interpolation {
                    Interpolation::None => {
                        let start = self.input.current_position();

                        if !indent.is_empty() && document_body_at_line_start(&self.input) {
                            if let Some(index) = document_indentation_error(&self.input, indent) {
                                let byte = self.input.peek(index, 1)[0];
                                let position = Position { offset: start.offset + index as u32 };
                                self.input.consume(index + 1);

                                return Some(Err(SyntaxError::UnexpectedToken(self.file_id(), byte, position)));
                            }

                            let width = document_leading_indent_width(&self.input, indent.len());
                            if width > 0 && !document_line_is_closing_marker(&self.input, width, label) {
                                let buffer = self.input.consume(width);
                                let end = self.input.current_position();

                                return Some(Ok(self.token(TokenKind::Whitespace, buffer, start, end)));
                            }
                        }

                        let mut length = 0;
                        let mut last_was_slash = false;
                        let mut only_whitespaces = true;
                        let mut token_kind = TokenKind::StringPart;
                        loop {
                            match self.input.peek(length, 2) {
                                [b'\r', b'\n'] => {
                                    if document_next_line_is_closing_marker(&self.input, length + 2, label) {
                                        return self.document_segment_before_closing_marker(length, 2, start);
                                    }

                                    length += 2;

                                    break;
                                }
                                [b'\n' | b'\r', ..] => {
                                    if document_next_line_is_closing_marker(&self.input, length + 1, label) {
                                        return self.document_segment_before_closing_marker(length, 1, start);
                                    }

                                    length += 1;

                                    break;
                                }
                                [byte, ..] if byte.is_ascii_whitespace() => {
                                    length += 1;
                                }
                                [b'$', start_of_identifier!(), ..] if !last_was_slash => {
                                    let until_offset =
                                        read_until_end_of_variable_interpolation(&self.input, length + 2);

                                    self.mode = LexerMode::DocumentString(
                                        kind,
                                        label,
                                        indent,
                                        Interpolation::Until(start.offset + until_offset),
                                    );

                                    break;
                                }
                                [b'{', b'$', ..] | [b'$', b'{', ..] if !last_was_slash => {
                                    self.mode = LexerMode::DocumentString(kind, label, indent, Interpolation::Brace);

                                    break;
                                }
                                [b'\\', ..] => {
                                    length += 1;
                                    last_was_slash = !last_was_slash;
                                    only_whitespaces = false;
                                }
                                [_, ..] => {
                                    if only_whitespaces
                                        && self.input.peek(length, label.len()) == label
                                        && self
                                            .input
                                            .peek(length + label.len(), 1)
                                            .first()
                                            .is_none_or(|c| !is_part_of_identifier(c))
                                    {
                                        length += label.len();
                                        token_kind = TokenKind::DocumentEnd;

                                        break;
                                    }

                                    length += 1;
                                    last_was_slash = false;
                                    only_whitespaces = false;
                                }
                                [] => {
                                    break;
                                }
                            }
                        }

                        let buffer = self.input.consume(length);
                        let end = self.input.current_position();

                        if TokenKind::DocumentEnd == token_kind {
                            self.mode = LexerMode::Script;
                        }

                        Some(Ok(self.token(token_kind, buffer, start, end)))
                    }
                    Interpolation::Until(offset) => self.interpolation(
                        Some(*offset),
                        LexerMode::DocumentString(kind, label, indent, Interpolation::None),
                    ),
                    Interpolation::Brace => {
                        self.interpolation(None, LexerMode::DocumentString(kind, label, indent, Interpolation::None))
                    }
                },
                DocumentKind::Nowdoc => {
                    let start = self.input.current_position();

                    if !indent.is_empty() && document_body_at_line_start(&self.input) {
                        if let Some(index) = document_indentation_error(&self.input, indent) {
                            let byte = self.input.peek(index, 1)[0];
                            let position = Position { offset: start.offset + index as u32 };
                            self.input.consume(index + 1);

                            return Some(Err(SyntaxError::UnexpectedToken(self.file_id(), byte, position)));
                        }

                        let width = document_leading_indent_width(&self.input, indent.len());
                        if width > 0 && !document_line_is_closing_marker(&self.input, width, label) {
                            let buffer = self.input.consume(width);
                            let end = self.input.current_position();

                            return Some(Ok(self.token(TokenKind::Whitespace, buffer, start, end)));
                        }
                    }

                    let mut length = 0;
                    let mut terminated = false;
                    let mut only_whitespaces = true;

                    loop {
                        match self.input.peek(length, 2) {
                            [b'\r', b'\n'] => {
                                if document_next_line_is_closing_marker(&self.input, length + 2, label) {
                                    return self.document_segment_before_closing_marker(length, 2, start);
                                }

                                length += 2;

                                break;
                            }
                            [b'\n' | b'\r', ..] => {
                                if document_next_line_is_closing_marker(&self.input, length + 1, label) {
                                    return self.document_segment_before_closing_marker(length, 1, start);
                                }

                                length += 1;

                                break;
                            }
                            [byte, ..] if byte.is_ascii_whitespace() => {
                                length += 1;
                            }
                            [_, ..] => {
                                if only_whitespaces
                                    && self.input.peek(length, label.len()) == label
                                    && self
                                        .input
                                        .peek(length + label.len(), 1)
                                        .first()
                                        .is_none_or(|c| !is_part_of_identifier(c))
                                {
                                    length += label.len();
                                    terminated = true;

                                    break;
                                }

                                only_whitespaces = false;
                                length += 1;
                            }
                            [] => {
                                break;
                            }
                        }
                    }

                    let buffer = self.input.consume(length);
                    let end = self.input.current_position();

                    if terminated {
                        self.mode = LexerMode::Script;

                        return Some(Ok(self.token(TokenKind::DocumentEnd, buffer, start, end)));
                    }

                    Some(Ok(self.token(TokenKind::StringPart, buffer, start, end)))
                }
            },
            LexerMode::Halt(stage) => 'halt: {
                let start = self.input.current_position();
                if let HaltStage::End = stage {
                    let buffer = self.input.consume_remaining();
                    let end = self.input.current_position();

                    break 'halt Some(Ok(self.token(TokenKind::InlineText, buffer, start, end)));
                }

                let whitespaces = self.input.consume_whitespaces();
                if !whitespaces.is_empty() {
                    let end = self.input.current_position();

                    break 'halt Some(Ok(self.token(TokenKind::Whitespace, whitespaces, start, end)));
                }

                if let Some((kind, length)) = scan_comment(self.input.read_remaining()) {
                    let buffer = self.input.consume(length);
                    let end = self.input.current_position();

                    break 'halt Some(Ok(self.token(kind, buffer, start, end)));
                }

                match &stage {
                    HaltStage::LookingForLeftParenthesis => {
                        if self.input.is_at(b"(", false) {
                            let buffer = self.input.consume(1);
                            let end = self.input.current_position();

                            self.mode = LexerMode::Halt(HaltStage::LookingForRightParenthesis);

                            Some(Ok(self.token(TokenKind::LeftParenthesis, buffer, start, end)))
                        } else {
                            let byte = self.input.read(1)[0];
                            let position = self.input.current_position();
                            // Consume the unexpected byte to avoid infinite loops
                            self.input.consume(1);
                            Some(Err(SyntaxError::UnexpectedToken(self.file_id(), byte, position)))
                        }
                    }
                    HaltStage::LookingForRightParenthesis => {
                        if self.input.is_at(b")", false) {
                            let buffer = self.input.consume(1);
                            let end = self.input.current_position();

                            self.mode = LexerMode::Halt(HaltStage::LookingForTerminator);

                            Some(Ok(self.token(TokenKind::RightParenthesis, buffer, start, end)))
                        } else {
                            let byte = self.input.read(1)[0];
                            let position = self.input.current_position();
                            self.input.consume(1);
                            Some(Err(SyntaxError::UnexpectedToken(self.file_id(), byte, position)))
                        }
                    }
                    HaltStage::LookingForTerminator => {
                        if self.input.is_at(b";", false) {
                            let buffer = self.input.consume(1);
                            let end = self.input.current_position();

                            self.mode = LexerMode::Halt(HaltStage::End);

                            Some(Ok(self.token(TokenKind::Semicolon, buffer, start, end)))
                        } else if self.input.is_at(b"?>", false) {
                            let buffer = self.input.consume(2);
                            let end = self.input.current_position();

                            self.mode = LexerMode::Halt(HaltStage::End);

                            Some(Ok(self.token(TokenKind::CloseTag, buffer, start, end)))
                        } else {
                            let byte = self.input.read(1)[0];
                            let position = self.input.current_position();
                            self.input.consume(1);
                            Some(Err(SyntaxError::UnexpectedToken(self.file_id(), byte, position)))
                        }
                    }
                    HaltStage::End => {
                        // The `HaltStage::End` arm is reached only after the early-return at the top of
                        // this branch consumed the terminating `?>` or EOF; surfacing `None` keeps the
                        // lexer total instead of relying on `unreachable!`.
                        None
                    }
                }
            }
        }
    }

    /// Reports whether only whitespace and comments lie between the last `->` or `?->` and `position`.
    ///
    /// PHP reads a name there as a member name, never as a keyword.
    #[inline(never)]
    fn follows_object_operator(&self, position: Position) -> bool {
        self.object_operator_end.is_some_and(|end| is_trivia(self.input.slice_in_range(end, position.offset)))
    }

    /// Fast path for scanning identifiers and keywords.
    /// Called when we know the first byte is an identifier start character.
    /// Returns (TokenKind, length) to allow proper mode switching.
    #[inline]
    fn scan_identifier_or_keyword_info(&self) -> (TokenKind, usize) {
        let (length, ended_with_slash) = self.input.scan_identifier(0);

        if !ended_with_slash && matches!(self.input.peek(length, 1), [b'(']) {
            match length {
                6 if self.input.is_at(b"public(set)", true) => {
                    return (TokenKind::PublicSet, 11);
                }
                7 if self.input.is_at(b"private(set)", true) => {
                    return (TokenKind::PrivateSet, 12);
                }
                9 if self.input.is_at(b"protected(set)", true) => {
                    return (TokenKind::ProtectedSet, 14);
                }
                _ => {}
            }
        }

        if !ended_with_slash {
            if let Some(kind) = internal::keyword::lookup_keyword(self.input.read(length)) {
                return (kind, length);
            }

            return (TokenKind::Identifier, length);
        }

        self.scan_qualified_identifier_info(length)
    }

    // Keep qualified-name scanning out of the common identifier/keyword path.
    #[inline(never)]
    fn scan_qualified_identifier_info(&self, mut length: usize) -> (TokenKind, usize) {
        let mut slashes = 0;
        let mut last_was_slash = false;
        loop {
            match self.input.peek(length, 1) {
                [b'a'..=b'z' | b'A'..=b'Z' | b'_' | 0x80..=0xFF] if last_was_slash => {
                    length += 1;
                    last_was_slash = false;
                }
                [b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | 0x80..=0xFF] if !last_was_slash => {
                    length += 1;
                }
                [b'\\'] if !self.interpolating || self.brace_interpolating => {
                    if last_was_slash {
                        length -= 1;
                        slashes -= 1;
                        last_was_slash = false;
                        break;
                    }

                    length += 1;
                    slashes += 1;
                    last_was_slash = true;
                }
                _ => {
                    break;
                }
            }
        }

        if last_was_slash {
            length -= 1;
            slashes -= 1;
        }

        let kind = if slashes > 0 { TokenKind::QualifiedIdentifier } else { TokenKind::Identifier };

        (kind, length)
    }

    #[inline]
    fn token(&self, kind: TokenKind, value: &'input [u8], start: Position, _end: Position) -> Token<'input> {
        Token { kind, start, value }
    }

    /// Emits the last body segment before a heredoc/nowdoc closing marker. The
    /// line terminator immediately preceding the marker is not part of the
    /// string value, so it is surfaced as `Whitespace` trivia: when there is
    /// preceding content the terminator is queued to follow the `StringPart`,
    /// otherwise the terminator is emitted on its own.
    fn document_segment_before_closing_marker(
        &mut self,
        content_length: usize,
        terminator_length: usize,
        start: Position,
    ) -> Option<Result<Token<'input>, SyntaxError>> {
        if content_length == 0 {
            let buffer = self.input.consume(terminator_length);
            let end = self.input.current_position();

            return Some(Ok(self.token(TokenKind::Whitespace, buffer, start, end)));
        }

        let content = self.input.consume(content_length);
        let content_end = self.input.current_position();
        let terminator = self.input.consume(terminator_length);
        let terminator_end = self.input.current_position();

        if self.interpolating {
            self.buffer.push_back(self.token(TokenKind::StringPart, content, start, content_end));

            return Some(Ok(self.token(TokenKind::Whitespace, terminator, content_end, terminator_end)));
        }

        self.buffer.push_back(self.token(TokenKind::Whitespace, terminator, content_end, terminator_end));

        Some(Ok(self.token(TokenKind::StringPart, content, start, content_end)))
    }

    fn peek_string_varname_label(&self) -> bool {
        let Some(&first) = self.input.read(1).first() else {
            return false;
        };

        if !IDENT_START_TABLE[first as usize] {
            return false;
        }

        let (label_length, _) = self.input.scan_identifier(0);

        matches!(self.input.read(label_length + 1).get(label_length), Some(b'[' | b'}'))
    }

    #[inline]
    fn interpolation(
        &mut self,
        end_offset: Option<u32>,
        post_interpolation_mode: LexerMode<'input>,
    ) -> Option<Result<Token<'input>, SyntaxError>> {
        self.interpolation_depth += 1;
        if self.interpolation_depth > Self::MAX_INTERPOLATION_DEPTH {
            self.interpolation_depth -= 1;

            return Some(Err(SyntaxError::RecursionLimitExceeded(self.file_id(), self.input.current_position())));
        }

        let brace = end_offset.is_none();
        let mut brace_depth = 0u32;
        self.mode = LexerMode::Script;

        let was_interpolating = self.interpolating;
        self.interpolating = true;
        let was_brace_interpolating = self.brace_interpolating;
        // For brace interpolation ({$...}), allow qualified identifiers with backslashes.
        self.brace_interpolating = brace;
        let was_var_offset_depth = self.var_offset_depth;
        self.var_offset_depth = 0;
        let was_expect_string_varname = self.expect_string_varname;
        self.expect_string_varname = false;

        let pending_error = loop {
            match self.advance() {
                Some(Ok(token)) => {
                    let token_start = token.start.offset;
                    let token_end = token_start + token.value.len() as u32;
                    let is_final_token = match end_offset {
                        Some(end_offset) => token_start <= end_offset && end_offset <= token_end,
                        None => match token.kind {
                            TokenKind::LeftBrace | TokenKind::DollarLeftBrace => {
                                brace_depth += 1;
                                false
                            }
                            TokenKind::RightBrace => {
                                brace_depth = brace_depth.saturating_sub(1);
                                brace_depth == 0
                            }
                            _ => false,
                        },
                    };

                    if brace {
                        if token.kind == TokenKind::DollarLeftBrace && self.peek_string_varname_label() {
                            self.expect_string_varname = true;
                        }
                    } else {
                        match token.kind {
                            TokenKind::LeftBracket => self.var_offset_depth += 1,
                            TokenKind::RightBracket => {
                                self.var_offset_depth = self.var_offset_depth.saturating_sub(1);
                            }
                            _ => {}
                        }
                    }

                    self.buffer.push_back(token);

                    if is_final_token {
                        break None;
                    }
                }
                Some(Err(error)) => break Some(error),
                None => break None,
            }
        };

        self.mode = post_interpolation_mode;
        self.interpolating = was_interpolating;
        self.brace_interpolating = was_brace_interpolating;
        self.var_offset_depth = was_var_offset_depth;
        self.expect_string_varname = was_expect_string_varname;
        self.interpolation_depth -= 1;

        if let Some(error) = pending_error {
            return Some(Err(error));
        }

        self.advance()
    }
}

impl HasFileId for Lexer<'_> {
    #[inline]
    fn file_id(&self) -> FileId {
        self.input.file_id()
    }
}

#[inline]
fn matches_start_of_heredoc_document(input: &Input, prefix_len: usize) -> bool {
    let total = input.len();
    let base = input.current_offset();

    // Start after the prefix (if any) and the fixed opener (3 bytes).
    let mut length = 3 + prefix_len;
    // Consume any following whitespace.
    while base + length < total && input.read_at(base + length).is_ascii_whitespace() {
        length += 1;
    }

    // The next byte must be a valid start-of-identifier.
    if base + length >= total || !is_start_of_identifier(input.read_at(base + length)) {
        return false;
    }
    length += 1; // Include that identifier start.

    // Now continue reading identifier characters until a newline is found.
    loop {
        let pos = base + length;
        if pos >= total {
            return false; // Unexpected EOF
        }

        let byte = *input.read_at(pos);
        if matches!(byte, b'\n' | b'\r') {
            return true; // Newline found: valid heredoc opener.
        } else if is_part_of_identifier(input.read_at(pos)) {
            length += 1;
        } else {
            return false; // Unexpected character.
        }
    }
}

#[inline]
fn matches_start_of_double_quote_heredoc_document(input: &Input, prefix_len: usize) -> bool {
    let total = input.len();
    let base = input.current_offset();

    // Start after the prefix (if any) and the fixed opener (3 bytes), then skip any whitespace.
    let mut length = 3 + prefix_len;
    while base + length < total && input.read_at(base + length).is_ascii_whitespace() {
        length += 1;
    }

    // Next, expect an opening double quote.
    if base + length >= total || *input.read_at(base + length) != b'"' {
        return false;
    }
    length += 1;

    // The following byte must be a valid start-of-identifier.
    if base + length >= total || !is_start_of_identifier(input.read_at(base + length)) {
        return false;
    }
    length += 1;

    // Now scan the label. For double‑quoted heredoc, a terminating double quote is required.
    let mut terminated = false;
    loop {
        let pos = base + length;
        if pos >= total {
            return false;
        }
        let byte = input.read_at(pos);
        if matches!(*byte, b'\n' | b'\r') {
            // End of line: valid only if a closing double quote was encountered.
            return terminated;
        } else if !terminated && is_part_of_identifier(byte) {
            length += 1;
        } else if !terminated && *byte == b'"' {
            terminated = true;
            length += 1;
        } else {
            return false;
        }
    }
}

#[inline]
fn matches_start_of_nowdoc_document(input: &Input, prefix_len: usize) -> bool {
    let total = input.len();
    let base = input.current_offset();

    // Start after the prefix (if any) and the fixed opener (3 bytes) and skip whitespace.
    let mut length = 3 + prefix_len;
    while base + length < total && input.read_at(base + length).is_ascii_whitespace() {
        length += 1;
    }

    // Now, the next byte must be a single quote.
    if base + length >= total || *input.read_at(base + length) != b'\'' {
        return false;
    }
    length += 1;

    // The following byte must be a valid start-of-identifier.
    if base + length >= total || !is_start_of_identifier(input.read_at(base + length)) {
        return false;
    }
    length += 1;

    // Read the label until a newline. A terminating single quote is required.
    let mut terminated = false;
    loop {
        let pos = base + length;
        if pos >= total {
            return false;
        }
        let byte = *input.read_at(pos);
        if matches!(byte, b'\n' | b'\r') {
            return terminated;
        } else if !terminated && is_part_of_identifier(&byte) {
            length += 1;
        } else if !terminated && byte == b'\'' {
            terminated = true;
            length += 1;
        } else {
            return false;
        }
    }
}

#[inline]
fn read_literal_double_quote_string(input: &Input, prefix_len: usize) -> Option<(TokenKind, usize)> {
    let bytes = input.read_remaining();
    let mut start = prefix_len + 1;
    while let Some(offset) = memchr::memchr3(b'"', b'\\', b'$', &bytes[start..]) {
        let position = start + offset;
        match bytes[position] {
            b'"' => return Some((TokenKind::LiteralString, position + 1)),
            b'\\' => start = (position + 2).min(bytes.len()),
            _ => {
                // A brace before this scan's start belongs to the escape just skipped.
                if (position > start && bytes[position - 1] == b'{')
                    || bytes.get(position + 1).is_some_and(|next| is_start_of_identifier(next) || *next == b'{')
                {
                    return None;
                }
                start = position + 1;
            }
        }
    }

    Some((TokenKind::PartialLiteralString, bytes.len()))
}

/// Measures the indentation of a heredoc/nowdoc closing marker by scanning the
/// body line by line, starting at `body_offset`, until the first line whose
/// leading whitespace is followed by the closing `label`. The returned bytes are
/// the leading spaces/tabs on that line; PHP 7.3 flexible heredoc/nowdoc strips
/// up to that many columns from every body line.
fn read_document_indentation<'src>(
    input: &Input<'src>,
    body_offset: usize,
    label: &[u8],
    interpolated: bool,
) -> &'src [u8] {
    let total = input.len();
    let base = input.current_offset();
    let mut position = body_offset;
    loop {
        let mut width = 0;
        while position < total && matches!(*input.read_at(position), b' ' | b'\t') {
            width += 1;
            position += 1;
        }

        if label_matches_at(input, position, label, total) {
            return input.peek(position - width - base, width);
        }

        let mut last_was_slash = false;
        while position < total && !matches!(*input.read_at(position), b'\n' | b'\r') {
            let byte = *input.read_at(position);
            let next = (position + 1 < total).then(|| *input.read_at(position + 1));

            if interpolated && !last_was_slash {
                if (byte == b'$' && next == Some(b'{')) || (byte == b'{' && next == Some(b'$')) {
                    let from = (position - base) + 2;
                    position = base + read_until_end_of_brace_interpolation(input, from) as usize;

                    continue;
                }

                if byte == b'$' && next.is_some_and(|c| is_start_of_identifier(&c)) {
                    let from = (position - base) + 2;
                    position = base + read_until_end_of_variable_interpolation(input, from) as usize;

                    continue;
                }
            }

            last_was_slash = byte == b'\\' && !last_was_slash;
            position += 1;
        }

        if position >= total {
            return &[];
        }

        if *input.read_at(position) == b'\r' && position + 1 < total && *input.read_at(position + 1) == b'\n' {
            position += 2;
        } else {
            position += 1;
        }
    }
}

/// Whether the closing `label` appears at the absolute `position`, not followed
/// by an identifier byte (so `EOT` matches but `EOTish` does not).
fn label_matches_at(input: &Input, position: usize, label: &[u8], total: usize) -> bool {
    if position + label.len() > total {
        return false;
    }

    let mut index = 0;
    while index < label.len() {
        if *input.read_at(position + index) != label[index] {
            return false;
        }
        index += 1;
    }

    let after = position + label.len();
    after >= total || !is_part_of_identifier(input.read_at(after))
}

/// Whether the lexer is positioned at the start of a heredoc/nowdoc body line,
/// i.e. the previous byte is a line terminator.
#[inline]
fn document_body_at_line_start(input: &Input) -> bool {
    let offset = input.current_offset();
    offset == 0 || matches!(*input.read_at(offset - 1), b'\n' | b'\r')
}

/// Counts the leading space/tab bytes at the current position, capped at `indent`.
#[inline]
fn document_leading_indent_width(input: &Input, indent: usize) -> usize {
    let mut width = 0;
    while width < indent && matches!(input.peek(width, 1), [b' ' | b'\t']) {
        width += 1;
    }

    width
}

fn document_indentation_error(input: &Input, indentation: &[u8]) -> Option<usize> {
    for index in 0..indentation.len() {
        match input.peek(index, 1) {
            [] | [b'\n' | b'\r'] => return None,
            [byte] if *byte == indentation[0] => {}
            _ => return Some(index),
        }
    }

    None
}

/// Whether the current line, after `width` leading whitespace bytes, is the
/// closing marker. The marker's own indentation is left attached to the
/// `DocumentEnd` token rather than stripped as trivia.
#[inline]
fn document_line_is_closing_marker(input: &Input, width: usize, label: &[u8]) -> bool {
    input.peek(width, label.len()) == label
        && input.peek(width + label.len(), 1).first().is_none_or(|byte| !is_part_of_identifier(byte))
}

/// Whether the line beginning at relative `offset` (just past a line terminator)
/// is the closing marker. Used to recognise the terminator that immediately
/// precedes the marker, which a heredoc/nowdoc drops from the string value.
#[inline]
fn document_next_line_is_closing_marker(input: &Input, offset: usize, label: &[u8]) -> bool {
    let mut width = 0;
    while matches!(input.peek(offset + width, 1), [b' ' | b'\t']) {
        width += 1;
    }

    input.peek(offset + width, label.len()) == label
        && input.peek(offset + width + label.len(), 1).first().is_none_or(|byte| !is_part_of_identifier(byte))
}

#[inline]
fn read_start_of_heredoc_document(input: &Input, double_quoted: bool, prefix_len: usize) -> (usize, usize, usize) {
    let total = input.len();
    let base = input.current_offset();

    // Start reading after the prefix (if any) and the fixed opener (3 bytes).
    let mut pos = base + 3 + prefix_len;
    let mut whitespaces = 0;
    while pos < total && input.read_at(pos).is_ascii_whitespace() {
        whitespaces += 1;
        pos += 1;
    }

    // The label (or delimiter) starts after:
    //   prefix + 3 bytes + whitespace bytes + an extra offset:
    //      if double-quoted: 2 bytes (opening and closing quotes around the label)
    //      else: 1 byte.
    let mut length = 3 + prefix_len + whitespaces + if double_quoted { 2 } else { 1 };

    let mut label_length = 1; // Start with at least one byte for the label.
    let mut terminated = false; // For double-quoted heredoc, to track the closing quote.
    loop {
        let pos = base + length;
        // Bail out gracefully if we run past the input or hit a byte that the caller's
        // earlier validation should have rejected: returning the accumulated `(length,
        // whitespaces, label_length)` lets the lexer produce a malformed-heredoc token
        // instead of panicking.
        if pos >= total {
            return (length, whitespaces, label_length);
        }

        let byte = *input.read_at(pos);
        if byte == b'\n' {
            // Newline ends the label.
            length += 1;
            return (length, whitespaces, label_length);
        } else if byte == b'\r' {
            // Handle CRLF sequences
            if pos + 1 < total && *input.read_at(pos + 1) == b'\n' {
                length += 2;
            } else {
                length += 1;
            }
            return (length, whitespaces, label_length);
        } else if is_part_of_identifier(&byte) && (!double_quoted || !terminated) {
            // For both unquoted and double-quoted (before the closing quote) heredoc,
            // a valid identifier character is part of the label.
            length += 1;
            label_length += 1;
        } else if double_quoted && !terminated && byte == b'"' {
            // In a double-quoted heredoc, a double quote terminates the label.
            length += 1;
            terminated = true;
        } else {
            // Malformed heredoc label: stop scanning and let the caller surface a parse error.
            return (length, whitespaces, label_length);
        }
    }
}

#[inline]
fn read_start_of_nowdoc_document(input: &Input, prefix_len: usize) -> (usize, usize, usize) {
    let total = input.len();
    let base = input.current_offset();

    let mut pos = base + 3 + prefix_len;
    let mut whitespaces = 0;
    while pos < total && input.read_at(pos).is_ascii_whitespace() {
        whitespaces += 1;
        pos += 1;
    }

    // For nowdoc, the fixed extra offset is always 2.
    let mut length = 3 + prefix_len + whitespaces + 2;

    let mut label_length = 1;
    let mut terminated = false;
    loop {
        let pos = base + length;
        if pos >= total {
            // Bail out gracefully on truncated input; surfacing the accumulated state lets the
            // lexer report a parse error instead of panicking.
            return (length, whitespaces, label_length);
        }
        let byte = *input.read_at(pos);

        if byte == b'\n' {
            // A newline indicates the end of the label.
            length += 1;
            return (length, whitespaces, label_length);
        } else if byte == b'\r' {
            // Handle CRLF sequences
            if pos + 1 < total && *input.read_at(pos + 1) == b'\n' {
                length += 2;
            } else {
                length += 1;
            }
            return (length, whitespaces, label_length);
        } else if is_part_of_identifier(&byte) && !terminated {
            // For nowdoc, identifier characters contribute to the label until terminated.
            length += 1;
            label_length += 1;
        } else if !terminated && byte == b'\'' {
            // A single quote terminates the nowdoc label.
            length += 1;
            terminated = true;
        } else {
            // Malformed nowdoc label: stop scanning and let the caller surface a parse error.
            return (length, whitespaces, label_length);
        }
    }
}

#[inline]
fn read_literal_string(input: &Input, quote: u8, prefix_len: usize) -> (TokenKind, usize) {
    let total = input.len();
    let start = input.current_offset();
    let skip = prefix_len + 1; // prefix + opening quote
    let mut length = skip;

    let bytes = input.peek(skip, total - start - skip);
    loop {
        let scan_start = length - skip;
        match memchr2(quote, b'\\', &bytes[scan_start..]) {
            Some(pos) => {
                let abs_pos = scan_start + pos;
                let byte = bytes[abs_pos];

                if byte == b'\\' {
                    length = skip + abs_pos + 2;
                    if length > total - start {
                        return (TokenKind::PartialLiteralString, total - start);
                    }
                } else {
                    length = skip + abs_pos + 1; // +1 for the closing quote
                    return (TokenKind::LiteralString, length);
                }
            }
            None => {
                // No quote or backslash found - EOF
                return (TokenKind::PartialLiteralString, total - start);
            }
        }
    }
}

#[inline]
fn read_until_end_of_variable_interpolation(input: &Input, from: usize) -> u32 {
    let total = input.len();
    let base = input.current_offset();
    // `offset` is relative to the current position.
    let mut offset = from;

    loop {
        let abs = base + offset;
        if abs >= total {
            // End of input.
            break;
        }

        // Pattern 1: If the current byte is part of an identifier, simply advance.
        if is_part_of_identifier(input.read_at(abs)) {
            offset += 1;
            continue;
        }

        // Pattern 2: If the current byte is a '[' then we enter a bracketed interpolation.
        if *input.read_at(abs) == b'[' {
            offset += 1;
            let mut nesting = 0;
            loop {
                let abs_inner = base + offset;
                if abs_inner >= total {
                    break;
                }
                let b = input.read_at(abs_inner);
                if *b == b']' {
                    offset += 1;
                    if nesting == 0 {
                        break;
                    }

                    nesting -= 1;
                } else if *b == b'[' {
                    offset += 1;
                    nesting += 1;
                } else if b.is_ascii_whitespace() {
                    // Do not include whitespace.
                    break;
                } else {
                    offset += 1;
                }
            }
            // When bracketed interpolation is processed, exit the loop.
            break;
        }

        // Pattern 3: Check for "->" followed by a valid identifier start.
        if base + offset + 2 < total
            && *input.read_at(abs) == b'-'
            && *input.read_at(base + offset + 1) == b'>'
            && is_start_of_identifier(input.read_at(base + offset + 2))
        {
            offset += 3;
            // Consume any following identifier characters.
            while base + offset < total && is_part_of_identifier(input.read_at(base + offset)) {
                offset += 1;
            }
            break;
        }

        // Pattern 4: Check for "?->" followed by a valid identifier start.
        if base + offset + 3 < total
            && *input.read_at(abs) == b'?'
            && *input.read_at(base + offset + 1) == b'-'
            && *input.read_at(base + offset + 2) == b'>'
            && is_start_of_identifier(input.read_at(base + offset + 3))
        {
            offset += 4;
            while base + offset < total && is_part_of_identifier(input.read_at(base + offset)) {
                offset += 1;
            }
            break;
        }

        // None of the expected patterns matched: exit the loop.
        break;
    }

    offset as u32
}

/// Scan forward from a `{$`/`${` brace interpolation to the offset just past
/// its matching `}` (tracking `{`/`}` nesting), or to end-of-input if the
/// interpolation is never closed.
///
/// The expression inside `{$...}` is real PHP and may contain nested string
/// literals - e.g. `"{$a["key"]}"` - whose own `{`/`}` bytes must not be
/// counted as interpolation braces (consider `"{$a["}"]}"`). Nested `'`, `"`,
/// and `` ` `` strings are therefore skipped wholesale, honouring `\` escapes,
/// so a `}` inside a nested string neither closes the interpolation early nor
/// is miscounted.
#[inline]
fn read_until_end_of_brace_interpolation(input: &Input, from: usize) -> u32 {
    let total = input.len();
    let base = input.current_offset();
    let mut offset = from;
    let mut nesting = 0;

    loop {
        let abs = base + offset;
        if abs >= total {
            break;
        }
        match *input.read_at(abs) {
            b'}' => {
                offset += 1;
                if nesting == 0 {
                    break;
                }

                nesting -= 1;
            }
            b'{' => {
                offset += 1;
                nesting += 1;
            }
            quote @ (b'\'' | b'"' | b'`') => {
                offset += 1;
                loop {
                    let abs = base + offset;
                    if abs >= total {
                        break;
                    }
                    match *input.read_at(abs) {
                        b'\\' => offset += 2,
                        b if b == quote => {
                            offset += 1;
                            break;
                        }
                        _ => offset += 1,
                    }
                }
            }
            _ => {
                offset += 1;
            }
        }
    }

    offset as u32
}

/// Reports whether `bytes` hold nothing but whitespace and comments.
fn is_trivia(mut bytes: &[u8]) -> bool {
    loop {
        bytes = match bytes {
            [] => return true,
            [b' ' | b'\t' | b'\n' | b'\r', rest @ ..] => rest,
            _ => match scan_comment(bytes) {
                Some((_, length)) => &bytes[length..],
                None => return false,
            },
        };
    }
}

/// Scans the comment that `bytes` start with, if any, and returns its kind and length.
fn scan_comment(bytes: &[u8]) -> Option<(TokenKind, usize)> {
    match bytes {
        [b'/', b'/', rest @ ..] => Some((TokenKind::SingleLineComment, 2 + scan_single_line_comment(rest))),
        [b'#', rest @ ..] if !rest.starts_with(b"[") => {
            Some((TokenKind::HashComment, 1 + scan_single_line_comment(rest)))
        }
        [b'/', b'*', rest @ ..] => {
            let length = scan_multi_line_comment(rest)?;
            let kind = if rest.starts_with(b"*") && length > 2 {
                TokenKind::DocBlockComment
            } else {
                TokenKind::MultiLineComment
            };

            Some((kind, 2 + length))
        }
        _ => None,
    }
}

/// Scan a multi-line comment using SIMD-accelerated search.
/// Returns Some(length) including the closing */, or None if unterminated.
#[inline]
fn scan_multi_line_comment(bytes: &[u8]) -> Option<usize> {
    // Use SIMD to find */ quickly
    memmem::find(bytes, b"*/").map(|pos| pos + 2)
}

/// Scan a single-line comment using SIMD-accelerated search.
/// Returns the length of the comment body (not including the //).
/// Stops at newline or ?>.
#[inline]
fn scan_single_line_comment(bytes: &[u8]) -> usize {
    let mut pos = 0;
    while pos < bytes.len() {
        match memchr::memchr3(b'\n', b'\r', b'?', &bytes[pos..]) {
            Some(offset) => {
                let found_pos = pos + offset;
                match bytes[found_pos] {
                    b'\n' | b'\r' => return found_pos,
                    b'?' => {
                        // Check if it's ?>
                        if found_pos + 1 < bytes.len() && bytes[found_pos + 1] == b'>' {
                            // Also check for whitespace before ?>
                            if found_pos > 0 && bytes[found_pos - 1].is_ascii_whitespace() {
                                return found_pos - 1;
                            }
                            return found_pos;
                        }
                        // Not ?>, continue searching
                        pos = found_pos + 1;
                    }
                    // `memchr3` only matches the three bytes we asked for; any other value here would
                    // indicate a memchr bug. Treat it as end-of-comment so the lexer keeps making progress.
                    _ => return found_pos,
                }
            }
            None => return bytes.len(),
        }
    }

    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_double_quote_reference(input: &Input, prefix_len: usize) -> Option<(TokenKind, usize)> {
        let mut position = input.current_offset() + prefix_len + 1;
        while position < input.len() {
            let byte = *input.read_at(position);
            if byte == b'"' {
                break;
            }
            if byte == b'\\' {
                position += 2;
                continue;
            }
            if position + 1 < input.len() {
                let next = *input.read_at(position + 1);
                if (byte == b'$' && (is_start_of_identifier(&next) || next == b'{')) || (byte == b'{' && next == b'$') {
                    return None;
                }
            }
            position += 1;
        }
        Some(read_literal_string(input, b'"', prefix_len))
    }

    fn check_double_quote_body(body: &[u8]) {
        for prefix in [b"".as_slice(), b"b", b"B"] {
            for leading in [b"".as_slice(), b"ignored "] {
                let mut bytes = leading.to_vec();
                bytes.extend_from_slice(prefix);
                bytes.push(b'"');
                bytes.extend_from_slice(body);
                let mut input = Input::new(FileId::zero(), &bytes);
                input.skip(leading.len());
                assert_eq!(
                    read_literal_double_quote_string(&input, prefix.len()),
                    read_double_quote_reference(&input, prefix.len()),
                    "source: {bytes:?}"
                );
            }
        }
    }

    #[test]
    fn double_quote_scan_matches_reference() {
        const ALPHABET: [u8; 8] = [b'a', 0xff, b'"', b'\\', b'$', b'{', b'}', 0];
        for length in 0..=5 {
            for mut value in 0..ALPHABET.len().pow(length) {
                let mut body = Vec::new();
                for _ in 0..length {
                    body.push(ALPHABET[value % ALPHABET.len()]);
                    value /= ALPHABET.len();
                }
                check_double_quote_body(&body);
            }
        }
        for special in [b"\\{$\"".as_slice(), b"{$", b"$\xff", b"\\\\\"", b"\\", b"$1\""] {
            let mut body = vec![b'a'; 257];
            body.extend_from_slice(special);
            check_double_quote_body(&body);
        }
    }
}
