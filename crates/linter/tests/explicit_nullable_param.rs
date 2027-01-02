use std::borrow::Cow;
use std::sync::Arc;

use indoc::indoc;
use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_linter::Linter;
use mago_linter::registry::RuleRegistry;
use mago_linter::settings::Settings;
use mago_names::resolver::NameResolver;
use mago_syntax::parser::parse_file;
use mago_text_edit::ApplyResult;
use mago_text_edit::TextEditor;

fn lint_and_fix(code: &str) -> String {
    let arena = LocalArena::new();
    let file = File::ephemeral(Cow::Owned(b"test.php".to_vec()), Cow::Owned(code.as_bytes().to_vec()));
    let program = parse_file(&arena, &file);
    let resolved_names = NameResolver::new(&arena).resolve(program);
    let settings = Settings::default();
    let only = ["explicit-nullable-param".to_string(), "sensitive-parameter".to_string()];
    let registry = RuleRegistry::build(&settings, Some(&only), true);
    let linter = Linter::from_registry(&arena, Arc::new(registry), settings.php_version);

    let mut editor = TextEditor::new(code.as_bytes());
    for (file_id, batches) in linter.lint(&file, program, &resolved_names).to_edit_batches() {
        assert_eq!(file_id, file.id, "edits for another file");
        for (rule, _, edits) in batches {
            assert_eq!(editor.apply_unique_batch(edits, None::<fn(&[u8]) -> bool>), ApplyResult::Applied, "{rule:?}");
        }
    }

    String::from_utf8_lossy(&editor.finish()).into_owned()
}

#[test]
fn nullable_type_and_sensitive_parameter_attribute_at_the_same_offset() {
    let fixed = lint_and_fix(indoc! {"
        <?php

        interface Resolver
        {
            public function check(Countable $token = null): bool;

            public function union(int|string $token = null): bool;

            public function intersection(Countable&Traversable $token = null): bool;
        }
    "});

    assert_eq!(
        fixed,
        indoc! {r"
            <?php

            interface Resolver
            {
                public function check(#[\SensitiveParameter] ?Countable $token = null): bool;

                public function union(#[\SensitiveParameter] null|int|string $token = null): bool;

                public function intersection(#[\SensitiveParameter] null|(Countable&Traversable) $token = null): bool;
            }
        "}
    );
}
