use std::fmt::Write;
use std::path::Path;
use std::process::Command;
use std::process::Output;

const FILES: usize = 64;
const LINES: usize = 20;

fn workspace() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("src");
    std::fs::create_dir(&source).unwrap();
    std::fs::write(directory.path().join("mago.toml"), "[source]\npaths = [\"src\"]\n").unwrap();
    for file in 0..FILES {
        let mut code = String::from("<?php\n\n");
        for line in 0..LINES {
            writeln!(code, "$file{file:02}_{line} = array( {line} );").unwrap();
        }

        std::fs::write(source.join(format!("file{file:02}.php")), code).unwrap();
    }

    directory
}

fn run(workspace: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mago"))
        .args(["--no-version-check", "--colors", "never", "--threads", "8"])
        .args(arguments)
        .env("MAGO_LOG", "info")
        .current_dir(workspace)
        .output()
        .unwrap()
}

fn assert_diffs_are_whole_and_sorted(arguments: &[&str]) {
    let directory = workspace();
    let output = run(directory.path(), arguments);
    let output = String::from_utf8_lossy(&output.stdout);
    let diffs: Vec<_> = output.split("diff of ").skip(1).collect();

    assert_eq!(diffs.len(), FILES, "{output}");
    for (file, diff) in diffs.into_iter().enumerate() {
        assert!(diff.starts_with(&format!("'src/file{file:02}.php':\n--- original\n+++ modified\n")), "{diff}");
        for line in 0..LINES {
            assert!(diff.contains(&format!("\n-$file{file:02}_{line} = array( {line} );\n")), "{diff}");
        }
    }
}

#[test]
fn format_prints_whole_diffs_sorted_by_file_name() {
    assert_diffs_are_whole_and_sorted(&["format", "--dry-run"]);
}

#[test]
fn lint_fix_prints_whole_diffs_sorted_by_file_name() {
    assert_diffs_are_whole_and_sorted(&["lint", "--only", "array-style", "--fix", "--dry-run"]);
}

#[test]
fn format_reports_parse_errors_sorted_by_file_name() {
    let directory = workspace();
    for file in 0..FILES {
        std::fs::write(directory.path().join(format!("src/file{file:02}.php")), "<?php\nfunction (\n").unwrap();
    }

    let output = run(directory.path(), &["format", "--check"]);
    let log = String::from_utf8_lossy(&output.stderr);
    let files: Vec<_> =
        log.lines().filter_map(|line| line.split("Failed to parse file '").nth(1)?.split('\'').next()).collect();
    let expected: Vec<_> = (0..FILES).map(|file| format!("src/file{file:02}.php")).collect();

    assert_eq!(files, expected, "{log}");
}
