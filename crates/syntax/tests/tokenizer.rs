#![allow(clippy::panic_in_result_fn)]

use mago_database::file::FileId;
use pretty_assertions::assert_eq;

use mago_syntax_core::input::Input;

use mago_syntax::error::SyntaxError;
use mago_syntax::lexer::Lexer;
use mago_syntax::settings::LexerSettings;
use mago_syntax::token::DocumentKind;
use mago_syntax::token::TokenKind;

#[test]
fn test_shebang() -> Result<(), SyntaxError> {
    let code = b"#!/usr/bin/env php\n<?php";
    let expected = &[TokenKind::InlineShebang, TokenKind::OpenTag];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_base_integers() -> Result<(), SyntaxError> {
    let code = b"<?php 0x 0o 0b 0X 0O 0B 0o9 0b2 0xg 0o2 0b1 0xF";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_emoji_attribute() -> Result<(), SyntaxError> {
    let code = "<?php #️⃣[Foo] class Bar {}".as_bytes();
    let expected = &[TokenKind::OpenTag, TokenKind::Whitespace, TokenKind::HashComment];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_casts() -> Result<(), SyntaxError> {
    let code = b"hello <?= ( string ) + - / ??= ?-> ... ( int   ) (integer    ) (    double) ( void ) &&  ?> world";
    let expected = &[
        TokenKind::InlineText,
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::StringCast,
        TokenKind::Whitespace,
        TokenKind::Plus,
        TokenKind::Whitespace,
        TokenKind::Minus,
        TokenKind::Whitespace,
        TokenKind::Slash,
        TokenKind::Whitespace,
        TokenKind::QuestionQuestionEqual,
        TokenKind::Whitespace,
        TokenKind::QuestionMinusGreaterThan,
        TokenKind::Whitespace,
        TokenKind::DotDotDot,
        TokenKind::Whitespace,
        TokenKind::IntCast,
        TokenKind::Whitespace,
        TokenKind::IntegerCast,
        TokenKind::Whitespace,
        TokenKind::DoubleCast,
        TokenKind::Whitespace,
        TokenKind::VoidCast,
        TokenKind::Whitespace,
        TokenKind::AmpersandAmpersand,
        TokenKind::Whitespace,
        TokenKind::CloseTag,
        TokenKind::InlineText,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_empty_multiline_comments() -> Result<(), SyntaxError> {
    let code = b"<?php /**/ /***/ ?>";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::MultiLineComment,
        TokenKind::Whitespace,
        TokenKind::DocBlockComment,
        TokenKind::Whitespace,
        TokenKind::CloseTag,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_callable_token() -> Result<(), SyntaxError> {
    let code = b"<?php function foo(callable $bar) {}";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Function,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::LeftParenthesis,
        TokenKind::Callable,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::RightParenthesis,
        TokenKind::Whitespace,
        TokenKind::LeftBrace,
        TokenKind::RightBrace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_assignment_operators() -> Result<(), SyntaxError> {
    let code = b"<?php
        =
        +=
        -=
        *=
        /=
        %=
        **=
        .=
        &=
        |=
        ^=
        <<=
        >>=
        ??=
    ";

    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::PlusEqual,
        TokenKind::Whitespace,
        TokenKind::MinusEqual,
        TokenKind::Whitespace,
        TokenKind::AsteriskEqual,
        TokenKind::Whitespace,
        TokenKind::SlashEqual,
        TokenKind::Whitespace,
        TokenKind::PercentEqual,
        TokenKind::Whitespace,
        TokenKind::AsteriskAsteriskEqual,
        TokenKind::Whitespace,
        TokenKind::DotEqual,
        TokenKind::Whitespace,
        TokenKind::AmpersandEqual,
        TokenKind::Whitespace,
        TokenKind::PipeEqual,
        TokenKind::Whitespace,
        TokenKind::CaretEqual,
        TokenKind::Whitespace,
        TokenKind::LeftShiftEqual,
        TokenKind::Whitespace,
        TokenKind::RightShiftEqual,
        TokenKind::Whitespace,
        TokenKind::QuestionQuestionEqual,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_heredoc_with_label_name_inside() -> Result<(), SyntaxError> {
    let code = b"<?php

$a = <<<PHP

PHPDOC <-- this is part of the heredoc.

PHP12  <-- so is this.

PHP;

echo $a;
";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::StringPart,
        TokenKind::StringPart,
        TokenKind::StringPart,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
        TokenKind::Echo,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_heredoc_with_label_prefix_identifier_inside() -> Result<(), SyntaxError> {
    let code = b"<?php

$a = <<<PHP
    PHP_MAJOR_VERSION == 5;
    PHPx_FOO
    PHP
";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_nowdoc_with_label_prefix_identifier_inside() -> Result<(), SyntaxError> {
    let code = b"<?php

$a = <<<'PHP'
    PHP_MAJOR_VERSION == 5;
    PHPx_FOO
    PHP
";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Nowdoc),
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_nowdoc_with_label_name_inside() -> Result<(), SyntaxError> {
    let code = b"<?php

$a = <<<'PHP'

PHPDOC <-- this is part of the nowdoc.

PHP12  <-- so is this.

PHP;

echo $a;
";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Nowdoc),
        TokenKind::StringPart,
        TokenKind::StringPart,
        TokenKind::StringPart,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
        TokenKind::Echo,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_unterminated_multiple_comment() {
    let code = b"<?php /* hello";
    let expected = &[TokenKind::OpenTag, TokenKind::Whitespace];

    match test_lexer(code, expected) {
        Ok(()) => panic!("expected error"),
        Err(SyntaxError::UnexpectedEndOfFile(_, position)) => {
            assert_eq!(position.offset, 14);
        }
        Err(err) => panic!("unexpected error: {err}"),
    }
}

#[test]
fn test_unterminated_docblock_comment() {
    let code = b"<?php /** hello";
    let expected = &[TokenKind::OpenTag, TokenKind::Whitespace];

    match test_lexer(code, expected) {
        Ok(()) => panic!("expected error"),
        Err(SyntaxError::UnexpectedEndOfFile(_, position)) => {
            assert_eq!(position.offset, 15);
        }
        Err(err) => panic!("unexpected error: {err}"),
    }
}

#[test]
fn test_namespace() -> Result<(), SyntaxError> {
    let code = b"<?php use Foo\\{Bar, Baz}";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Use,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::NamespaceSeparator,
        TokenKind::LeftBrace,
        TokenKind::Identifier,
        TokenKind::Comma,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::RightBrace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_comments() -> Result<(), SyntaxError> {
    let code = b"
            Testing Comment Types:
            <?php
            // This is a single-line comment
            ++ /* This is a
            multi-line comment */
            /** This is a DocBlock comment */
            -- ; # Another single-line comment
            ?> hello
        ";

    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::SingleLineComment,
        TokenKind::Whitespace,
        TokenKind::PlusPlus,
        TokenKind::Whitespace,
        TokenKind::MultiLineComment,
        TokenKind::Whitespace,
        TokenKind::DocBlockComment,
        TokenKind::Whitespace,
        TokenKind::MinusMinus,
        TokenKind::Whitespace,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
        TokenKind::HashComment,
        TokenKind::Whitespace,
        TokenKind::CloseTag,
        TokenKind::InlineText,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_single_line_comments() -> Result<(), SyntaxError> {
    let code = b"<?php // this is a single-line comment ?> hello <?php // another single-line comment ?> world";

    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::SingleLineComment,
        TokenKind::Whitespace,
        TokenKind::CloseTag,
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::SingleLineComment,
        TokenKind::Whitespace,
        TokenKind::CloseTag,
        TokenKind::InlineText,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_keywords() -> Result<(), SyntaxError> {
    let mut code: Vec<u8> = vec![b'<', b'?', b'p', b'h', b'p', b' '];
    let mut expected = vec![TokenKind::OpenTag, TokenKind::Whitespace];
    for (value, kind) in &KEYWORD_TYPES {
        code.extend(value.to_vec());
        code.extend(b" ");

        expected.push(*kind);
        expected.push(TokenKind::Whitespace);
    }

    code.extend(b"();");

    expected.push(TokenKind::LeftParenthesis);
    expected.push(TokenKind::RightParenthesis);
    expected.push(TokenKind::Semicolon);

    test_lexer(code.as_slice(), &expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_halt() -> Result<(), SyntaxError> {
    let code = b"hello <?= echo + __halt_compiler ( ) ;  echo 'unreachable';";
    let expected = &[
        TokenKind::InlineText,
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::Echo,
        TokenKind::Whitespace,
        TokenKind::Plus,
        TokenKind::Whitespace,
        TokenKind::HaltCompiler,
        TokenKind::Whitespace,
        TokenKind::LeftParenthesis,
        TokenKind::Whitespace,
        TokenKind::RightParenthesis,
        TokenKind::Whitespace,
        TokenKind::Semicolon,
        TokenKind::InlineText,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_halt_with_comments() -> Result<(), SyntaxError> {
    let code = b"<?php __halt_compiler /* a */ ( /** b */ ) // c\n# d\n;/* e */";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::HaltCompiler,
        TokenKind::Whitespace,
        TokenKind::MultiLineComment,
        TokenKind::Whitespace,
        TokenKind::LeftParenthesis,
        TokenKind::Whitespace,
        TokenKind::DocBlockComment,
        TokenKind::Whitespace,
        TokenKind::RightParenthesis,
        TokenKind::Whitespace,
        TokenKind::SingleLineComment,
        TokenKind::Whitespace,
        TokenKind::HashComment,
        TokenKind::Whitespace,
        TokenKind::Semicolon,
        TokenKind::InlineText,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_halt_keyword_after_object_operator_is_a_name() -> Result<(), SyntaxError> {
    let code =
        b"<?php $a->__halt_compiler();$a?->__HALT_COMPILER;$a-> /* b */ # c\n__halt_compiler();__halt_compiler();<?php";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::MinusGreaterThan,
        TokenKind::HaltCompiler,
        TokenKind::LeftParenthesis,
        TokenKind::RightParenthesis,
        TokenKind::Semicolon,
        TokenKind::Variable,
        TokenKind::QuestionMinusGreaterThan,
        TokenKind::HaltCompiler,
        TokenKind::Semicolon,
        TokenKind::Variable,
        TokenKind::MinusGreaterThan,
        TokenKind::Whitespace,
        TokenKind::MultiLineComment,
        TokenKind::Whitespace,
        TokenKind::HashComment,
        TokenKind::Whitespace,
        TokenKind::HaltCompiler,
        TokenKind::LeftParenthesis,
        TokenKind::RightParenthesis,
        TokenKind::Semicolon,
        TokenKind::HaltCompiler,
        TokenKind::LeftParenthesis,
        TokenKind::RightParenthesis,
        TokenKind::Semicolon,
        TokenKind::InlineText,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_halt_keyword_after_a_finished_member_access_halts() -> Result<(), SyntaxError> {
    let code = b"<?php $a->b;__halt_compiler();$a->c";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::MinusGreaterThan,
        TokenKind::Identifier,
        TokenKind::Semicolon,
        TokenKind::HaltCompiler,
        TokenKind::LeftParenthesis,
        TokenKind::RightParenthesis,
        TokenKind::Semicolon,
        TokenKind::InlineText,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_identifiers() -> Result<(), SyntaxError> {
    let code = b"hello <?php FooBar Foo\\Bar Foo\\\\Bar::class;";
    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::QualifiedIdentifier,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::NamespaceSeparator,
        TokenKind::FullyQualifiedIdentifier,
        TokenKind::ColonColon,
        TokenKind::Class,
        TokenKind::Semicolon,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_nss() -> Result<(), SyntaxError> {
    let code = b"<?php use Foo\\{};";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Use,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::NamespaceSeparator,
        TokenKind::LeftBrace,
        TokenKind::RightBrace,
        TokenKind::Semicolon,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_numbers() -> Result<(), SyntaxError> {
    let code = b"hello <?php 123 123.456 0x123 0b101 0o123 4e-2;";
    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Whitespace,
        TokenKind::LiteralFloat,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Whitespace,
        TokenKind::LiteralFloat,
        TokenKind::Semicolon,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_emojis() -> Result<(), SyntaxError> {
    let code = "hello <?php final readonly class 🐘 { const 🦀 = 🐱 + 🦊; }".as_bytes();
    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Final,
        TokenKind::Whitespace,
        TokenKind::Readonly,
        TokenKind::Whitespace,
        TokenKind::Class,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::LeftBrace,
        TokenKind::Whitespace,
        TokenKind::Const,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::Plus,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
        TokenKind::RightBrace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_single_quote_literal_string() -> Result<(), SyntaxError> {
    let code = b"hello <?php 'hello world';";
    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::LiteralString,
        TokenKind::Semicolon,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_partial_single_quote_literal_string() -> Result<(), SyntaxError> {
    let code = b"hello <?php 'hello world";
    let expected = &[TokenKind::InlineText, TokenKind::OpenTag, TokenKind::Whitespace, TokenKind::PartialLiteralString];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_double_quote_literal_string() -> Result<(), SyntaxError> {
    let code = b"hello <?php \"hello world\";";
    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::LiteralString,
        TokenKind::Semicolon,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_partial_double_quote_literal_string() -> Result<(), SyntaxError> {
    let code = b"hello <?php \"hello world";
    let expected = &[TokenKind::InlineText, TokenKind::OpenTag, TokenKind::Whitespace, TokenKind::PartialLiteralString];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_variables() -> Result<(), SyntaxError> {
    let code = b"hello <?php $foo $foo_bar $fooBar $foo123 $foo_123 $foo_123_bar $$bar ${bar};";
    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Dollar,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::DollarLeftBrace,
        TokenKind::Identifier,
        TokenKind::RightBrace,
        TokenKind::Semicolon,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_literal_nowdoc_heredoc() -> Result<(), SyntaxError> {
    let code = b"
            hello
            <?php

            $foo = <<<'EOF'
                hello world
            EOF;

            $bar = <<<FOF
                hello world
            FOF;
        ";

    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Nowdoc),
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_heredoc() -> Result<(), SyntaxError> {
    let code = b"
                hello
                <?php

                $foo = <<<e
                    hello
                    {$bar[${'baz'}]->{'qux'}}
                    ${bar[${'baz'}]->{'qux'}}
                    $bar
                    $baz->qux
                    $baz?->qux
                    $baz[1+2]
                    \\${bar[1]->{'qux'}}
                    \\$bar
                    \\$baz->qux
                    \\$baz?->qux
                    \\$baz[1+2]
                    world
                e;
            ";

    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::LeftBracket,
        TokenKind::DollarLeftBrace,
        TokenKind::LiteralString,
        TokenKind::RightBrace,
        TokenKind::RightBracket,
        TokenKind::MinusGreaterThan,
        TokenKind::LeftBrace,
        TokenKind::LiteralString,
        TokenKind::RightBrace,
        TokenKind::RightBrace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::DollarLeftBrace,
        TokenKind::StringVariableName,
        TokenKind::LeftBracket,
        TokenKind::DollarLeftBrace,
        TokenKind::LiteralString,
        TokenKind::RightBrace,
        TokenKind::RightBracket,
        TokenKind::MinusGreaterThan,
        TokenKind::LeftBrace,
        TokenKind::LiteralString,
        TokenKind::RightBrace,
        TokenKind::RightBrace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::MinusGreaterThan,
        TokenKind::Identifier,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::QuestionMinusGreaterThan,
        TokenKind::Identifier,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::LeftBracket,
        TokenKind::OffsetNumber,
        TokenKind::Plus,
        TokenKind::OffsetNumber,
        TokenKind::RightBracket,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_lossless_when_interpolation_runs_across_nested_heredoc_content() {
    let code = b"<?php\n\ndeclare(strict_types1=);\n\n/** @param non-empty-string $s */\nfuncti\n    echo $s;\n}\n\nfunction probe(string $name): void\n{\n    $message = <<<EOT\nHello, {$void\n{\n    $message = <<<EOT\nHello, {$name}!\nEOT;\n\n    takes_non_empty($message);\n}\n";

    let input = Input::new(FileId::zero(), code);
    let mut lexer = Lexer::new(input, LexerSettings::default());
    let mut reconstructed = Vec::with_capacity(code.len());

    while let Some(result) = lexer.advance() {
        let token = match result {
            Ok(token) => token,
            Err(err) => panic!("unexpected lexer error: {err}"),
        };

        reconstructed.extend_from_slice(token.value);
    }

    assert_eq!(code, reconstructed.as_slice());
}

#[test]
fn test_double_quote_string() -> Result<(), SyntaxError> {
    let code = b"
            hello
            <?php

            $foo = \"hello
            {$bar[${'baz'}]->{'qux'}}
            ${bar[${'baz'}]->{'qux'}}
            $bar
            $baz->qux
            $baz?->qux
            $baz[1+2]
            \\${bar[1]->{'qux'}}
            \\$bar
            \\$baz->qux
            \\$baz?->qux
            \\$baz[1+2]
            world\";

            $bar = \"$foo\\\"\";
        ";

    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::LeftBracket,
        TokenKind::DollarLeftBrace,
        TokenKind::LiteralString,
        TokenKind::RightBrace,
        TokenKind::RightBracket,
        TokenKind::MinusGreaterThan,
        TokenKind::LeftBrace,
        TokenKind::LiteralString,
        TokenKind::RightBrace,
        TokenKind::RightBrace,
        TokenKind::StringPart,
        TokenKind::DollarLeftBrace,
        TokenKind::StringVariableName,
        TokenKind::LeftBracket,
        TokenKind::DollarLeftBrace,
        TokenKind::LiteralString,
        TokenKind::RightBrace,
        TokenKind::RightBracket,
        TokenKind::MinusGreaterThan,
        TokenKind::LeftBrace,
        TokenKind::LiteralString,
        TokenKind::RightBrace,
        TokenKind::RightBrace,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::MinusGreaterThan,
        TokenKind::Identifier,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::QuestionMinusGreaterThan,
        TokenKind::Identifier,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::LeftBracket,
        TokenKind::OffsetNumber,
        TokenKind::Plus,
        TokenKind::OffsetNumber,
        TokenKind::RightBracket,
        TokenKind::StringPart,
        TokenKind::DoubleQuote,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::StringPart,
        TokenKind::DoubleQuote,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_escape() -> Result<(), SyntaxError> {
    let code = r#"<?= "\033]8;;{$attr['href']}\033\\{$value}\033]8;;\033\\" . FOO;"#;

    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::LeftBracket,
        TokenKind::LiteralString,
        TokenKind::RightBracket,
        TokenKind::RightBrace,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::RightBrace,
        TokenKind::StringPart,
        TokenKind::DoubleQuote,
        TokenKind::Whitespace,
        TokenKind::Dot,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_sep_literal_num() -> Result<(), SyntaxError> {
    let code = "<?= 1_200;";

    let expected = &[TokenKind::EchoTag, TokenKind::Whitespace, TokenKind::LiteralInteger, TokenKind::Semicolon];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_escape_in_string() -> Result<(), SyntaxError> {
    let code = r#"<?= "$foo->bar\nvar";"#;

    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::MinusGreaterThan,
        TokenKind::Identifier,
        TokenKind::StringPart,
        TokenKind::DoubleQuote,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_dynamic_array_key_in_string_interpolation() -> Result<(), SyntaxError> {
    let code = r#"<?= "{$a["foo_$n"]}";"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::LeftBracket,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::DoubleQuote,
        TokenKind::RightBracket,
        TokenKind::RightBrace,
        TokenKind::DoubleQuote,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_braced_dynamic_array_key_in_string_interpolation() -> Result<(), SyntaxError> {
    let code = r#"<?= "{$a["foo_{$n}"]}";"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::LeftBracket,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::RightBrace,
        TokenKind::DoubleQuote,
        TokenKind::RightBracket,
        TokenKind::RightBrace,
        TokenKind::DoubleQuote,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_deeply_nested_string_interpolation_hits_recursion_limit() {
    let depth = 65;
    let mut code = Vec::from(&b"<?php \""[..]);
    for _ in 0..depth {
        code.extend_from_slice(b"{$a[\"");
    }
    code.push(b'x');
    for _ in 0..depth {
        code.extend_from_slice(b"\"]}");
    }
    code.extend_from_slice(b"\";");

    let input = Input::new(FileId::zero(), &code);
    let mut lexer = Lexer::new(input, LexerSettings::default());

    loop {
        match lexer.advance() {
            Some(Err(SyntaxError::RecursionLimitExceeded(..))) => break,
            Some(Err(error)) => panic!("expected recursion limit error, got {error}"),
            Some(Ok(_)) => {}
            None => panic!("expected deeply nested interpolation to exceed the recursion limit"),
        }
    }
}

#[test]
fn test_brace_in_nested_string_in_braced_interpolation() -> Result<(), SyntaxError> {
    let code = r#"<?= "{$a["}"]}";"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::LeftBracket,
        TokenKind::LiteralString,
        TokenKind::RightBracket,
        TokenKind::RightBrace,
        TokenKind::DoubleQuote,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_braced_string_interpolation() -> Result<(), SyntaxError> {
    let code = r#"<?= "a {$a} b";"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::RightBrace,
        TokenKind::StringPart,
        TokenKind::DoubleQuote,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_namespaced_constant_in_braced_string_interpolation() -> Result<(), SyntaxError> {
    let code = r#"<?= "{$arr[A\B::VALUE]}";"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::LeftBracket,
        TokenKind::QualifiedIdentifier,
        TokenKind::ColonColon,
        TokenKind::Identifier,
        TokenKind::RightBracket,
        TokenKind::RightBrace,
        TokenKind::DoubleQuote,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_fully_qualified_constant_in_braced_string_interpolation() -> Result<(), SyntaxError> {
    let code = r#"<?= "{$arr[\Foo\Bar::VALUE]}";"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::LeftBracket,
        TokenKind::FullyQualifiedIdentifier,
        TokenKind::ColonColon,
        TokenKind::Identifier,
        TokenKind::RightBracket,
        TokenKind::RightBrace,
        TokenKind::DoubleQuote,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_use_fully_qualified() -> Result<(), SyntaxError> {
    let code = r"<?php use \Foo\{Bar,Baz};";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Use,
        TokenKind::Whitespace,
        TokenKind::FullyQualifiedIdentifier,
        TokenKind::NamespaceSeparator,
        TokenKind::LeftBrace,
        TokenKind::Identifier,
        TokenKind::Comma,
        TokenKind::Identifier,
        TokenKind::RightBrace,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_binary_string_prefix_single_quoted() -> Result<(), SyntaxError> {
    let code = b"<?php b'hello' B'world'";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::LiteralString,
        TokenKind::Whitespace,
        TokenKind::LiteralString,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_binary_string_prefix_double_quoted_literal() -> Result<(), SyntaxError> {
    let code = b"<?php b\"hello\" B\"world\"";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::LiteralString,
        TokenKind::Whitespace,
        TokenKind::LiteralString,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_binary_string_prefix_double_quoted_interpolated() -> Result<(), SyntaxError> {
    let code = b"<?php b\"hello $name\"";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::DoubleQuote,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_binary_string_prefix_heredoc() -> Result<(), SyntaxError> {
    let code = b"<?php b<<<EOT\nhello\nEOT;";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_binary_string_prefix_nowdoc() -> Result<(), SyntaxError> {
    let code = b"<?php b<<<'EOT'\nhello\nEOT;";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Nowdoc),
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_binary_string_prefix_heredoc_double_quoted() -> Result<(), SyntaxError> {
    let code = b"<?php b<<<\"EOT\"\nhello\nEOT;";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_b_identifier_not_followed_by_string() -> Result<(), SyntaxError> {
    // 'b' not followed by string delimiter should still be an identifier
    let code = b"<?php b + 1";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Identifier,
        TokenKind::Whitespace,
        TokenKind::Plus,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_unrecognized_byte_inside_bracket_interpolation_surfaces_error() {
    let code: &[u8] = b"<?php\n\"$a[-0\x00x0]\";";
    let input = Input::new(FileId::zero(), code);
    let mut lexer = Lexer::new(input, LexerSettings::default());

    let mut saw_error = false;
    while let Some(result) = lexer.advance() {
        if let Err(SyntaxError::UnrecognizedToken(_, byte, _)) = result {
            assert_eq!(byte, 0, "expected the NUL byte to be reported as unrecognized");
            saw_error = true;
            break;
        }
    }

    assert!(saw_error, "lexer should surface the unrecognized NUL byte instead of silently terminating");
}

fn test_lexer(code: &[u8], expected_kinds: &[TokenKind]) -> Result<(), SyntaxError> {
    test_lexer_with_settings(code, expected_kinds, LexerSettings::default())
}

fn test_lexer_with_settings(
    code: &[u8],
    expected_kinds: &[TokenKind],
    settings: LexerSettings,
) -> Result<(), SyntaxError> {
    let input = Input::new(FileId::zero(), code);
    let mut lexer = Lexer::new(input, settings);

    let mut tokens = Vec::new();
    let mut error = None;
    while let Some(result) = lexer.advance() {
        let token = match result {
            Ok(token) => token,
            Err(err) => {
                error = Some(err);

                break;
            }
        };

        tokens.push(token);
    }

    assert_eq!(expected_kinds, tokens.iter().map(|t| t.kind).collect::<Vec<_>>());
    if let Some(err) = error {
        return Err(err);
    }

    let mut found: Vec<u8> = Vec::new();
    for token in &tokens {
        found.extend_from_slice(token.value);
    }

    assert_eq!(code, found.as_slice());

    Ok(())
}

#[test]
fn test_short_tags_disabled_treats_short_open_tag_as_inline_text() -> Result<(), SyntaxError> {
    let settings = LexerSettings { enable_short_tags: false };

    // `<?` should be treated as inline text when short tags are disabled
    // The lexer returns a single InlineText token containing everything
    let code = b"hello <? world";
    let expected = &[TokenKind::InlineText];
    test_lexer_with_settings(code, expected, settings)?;

    // `<?php` should still work
    let code = b"hello <?php echo 1;";
    let expected = &[
        TokenKind::InlineText,
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Echo,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Semicolon,
    ];
    test_lexer_with_settings(code, expected, settings)?;

    // `<?=` should still work
    let code = b"hello <?= $x ?> world";
    let expected = &[
        TokenKind::InlineText,
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::CloseTag,
        TokenKind::InlineText,
    ];
    test_lexer_with_settings(code, expected, settings)?;

    // XML declaration should be treated as inline text (multiple tokens)
    // "<?xml version=\"1.0\"?>", then PHP code
    let code = b"<?xml version=\"1.0\"?><?php echo 1;";
    let expected = &[
        TokenKind::InlineText, // <?xml version="1.0"?>
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Echo,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Semicolon,
    ];
    test_lexer_with_settings(code, expected, settings)?;

    Ok(())
}

#[test]
fn test_short_tags_enabled_treats_short_open_tag_as_php() -> Result<(), SyntaxError> {
    let settings = LexerSettings { enable_short_tags: true };

    // `<?` should be treated as PHP open tag when short tags are enabled
    let code = b"hello <? echo 1; ?> world";
    let expected = &[
        TokenKind::InlineText,
        TokenKind::ShortOpenTag,
        TokenKind::Whitespace,
        TokenKind::Echo,
        TokenKind::Whitespace,
        TokenKind::LiteralInteger,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
        TokenKind::CloseTag,
        TokenKind::InlineText,
    ];
    test_lexer_with_settings(code, expected, settings)?;

    Ok(())
}

#[test]
fn test_invalid_octal_literal_is_parse_error() {
    let code = b"<?=08;";
    let expected = &[TokenKind::EchoTag];

    let Err(SyntaxError::UnexpectedToken(_, byte, position)) = test_lexer(code, expected) else {
        panic!("expected SyntaxError::UnexpectedToken");
    };

    assert_eq!(byte, b'8');
    assert_eq!(position.offset, 4);
}

#[test]
fn test_double_quoted_escaped_backslash_before_braced_interpolation() -> Result<(), SyntaxError> {
    let code = r#"<?= "\\{$string}";"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::DoubleQuote,
        TokenKind::StringPart, // \\
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::RightBrace,
        TokenKind::DoubleQuote,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_heredoc_escaped_backslash_before_braced_interpolation() -> Result<(), SyntaxError> {
    let code = b"<?php $x = <<<EOF\n\\\\{$string}\nEOF;\n";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::RightBrace,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_shell_execute_escaped_backslash_before_braced_interpolation() -> Result<(), SyntaxError> {
    let code = r#"<?= `\\{$string}`;"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::Backtick,
        TokenKind::StringPart, // \\
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::RightBrace,
        TokenKind::Backtick,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_heredoc_single_backslash_escapes_brace() -> Result<(), SyntaxError> {
    let code = b"<?php $x = <<<EOF\n\\{$string}\nEOF;\n";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_shell_execute_single_backslash_escapes_brace() -> Result<(), SyntaxError> {
    let code = r#"<?= `\{$string}`;"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::Backtick,
        TokenKind::StringPart, // \{
        TokenKind::Variable,   // $string
        TokenKind::StringPart, // }
        TokenKind::Backtick,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_heredoc_triple_backslash_before_braced_interpolation() -> Result<(), SyntaxError> {
    let code = b"<?php $x = <<<EOF\n\\\\\\{$string}\nEOF;\n";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_heredoc_quadruple_backslash_before_braced_interpolation() -> Result<(), SyntaxError> {
    let code = b"<?php $x = <<<EOF\n\\\\\\\\{$string}\nEOF;\n";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::StringPart,
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::RightBrace,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_shell_execute_triple_backslash_before_braced_interpolation() -> Result<(), SyntaxError> {
    let code = r#"<?= `\\\{$string}`;"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::Backtick,
        TokenKind::StringPart, // \\\{
        TokenKind::Variable,   // $string
        TokenKind::StringPart, // }
        TokenKind::Backtick,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_shell_execute_quadruple_backslash_before_braced_interpolation() -> Result<(), SyntaxError> {
    let code = r#"<?= `\\\\{$string}`;"#;
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::Backtick,
        TokenKind::StringPart, // \\\\
        TokenKind::LeftBrace,
        TokenKind::Variable,
        TokenKind::RightBrace,
        TokenKind::Backtick,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_heredoc_escaped_backslash_before_dollar_interpolation() -> Result<(), SyntaxError> {
    let code = b"<?php $x = <<<EOF\n\\\\$string\nEOF;\n";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::StringPart,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_shell_execute_escaped_backslash_before_dollar_interpolation() -> Result<(), SyntaxError> {
    let code = r"<?= `\\$string`;";
    let expected = &[
        TokenKind::EchoTag,
        TokenKind::Whitespace,
        TokenKind::Backtick,
        TokenKind::StringPart, // \\
        TokenKind::Variable,   // $string
        TokenKind::Backtick,
        TokenKind::Semicolon,
    ];

    test_lexer(code.as_bytes(), expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_heredoc_no_interpolation_without_dollar() -> Result<(), SyntaxError> {
    let code = b"<?php $x = <<<EOF\n\\\\{foo}\nEOF;\n";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::StringPart,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

#[test]
fn test_heredoc_escaped_backslash_before_dollar_brace_interpolation() -> Result<(), SyntaxError> {
    let code = b"<?php $x = <<<EOF\n\\\\${string}\nEOF;\n";
    let expected = &[
        TokenKind::OpenTag,
        TokenKind::Whitespace,
        TokenKind::Variable,
        TokenKind::Whitespace,
        TokenKind::Equal,
        TokenKind::Whitespace,
        TokenKind::DocumentStart(DocumentKind::Heredoc),
        TokenKind::StringPart,
        TokenKind::DollarLeftBrace,
        TokenKind::StringVariableName,
        TokenKind::RightBrace,
        TokenKind::Whitespace,
        TokenKind::DocumentEnd,
        TokenKind::Semicolon,
        TokenKind::Whitespace,
    ];

    test_lexer(code, expected).map_err(|err| {
        panic!("unexpected error: {err}");
    })
}

pub const KEYWORD_TYPES: [(&[u8], TokenKind); 84] = [
    (b"eval", TokenKind::Eval),
    (b"die", TokenKind::Die),
    (b"empty", TokenKind::Empty),
    (b"isset", TokenKind::Isset),
    (b"unset", TokenKind::Unset),
    (b"exit", TokenKind::Exit),
    (b"enddeclare", TokenKind::EndDeclare),
    (b"endswitch", TokenKind::EndSwitch),
    (b"endwhile", TokenKind::EndWhile),
    (b"endforeach", TokenKind::EndForeach),
    (b"endfor", TokenKind::EndFor),
    (b"endif", TokenKind::EndIf),
    (b"from", TokenKind::From),
    (b"and", TokenKind::And),
    (b"or", TokenKind::Or),
    (b"xor", TokenKind::Xor),
    (b"print", TokenKind::Print),
    (b"readonly", TokenKind::Readonly),
    (b"global", TokenKind::Global),
    (b"match", TokenKind::Match),
    (b"abstract", TokenKind::Abstract),
    (b"array", TokenKind::Array),
    (b"as", TokenKind::As),
    (b"break", TokenKind::Break),
    (b"case", TokenKind::Case),
    (b"catch", TokenKind::Catch),
    (b"class", TokenKind::Class),
    (b"clone", TokenKind::Clone),
    (b"continue", TokenKind::Continue),
    (b"const", TokenKind::Const),
    (b"declare", TokenKind::Declare),
    (b"default", TokenKind::Default),
    (b"do", TokenKind::Do),
    (b"echo", TokenKind::Echo),
    (b"elseif", TokenKind::ElseIf),
    (b"else", TokenKind::Else),
    (b"enum", TokenKind::Enum),
    (b"extends", TokenKind::Extends),
    (b"false", TokenKind::False),
    (b"finally", TokenKind::Finally),
    (b"final", TokenKind::Final),
    (b"fn", TokenKind::Fn),
    (b"foreach", TokenKind::Foreach),
    (b"for", TokenKind::For),
    (b"function", TokenKind::Function),
    (b"goto", TokenKind::Goto),
    (b"if", TokenKind::If),
    (b"include_once", TokenKind::IncludeOnce),
    (b"include", TokenKind::Include),
    (b"implements", TokenKind::Implements),
    (b"interface", TokenKind::Interface),
    (b"instanceof", TokenKind::Instanceof),
    (b"namespace", TokenKind::Namespace),
    (b"new", TokenKind::New),
    (b"null", TokenKind::Null),
    (b"private", TokenKind::Private),
    (b"protected", TokenKind::Protected),
    (b"public", TokenKind::Public),
    (b"require_once", TokenKind::RequireOnce),
    (b"require", TokenKind::Require),
    (b"return", TokenKind::Return),
    (b"static", TokenKind::Static),
    (b"switch", TokenKind::Switch),
    (b"throw", TokenKind::Throw),
    (b"trait", TokenKind::Trait),
    (b"true", TokenKind::True),
    (b"try", TokenKind::Try),
    (b"use", TokenKind::Use),
    (b"var", TokenKind::Var),
    (b"yield", TokenKind::Yield),
    (b"while", TokenKind::While),
    (b"insteadof", TokenKind::Insteadof),
    (b"list", TokenKind::List),
    (b"self", TokenKind::Self_),
    (b"parent", TokenKind::Parent),
    (b"__dir__", TokenKind::DirConstant),
    (b"__file__", TokenKind::FileConstant),
    (b"__line__", TokenKind::LineConstant),
    (b"__function__", TokenKind::FunctionConstant),
    (b"__class__", TokenKind::ClassConstant),
    (b"__method__", TokenKind::MethodConstant),
    (b"__trait__", TokenKind::TraitConstant),
    (b"__namespace__", TokenKind::NamespaceConstant),
    (b"__halt_compiler", TokenKind::HaltCompiler),
];

fn first_lexer_error(code: &[u8]) -> Option<SyntaxError> {
    let mut lexer = Lexer::new(Input::new(FileId::zero(), code), LexerSettings::default());
    while let Some(result) = lexer.advance() {
        if let Err(error) = result {
            return Some(error);
        }
    }

    None
}

#[test]
fn test_document_with_invalid_body_indentation_is_parse_error() {
    let cases: [(&[u8], u8, u32); 10] = [
        (b"<?php\n$x = <<<A\n  b\n    A;\n", b'b', 18),
        (b"<?php\n$x = <<<'A'\n  b\n    A;\n", b'b', 20),
        (b"<?php\n$x = <<<A\n \tb\n    A;\n", b'\t', 17),
        (b"<?php\n$x = <<<A\n\t b\n\t\tA;\n", b' ', 17),
        (b"<?php\n$x = <<<A\n\t A;\n", b' ', 17),
        (b"<?php\n$x = <<<A\n  {$y}\n    A;\n", b'{', 18),
        (b"<?php\n$x = <<<A\n$y\n  A;\n", b'$', 16),
        (b"<?php\n$x = <<<A\n\t\ta\n \n\t\tA;\n", b' ', 20),
        (b"<?php\r\n$x = <<<A\r\n  b\r\n    A;\r\n", b'b', 20),
        (b"<?php\n$x = <<<'A'\n \tb\n    A;\n", b'\t', 19),
    ];

    for (code, expected_byte, expected_offset) in cases {
        let Some(SyntaxError::UnexpectedToken(_, byte, position)) = first_lexer_error(code) else {
            panic!("expected SyntaxError::UnexpectedToken for {:?}", String::from_utf8_lossy(code));
        };

        assert_eq!((byte, position.offset), (expected_byte, expected_offset), "{:?}", String::from_utf8_lossy(code));
    }
}

#[test]
fn test_document_with_valid_body_indentation_has_no_error() {
    let cases: [&[u8]; 10] = [
        b"<?php\n$x = <<<A\n    a\n\n  \n    b\n    A;\n",
        b"<?php\n$x = <<<A\n      a\n    A;\n",
        b"<?php\n$x = <<<A\n    a {$y} b\n    A;\n",
        b"<?php\n$x = <<<A\n\t\ta\n\t\tA;\n",
        b"<?php\n$x = <<<A\nb\nA;\n",
        b"<?php\n$x = <<<A\n  \t b\n  A;\n",
        b"<?php\r\n$x = <<<A\r\n    b\r\n    A;\r\n",
        b"<?php\n$x = <<<A\n    {$y(<<<B\n  c\n  B)}\n    A;\n",
        b"<?php\n$x = <<<'A'\n    a\n\n    A;\n",
        b"<?php\n$x = <<<A\n    $y\n    A;\n",
    ];

    for code in cases {
        assert!(first_lexer_error(code).is_none(), "{:?}", String::from_utf8_lossy(code));
    }
}
