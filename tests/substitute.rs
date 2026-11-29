use std::path::Path;
use std::process::Command;
use std::process::Output;

fn analyze(workspace: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mago"))
        .args(["--no-version-check", "--colors", "never", "--threads", "2", "analyze"])
        .args(arguments)
        .current_dir(workspace)
        .output()
        .unwrap()
}

#[test]
fn substituted_file_uses_the_baseline_of_the_original() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("mago.toml"), "[source]\npaths = ['src']\n\n[analyzer]\nbaseline = 'baseline.toml'\n")
        .unwrap();
    let source = b"<?php\n\nfunction foo(mixed $value): string\n{\n    return $value;\n}\n";
    std::fs::write(root.join("src/Foo.php"), source).unwrap();

    assert!(analyze(root, &["--generate-baseline"]).status.success());

    let original = root.join("src/Foo.php");
    let copy = root.join("copy.php");
    std::fs::write(&copy, source).unwrap();
    let mapping = format!("{}={}", original.display(), copy.display());
    let output = analyze(root, &["--substitute", &mapping]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));

    let mutant = root.join("mutant.php");
    std::fs::write(&mutant, b"<?php\n\nfunction foo(mixed $value): string\n{\n    return 1;\n}\n").unwrap();
    let mapping = format!("{}={}", original.display(), mutant.display());
    let output = analyze(root, &["--substitute", &mapping, "--reporting-format", "emacs"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("src/Foo.php:5:12"));
}
