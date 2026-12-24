use std::borrow::Cow;

use mago_allocator::LocalArena;

use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_semantics::SemanticsChecker;
use mago_syntax::parser::parse_file;

fn has_semantics_issue(source: &str, version: PHPVersion) -> bool {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"test.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(program.errors.is_empty(), "test source did not parse: {:?}", program.errors);

    let names = NameResolver::new(&arena).resolve(program);
    let issues = SemanticsChecker::new(version).check(&file, program, &names);

    issues.iter().any(|issue| issue.code.as_deref() == Some("semantics"))
}

#[test]
fn empty_statement_before_namespace_is_allowed() {
    assert!(!has_semantics_issue("<?php ; namespace Foo;", PHPVersion::new(8, 0, 0)));
}

#[test]
fn closing_tag_before_namespace_is_allowed() {
    for source in
        ["<?php ?>\n<?php namespace Foo;", "<?php ?>\r\n<?php namespace Foo;", "<?php ?>\r<?php namespace Foo;"]
    {
        assert!(!has_semantics_issue(source, PHPVersion::new(8, 0, 0)), "{source:?}");
    }
}

#[test]
fn inline_html_before_namespace_is_rejected() {
    for source in ["<?php ?>\n\n<?php namespace Foo;", "\n<?php namespace Foo;"] {
        assert!(has_semantics_issue(source, PHPVersion::new(8, 5, 0)), "{source:?}");
    }
}

#[test]
fn other_statement_before_namespace_is_rejected() {
    assert!(has_semantics_issue("<?php echo 1; namespace Foo;", PHPVersion::new(8, 5, 0)));
}

#[test]
fn empty_statement_before_strict_types_is_allowed_on_php_8_5() {
    for source in ["<?php ; declare(strict_types=1);", "<?php ?>\n<?php declare(strict_types=1);"] {
        assert!(!has_semantics_issue(source, PHPVersion::new(8, 5, 0)), "{source:?}");
    }
}

#[test]
fn empty_statement_before_strict_types_is_rejected_before_php_8_5() {
    for source in ["<?php ; declare(strict_types=1);", "<?php ?>\n<?php declare(strict_types=1);"] {
        assert!(has_semantics_issue(source, PHPVersion::new(8, 4, 0)), "{source:?}");
    }
}
