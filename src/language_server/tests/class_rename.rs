use super::harness::Harness;
use super::references::{check_rename, check_renames, refuse_rename};

#[tokio::test]
async fn class_rename_declines_literal_callable_receivers_and_new_name_capture() {
    for expression in [
        "['C', 'run']",
        "'C::run'",
        "['\\C', 'run']",
        "'\\c::run'",
        "[\"\\x43\", 'run']",
        "[$key => 'C', 1 => 'run']",
        "['C', 'run', ...$items]",
        "[...['C'], 'run']",
        "['C', $method]",
        "['Changed', 'run']",
        "'Changed::run'",
    ] {
        let source = format!(
            "<?php class C {{ static function run(): void {{}} }} $key = 0; $items = []; $method = 'run'; $cb = {expression};"
        );
        refuse_rename(&source, "C {", "Changed").await;
    }
}

#[tokio::test]
async fn class_rename_preserves_unrelated_runtime_names_and_class_expressions() {
    let declaration = "<?php namespace Lib; class C { static function run(): void {} }";
    let caller = "<?php class C { static function run(): void {} } $a = 'C::run'; $b = ['C', 'run']; $c = [\\Lib\\C::class, 'run']; \\Lib\\C::run();";

    check_renames(
        &[("a.php", declaration), ("b.php", caller)],
        &["C {"],
        "Changed",
        &[&declaration.replace("class C", "class Changed"), &caller.replace("\\Lib\\C", "\\Lib\\Changed")],
    )
    .await;
}

#[tokio::test]
async fn class_callable_guards_keep_only_possible_last_receiver_values() {
    for expression in [
        "[0 => 'C', 1 => 'run', 0 => 'Other']",
        "[0 => 'C', 1 => 'run', ...$items, 0 => 'Other']",
        "[$key => 'Other', 1 => 'run']",
    ] {
        let source = format!(
            "<?php class C {{}} class Other {{ static function run(): void {{}} }} $key = 0; $items = []; $cb = {expression}; new C();"
        );
        let expected = source.replace("class C", "class Changed").replace("new C()", "new Changed()");
        check_rename(&source, &["C {"], "Changed", &expected).await;
    }
    let source = "<?php class C { static function run(): void {} } $cb = ['C', 'run']; new C();";
    let expected = source.replace("class C", "class c").replace("new C()", "new c()");
    check_rename(source, &["C {"], "c", &expected).await;
}

#[tokio::test]
async fn class_rename_clears_constructor_errors_when_the_definition_arrives_last() {
    let declaration = "<?php namespace Entity; class Contact { public function __construct(public string $name) {} }";
    let fixture = "<?php namespace App; use Entity\\Contact;
        interface Manager { public function persist(object $value): void; }
        final class Fixtures {
            private const array CONTACTS = ['A', 'B'];
            public function load(Manager $manager): void { $this->populate($manager); }
            private function populate(Manager $manager): void {
                foreach (self::CONTACTS as $name) { $manager->persist(new Contact(name: $name)); }
            }
        }";
    for buffers in [false, true] {
        let mut h = Harness::start_analysis(&[("Contact.php", declaration), ("Fixtures.php", fixture)]).await;
        if buffers {
            h.open("Contact.php", declaration).await;
            h.open("Fixtures.php", fixture).await;
        }
        h.diagnostics().await;
        for (version, rename) in [(2, true), (3, false)] {
            for (name, original) in [("Fixtures.php", fixture), ("Contact.php", declaration)] {
                let source = if rename { original.replace("Contact", "SomePerson") } else { original.to_owned() };
                if buffers {
                    h.change(name, &source, version).await;
                } else {
                    h.write(name, &source);
                    h.watched(name, 2).await;
                }
                let publications = h.diagnostics().await;
                let diagnostics = publications
                    .iter()
                    .find(|entry| entry["uri"] == h.url("Fixtures.php"))
                    .expect("the fixture's diagnostics must refresh after each edit")["diagnostics"]
                    .as_array()
                    .unwrap();
                if name == "Fixtures.php" {
                    assert!(diagnostics.iter().any(|issue| issue["code"] == "non-existent-class"), "{diagnostics:#?}");
                } else {
                    assert!(diagnostics.iter().all(|issue| issue["severity"] != 1), "{diagnostics:#?}");
                }
            }
        }
    }
}
