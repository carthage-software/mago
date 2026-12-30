use crate::language_server::ServerConfig;

use super::harness::Harness;
use super::harness::client_capabilities;
use super::tool_excludes::codes;

const CONFIG: &str = r#"
[guard]
excludes = ["Excluded.php"]
baseline = "guard.toml"

[[guard.perimeter.rules]]
namespace = "App\\Domain\\"
permit = ["@self", "@native"]
"#;

const BASELINE: &str = r#"
variant = "strict"

[[entries."Listed.php".issues]]
code = "disallowed-use"
start_line = 2
end_line = 2
"#;

fn source(class: &str) -> String {
    format!(
        "<?php namespace App\\Domain;\n\nuse App\\Infra\\Entity;\n\nfinal class {class} extends Entity implements \\Countable {{ public function count(): int {{ return 0; }} }}\n"
    )
}

async fn breaches(h: &mut Harness) -> Vec<(String, usize)> {
    let mut breaches: Vec<_> = codes(h)
        .await
        .into_iter()
        .map(|(uri, codes)| {
            let count = codes.iter().filter(|code| code.starts_with("disallowed-")).count();
            (uri.rsplit('/').next().unwrap().to_owned(), count)
        })
        .filter(|(_, count)| *count > 0)
        .collect();
    breaches.sort_unstable();
    breaches
}

#[tokio::test]
async fn guard_issues_follow_the_guard_settings() {
    let [breach, listed, excluded] = ["Breach", "Listed", "Excluded"].map(source);
    let files = [
        ("mago.toml", CONFIG),
        ("guard.toml", BASELINE),
        ("Entity.php", "<?php namespace App\\Infra; abstract class Entity {}\n"),
        ("Breach.php", breach.as_str()),
        ("Listed.php", listed.as_str()),
        ("Excluded.php", excluded.as_str()),
    ];
    let mut h = Harness::start(&files).await;
    assert_eq!(breaches(&mut h).await, [("Breach.php".to_owned(), 2), ("Listed.php".to_owned(), 1)]);

    h.open("Breach.php", &breach.replace("Infra", "Domain")).await;
    let published = codes(&mut h).await;
    assert!(published[&h.url("Breach.php")].iter().all(|code| !code.starts_with("disallowed-")), "{published:?}");
    h.edit("Breach.php", &breach).await;
    assert_eq!(breaches(&mut h).await, [("Breach.php".to_owned(), 2)]);

    // The guard reports on its own, and `--no-guard` turns it off.
    for (guard, expected) in [(true, 2), (false, 0)] {
        let config = ServerConfig { analyzer: false, linter: false, guard, ..ServerConfig::default() };
        let mut h = Harness::start_with(&files, config, client_capabilities()).await;
        assert_eq!(breaches(&mut h).await.len(), expected);
    }
}
