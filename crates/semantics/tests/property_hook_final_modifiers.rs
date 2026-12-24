use std::borrow::Cow;

use mago_allocator::LocalArena;

use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_semantics::SemanticsChecker;
use mago_syntax::parser::parse_file;

fn semantics_messages(source: &str) -> Vec<String> {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Borrowed(b"test.php"), Cow::Owned(source.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    assert!(program.errors.is_empty(), "test source did not parse: {:?}", program.errors);

    let names = NameResolver::new(&arena).resolve(program);
    let issues = SemanticsChecker::new(PHPVersion::PHP84).check(&file, program, &names);

    issues
        .iter()
        .filter(|issue| issue.code.as_deref() == Some("semantics"))
        .map(|issue| issue.message.to_string())
        .collect()
}

#[test]
fn final_hook_without_body_on_abstract_property_is_rejected() {
    for (source, expected) in [
        ("abstract class A { abstract public $p { final get; } }", "Hook `get` for property `A::$p`"),
        ("abstract class A { abstract public $p { final set; } }", "Hook `set` for property `A::$p`"),
        ("abstract class A { abstract public $p { final get; set {} } }", "Hook `get` for property `A::$p`"),
        ("abstract class A { abstract protected $p { final get; } }", "Hook `get` for property `A::$p`"),
        ("abstract class A { abstract public $p { FINAL get; } }", "Hook `get` for property `A::$p`"),
        ("trait T { abstract public $p { final get; } }", "Hook `get` for property `T::$p`"),
        ("interface I { public $p { final get; } }", "Hook `get` for property `I::$p`"),
    ] {
        assert_eq!(
            semantics_messages(&format!("<?php {source}")),
            [format!("{expected} cannot be both abstract and final.")],
            "{source}"
        );
    }
}

#[test]
fn each_final_hook_without_body_on_abstract_property_is_reported() {
    assert_eq!(
        semantics_messages("<?php abstract class A { abstract public $p { final get; final set; } }"),
        [
            "Hook `get` for property `A::$p` cannot be both abstract and final.",
            "Hook `set` for property `A::$p` cannot be both abstract and final.",
        ]
    );
}

#[test]
fn final_hook_without_body_on_concrete_property_reports_only_the_missing_body() {
    assert_eq!(
        semantics_messages("<?php class A { public $p { final get; } }"),
        ["Non-abstract property hook `get` must have a body."]
    );
}

#[test]
fn final_hook_on_private_property_is_rejected() {
    for (source, expected) in [
        ("class A { private $p { final get { return 1; } } }", "Hook `get` for property `A::$p`"),
        ("class A { private $p { final set { $this->p = $value; } } }", "Hook `set` for property `A::$p`"),
        ("class A { private int $p = 1 { final get => $this->p; } }", "Hook `get` for property `A::$p`"),
        ("class A { private $p { FINAL get { return 1; } } }", "Hook `get` for property `A::$p`"),
        ("trait T { private $p { final get { return 1; } } }", "Hook `get` for property `T::$p`"),
        ("$a = new class { private $p { final get { return 1; } } };", "Hook `get` for property `class@anonymous::$p`"),
    ] {
        assert_eq!(
            semantics_messages(&format!("<?php {source}")),
            [format!("{expected} cannot be both final and private.")],
            "{source}"
        );
    }
}

#[test]
fn final_hook_on_abstract_private_property_reports_both_hook_rules() {
    let messages = semantics_messages("<?php abstract class A { abstract private $p { final get; } }");

    assert!(messages.contains(&"Hook `get` for property `A::$p` cannot be both final and private.".to_string()));
    assert!(messages.contains(&"Hook `get` for property `A::$p` cannot be both abstract and final.".to_string()));
}

#[test]
fn final_hook_is_allowed_when_it_is_neither_abstract_nor_private() {
    for source in [
        "class A { public $p { final get { return 1; } } }",
        "class A { protected $p { final get { return 1; } } }",
        "abstract class A { abstract public $p { final get { return 1; } set; } }",
        "abstract class A { abstract public $p { get; final set {} } }",
        "class A { public private(set) int $p = 1 { final get => $this->p; } }",
        "class A { protected private(set) int $p = 1 { final set { $this->p = $value; } } }",
        "class A { private $p { get { return 1; } } }",
    ] {
        assert!(semantics_messages(&format!("<?php {source}")).is_empty(), "{source}");
    }
}
