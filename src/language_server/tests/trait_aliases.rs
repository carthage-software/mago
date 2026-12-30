use serde_json::Value;

use super::harness::Harness;
use super::harness::apply;
use super::harness::find;
use super::harness::has;
use super::harness::labels;
use super::harness::parameter_labels;

const RAW_SENDER: &str = "<?php trait RawSender { /** Sends a message. */ \
    protected function send(string $message, int $attempt = 1): void {} } ";

async fn check_alias(h: &mut Harness, source: &str, call: &str, name: &str) {
    let selector = source.rfind(&format!("{call}(")).unwrap();
    let items = h.complete(source, selector + 3).await;
    let item = find(&items, name);
    assert_eq!(item["detail"], format!("{name}(string $message, int $attempt = 1): void"));
    assert_ne!(item["insertTextFormat"], 2);
    assert_eq!(apply(source, item), source.replace(&format!("$sender->{call}("), &format!("$sender->{name}(")));
    let hover = h.at_offset("textDocument/hover", "a.php", source, selector + 1).await;
    let signature = format!("{name}(string $message, int $attempt = 1): void");
    assert_eq!(hover["contents"]["value"], format!("Sender\n\npublic function {signature}\n\nSends a message."));
    let argument = selector + source[selector..].find(", 3").unwrap() + 2;
    let help = h.at_offset("textDocument/signatureHelp", "a.php", source, argument).await;
    assert_eq!(help["signatures"][0]["label"], format!("function Sender::{signature}"));
    assert_eq!(help["activeParameter"], 1);
    assert_eq!(parameter_labels(&help["signatures"][0]), ["string $message", "int $attempt = 1"]);
    let definition = h.at_offset("textDocument/definition", "a.php", source, selector + 1).await;
    check_declaration(source, &definition);
}

fn check_declaration(source: &str, definition: &Value) {
    let start = super::harness::position(source, source.find("send(string").unwrap());
    assert_eq!(definition["range"]["start"]["line"], start.line, "{definition}");
    assert_eq!(definition["range"]["start"]["character"], start.character, "{definition}");
    assert_eq!(definition["range"]["end"]["character"], start.character + 4, "{definition}");
}

#[tokio::test]
async fn trait_method_aliases_keep_name_visibility_docs_and_declaration() {
    let nested = "trait WrappedSender { use RawSender { send as public wrapped; } }";
    let chained =
        "trait First { use RawSender { send as public first; } } trait Second { use First { first as second; } }";
    let diamond = "trait Common { use RawSender { send as public wrapped; } } trait Left { use Common; } trait Right { use Common; }";
    for classes in [
        "class Sender { use RawSender { send as public DeLiVeR; } }",
        "trait Wrapper { use RawSender { send as public DeLiVeR; } } class Sender { use Wrapper; }",
        &format!("{nested} class Sender {{ use WrappedSender {{ wrapped as DeLiVeR; }} }}"),
        &format!("{nested} class Sender {{ use WrappedSender {{ WrappedSender::wrapped as DeLiVeR; }} }}"),
        &format!("{chained} class Sender {{ use Second {{ second as DeLiVeR; }} }}"),
        &format!("{chained} class Sender {{ use Second {{ Second::second as DeLiVeR; }} }}"),
        &format!("{diamond} class Sender {{ use Left, Right {{ wrapped as DeLiVeR; }} }}"),
        &format!("{diamond} class Sender {{ use Right, Left {{ wrapped as DeLiVeR; }} }}"),
    ] {
        for receiver in ["Sender", "ChildSender"] {
            let source = format!(
                "{RAW_SENDER}{classes} class ChildSender extends Sender {{}} \
                $sender = new {receiver}(); $sender->deliver('hello', 3);"
            );
            let mut h = Harness::start(&[("a.php", &source)]).await;
            check_alias(&mut h, &source, "deliver", "DeLiVeR").await;
            let items = h.complete(&source, source.rfind("deliver(").unwrap()).await;
            assert!(!has(&items, "send"), "{source}: {items:?}");
        }
    }
}

#[tokio::test]
async fn trait_methods_keep_every_alias() {
    for adaptations in ["send as FirstAlias; send as SecondAlias;", "send as SecondAlias; send as FirstAlias;"] {
        let source = format!(
            "{RAW_SENDER} class Sender {{ use RawSender {{ {adaptations} }} }} $sender = new Sender(); \
            $sender->FirstAlias('hello', 3); $sender->SecondAlias('hello', 3);"
        )
        .replace("protected function", "public function");
        let mut h = Harness::start(&[("a.php", &source)]).await;
        for name in ["FirstAlias", "SecondAlias"] {
            check_alias(&mut h, &source, name, name).await;
            let items = h.complete(&source, source.rfind(name).unwrap()).await;
            let mut labels = labels(&items);
            labels.sort_unstable();
            assert_eq!(labels, ["FirstAlias", "SecondAlias", "send"], "{adaptations}");
        }
    }
}

#[tokio::test]
async fn trait_method_alias_completion_respects_private_and_protected_access() {
    let source = r"<?php
trait Methods {
    public function first(int $value): void {}
    public function second(int $value): void {}
}
class Sender {
    use Methods { first as private privateSend; second as protected protectedSend; }
    function inside(): void { $this->privateSend(1); }
}
class ChildSender extends Sender {
    function child(): void { $this->protectedSend(1); }
}
$sender = new Sender();
$sender->first(1);
";
    let mut h = Harness::start(&[("a.php", source)]).await;
    for (call, private, protected, hover) in [
        ("privateSend(1)", true, true, "Sender\n\nprivate function privateSend(int $value): void"),
        ("protectedSend(1)", false, true, "Sender\n\nprotected function protectedSend(int $value): void"),
        ("first(1)", false, false, "Sender\n\npublic function first(int $value): void"),
    ] {
        let items = h.complete(source, source.rfind(call).unwrap()).await;
        assert_eq!(
            (has(&items, "privateSend"), has(&items, "protectedSend")),
            (private, protected),
            "{call}: {items:?}"
        );
        assert_eq!(h.hover(source, &format!("{call};")).await["contents"]["value"], hover);
    }
}

#[tokio::test]
async fn trait_method_realias_keeps_the_nearest_modifiers() {
    for (inner, outer, modifiers) in [
        ("private", "", None),
        ("public", "private", None),
        ("private", "public", Some("public")),
        ("final", "", Some("final public")),
    ] {
        let source = format!(
            "{RAW_SENDER} trait WrappedSender {{ use RawSender {{ send as {inner} wrapped; }} }} \
            class Sender {{ use WrappedSender {{ wrapped as {outer} DeLiVeR; }} }} \
            class ChildSender extends Sender {{}} $sender = new Sender(); $child = new ChildSender(); \
            $sender->deliver('hello'); $child->deliver('hello');"
        )
        .replace("protected function", "public function");
        let mut h = Harness::start(&[("a.php", &source)]).await;
        for call in ["$sender->", "$child->"] {
            let selector = source.find(&format!("{call}deliver")).unwrap() + call.len();
            let items = h.complete(&source, selector).await;
            assert_eq!(has(&items, "DeLiVeR"), modifiers.is_some(), "{call}, {inner}, {outer}: {items:?}");
            if let Some(modifiers) = modifiers {
                let hover = h.at_offset("textDocument/hover", "a.php", &source, selector).await;
                let expected = format!("Sender\n\n{modifiers} function DeLiVeR(");
                assert!(hover["contents"]["value"].as_str().unwrap().starts_with(&expected), "{call}: {hover}");
            }
        }
    }
}
