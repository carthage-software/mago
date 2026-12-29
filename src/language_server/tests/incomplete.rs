use serde_json::Value;

use super::harness::Harness;
use super::harness::has;

async fn at_end(h: &mut Harness, method: &str, source: &str) -> Value {
    h.at_offset(method, "a.php", source, source.len()).await
}

#[tokio::test]
async fn unfinished_bodies_keep_local_scope_and_member_types() {
    let declarations = "<?php class Leaf { public int $value; public function work(int $number): void {} } ";
    for body in [
        "function test(Leaf $leaf) { $leaf->",
        "function test(Leaf $leaf) { if (true) { $leaf->",
        "class C { function test(Leaf $leaf) { $leaf->",
        "namespace { class C { function test(Leaf $leaf) { $leaf->",
    ] {
        let source = format!("{declarations}{body}");
        let mut h = Harness::start(&[("a.php", &source)]).await;
        let items = h.complete(&source, source.len()).await;
        assert!(has(&items, "work"), "{body}: {items:?}");
        let changed = source.strip_suffix("$leaf->").unwrap().to_owned() + "$";
        h.open("a.php", &source).await;
        h.change("a.php", &changed, 2).await;
        let items = h.complete(&changed, changed.len()).await;
        assert!(has(&items, "$leaf"), "{body}: {items:?}");
    }
}

#[tokio::test]
async fn unfinished_argument_lists_keep_the_callee_and_active_parameter() {
    let declarations = "<?php class Leaf { public function work(array $items, int $count): void {} } ";
    for expression in ["$leaf->work(", "$leaf->work([1, 2], "] {
        let source = format!("{declarations} function test(Leaf $leaf) {{ {expression}");
        let mut h = Harness::start(&[("a.php", &source)]).await;
        let help = at_end(&mut h, "textDocument/signatureHelp", &source).await;
        assert!(help["signatures"][0]["label"].as_str().is_some_and(|label| label.contains("work")), "{help}");
        assert_eq!(help["activeParameter"], u32::from(expression.contains(',')), "{help}");
    }
}

#[tokio::test]
async fn unfinished_assignment_keeps_navigation_and_reports_a_parse_error() {
    let source = "<?php class Leaf {} function test() { $leaf = new Leaf()";
    let mut h = Harness::start(&[("a.php", source)]).await;
    h.open("a.php", source).await;
    let symbols = h.for_doc("textDocument/documentSymbol", "a.php").await;
    assert!(symbols.as_array().unwrap().iter().any(|symbol| symbol["name"] == "test"), "{symbols}");
    let definition = h.at_offset("textDocument/definition", "a.php", source, source.rfind("Leaf").unwrap()).await;
    assert_eq!(definition["uri"], h.url("a.php"), "{definition}");
    let diagnostics = h.diagnostics().await;
    assert!(
        diagnostics.iter().any(|message| message["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["code"] == "parse")),
        "{diagnostics:?}"
    );
}

#[tokio::test]
async fn unclosed_control_heads_keep_narrowing_in_their_existing_bodies() {
    let declarations = "<?php\n\nfinal class Widget\n{\n    public function render(): void {}\n}\n\nfinal class Gadget\n{\n    public function spin(): void {}\n}\n\nfunction run(mixed $value): void\n{\n    ";
    for (body, expected) in [
        (
            "if ($value instanceof Widget {\n        $value->render();\n    } elseif ($value instanceof Gadget) {\n        $value->spin();\n    } else {\n        echo 1;\n    }\n}\n",
            [("Widget", "render"), ("Gadget", "spin")].as_slice(),
        ),
        (
            "if ($value instanceof Widget) {\n        $value->render();\n    } elseif ($value instanceof Gadget {\n        $value->spin();\n    }\n}\n",
            [("Widget", "render"), ("Gadget", "spin")].as_slice(),
        ),
        ("while ($value instanceof Widget {\n        $value->render();\n    }\n}\n", [("Widget", "render")].as_slice()),
    ] {
        let source = format!("{declarations}{body}");
        let mut h = Harness::start(&[("a.php", &source)]).await;
        h.open("a.php", &source).await;
        for (class, method) in expected {
            let offset = source.find(&format!("$value->{method}")).unwrap();
            let hover = h.at_offset("textDocument/hover", "a.php", &source, offset + 1).await;
            assert_eq!(hover["contents"]["value"], format!("{class} $value"), "{body}: {hover}");
            let items = h.complete(&source, offset + "$value->".len()).await;
            assert!(has(&items, method), "{body}: {items:?}");
        }
        let publications = h.diagnostics().await;
        let url = h.url("a.php");
        let publication = publications.iter().rev().find(|publication| publication["uri"] == url).unwrap();
        let diagnostics = publication["diagnostics"].as_array().unwrap();
        assert_eq!(
            diagnostics.iter().filter(|diagnostic| diagnostic["code"] == "parse").count(),
            1,
            "{body}: {diagnostics:?}"
        );
    }
}

#[tokio::test]
async fn issue_3271() {
    let declarations = "<?php class Leaf { public int $id; public Leaf $next; public function work(): void {} } ";
    let mut h = Harness::start(&[("a.php", declarations)]).await;
    h.open("a.php", declarations).await;
    for body in [
        "function test(Leaf $a, Leaf $b) {\n    $a->\n    $b->|\n}",
        "function test(Leaf $a, Leaf $b) {\n    $a?->\n    $b?->|\n}",
        "function test(Leaf $a, Leaf $b) {\n    $a->\n    $b->next->|\n}",
        "class C { public Leaf $leaf; function test(Leaf $a) {\n    $a->\n    $this->leaf->|\n} }",
    ] {
        let (_, items) = h.complete_marked(&format!("{declarations}{body}")).await;
        assert!(has(&items, "id") && has(&items, "work"), "{body}: {items:?}");
    }

    let (_, items) = h.complete_marked(&format!("{declarations}function test(Leaf $a, Leaf $b) {{ $a->$b->| }}")).await;
    assert!(!has(&items, "work"), "{items:?}");
}
