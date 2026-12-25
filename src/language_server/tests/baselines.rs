use crate::config::LoadOptions;
use crate::language_server::ServerConfig;

use super::harness::Harness;
use super::harness::client_capabilities;
use super::restarts::changed;
use super::restarts::restarted;
use super::tool_excludes::codes;
use super::tool_excludes::fixes;

const SOURCE: &str =
    "<?php\n\ndeclare(strict_types=1);\n\n$a = (integer) '1';\n$b = (integer) '2';\necho strlen();\n\n\n\n\n\n\n\n";
const STRICT: &str = "variant = \"strict\"\n\n[[entries.\"a.php\".issues]]\ncode = \"too-few-arguments\"\nstart_line = 6\nend_line = 6\n";

fn loose(count: usize) -> String {
    format!(
        "variant = \"loose\"\n\n[[issues]]\nfile = \"a.php\"\ncode = \"deprecated-cast\"\nmessage = \"Usage of deprecated cast `(integer)`.\"\ncount = {count}\n"
    )
}

/// How many deprecated casts and missing arguments the server last reported in `a.php`.
async fn reported(h: &mut Harness) -> (usize, usize) {
    let codes = codes(h).await.remove(&h.url("a.php")).unwrap();
    let count = |code: &str| codes.iter().filter(|reported| *reported == code).count();
    (count("deprecated-cast"), count("too-few-arguments"))
}

#[tokio::test]
async fn baselines_hide_the_issues_and_fixes_of_their_own_tool() {
    let config = "[linter]\nbaseline = \"baselines/lint.toml\"\n\n[analyzer]\nbaseline = \"./analysis.toml\"\n";
    let lint = loose(1);
    let files =
        [("mago.toml", config), ("baselines/lint.toml", lint.as_str()), ("analysis.toml", STRICT), ("a.php", SOURCE)];
    let mut h = Harness::start(&files).await;
    assert_eq!(reported(&mut h).await, (1, 0));
    assert_eq!(fixes(&mut h, "a.php").await.iter().filter(|code| *code == "deprecated-cast").count(), 1);

    // Only the strict baseline depends on lines.
    h.open("a.php", &SOURCE.replacen('\n', "\n\n", 1)).await;
    assert_eq!(reported(&mut h).await, (1, 1));
    h.edit("a.php", SOURCE).await;
    assert_eq!(reported(&mut h).await, (1, 0));

    changed(&mut h, "baselines/lint.toml", &loose(2), 2).await;
    restarted(&mut h).await;
    assert_eq!(reported(&mut h).await, (0, 0));
    assert!(!fixes(&mut h, "a.php").await.contains(&"deprecated-cast".to_owned()));

    changed(&mut h, "analysis.toml", "variant = \"loose\"\nissues = []\n", 2).await;
    restarted(&mut h).await;
    assert_eq!(reported(&mut h).await, (0, 1));
}

#[tokio::test]
async fn explicit_configurations_find_baselines_in_the_workspace_and_missing_ones_are_named() {
    let external = tempfile::tempdir().unwrap();
    let file = external.path().join("launch.toml");
    std::fs::write(&file, "[linter]\nbaseline = \"lint.toml\"\n\n[analyzer]\nbaseline = \"missing.toml\"\n").unwrap();
    let launch = LoadOptions { file: Some(file), ..LoadOptions::default() };
    let config = ServerConfig { configuration: launch.load().unwrap(), launch, ..ServerConfig::default() };
    let mut h =
        Harness::start_with(&[("lint.toml", &loose(2)), ("a.php", SOURCE)], config, client_capabilities()).await;

    let warning = h.client.await_notification("window/showMessage").await;
    let warning = warning["params"]["message"].as_str().unwrap();
    let missing = h.workspace.canonicalize().unwrap().join("missing.toml");
    assert!(warning.contains(&format!("cannot read the baseline {}", missing.display())), "{warning}");
    assert_eq!(reported(&mut h).await, (0, 1));

    changed(&mut h, "missing.toml", STRICT, 1).await;
    restarted(&mut h).await;
    assert_eq!(reported(&mut h).await, (0, 0));
}
