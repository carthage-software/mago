use serde_json::Value;
use serde_json::json;
use tower_lsp_server::gen_lsp_types::Position;

use crate::language_server::position::offset_at_position;

use super::harness::Harness;
use super::harness::client_capabilities;
use super::harness::cursor;
use super::harness::file;
use super::harness::find;
use super::harness::labels;
use super::harness::position;

const LIBRARY: &str = r"<?php

namespace App\Bus {
    final class CommandBus {}
}

namespace App\Http {
    final class Responder {}
}

namespace App\Other {
    final class ResponseEmitter {}

    function respond_with(int $status): void {}
}
";

const CONTROLLER: &str = r"<?php

namespace App\Http;

use App\Bus\CommandBus;

final class Controller
{
    public static int $count = 0;

    public function __construct(
        private CommandBus $commandBus,
        private Responder $responder,
    ) {}

    public static function create(): self
    {
        return new self(new CommandBus(), new Responder());
    }

    public function dispatch(): void {}

    public function redirect(): void {}

    public function render(string $template, array $context = []): void {}

    public function request(): void {}

    public function respond(): void {}

    public function handle(int $value, int $valid): void
    {
        <body>
    }
}
";

fn controller(body: &str) -> String {
    CONTROLLER.replace("<body>", body)
}

struct Completion {
    source: String,
    offset: usize,
    result: Value,
}

impl Completion {
    fn incomplete(&self) -> bool {
        self.result["isIncomplete"].as_bool().unwrap_or_else(|| panic!("not a completion list: {}", self.result))
    }

    fn items(&self) -> &[Value] {
        self.result["items"].as_array().unwrap()
    }

    fn labels(&self) -> Vec<&str> {
        labels(self.items())
    }

    fn item(&self, label: &str) -> &Value {
        find(self.items(), label)
    }

    fn typed(&self, item: &Value) -> &str {
        let start: Position = serde_json::from_value(item["textEdit"]["range"]["start"].clone()).unwrap();
        &self.source[offset_at_position(&file(&self.source), start) as usize..self.offset]
    }
}

fn filter_text(item: &Value) -> &str {
    item["filterText"].as_str().or_else(|| item["label"].as_str()).unwrap()
}

fn starts_with_ignoring_case(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

struct Session(Harness);

impl Session {
    async fn start() -> Self {
        Self::with_capabilities(client_capabilities()).await
    }

    async fn with_capabilities(capabilities: Value) -> Self {
        let source = controller("");
        let files = [("lib.php", LIBRARY), ("a.php", source.as_str())];
        let mut harness = Harness::start_as(&files, capabilities).await;
        harness.open("a.php", &source).await;
        Self(harness)
    }

    async fn complete(&mut self, marked: &str) -> Completion {
        self.request(marked, None).await
    }

    async fn request(&mut self, marked: &str, trigger: Option<&str>) -> Completion {
        let (source, offset) = cursor(marked);
        self.0.edit("a.php", &source).await;
        let mut params =
            json!({ "textDocument": { "uri": self.0.url("a.php") }, "position": position(&source, offset) });
        if let Some(character) = trigger {
            params["context"] = json!({ "triggerKind": 2, "triggerCharacter": character });
        }
        let result = self.0.request("textDocument/completion", params).await;
        Completion { source, offset, result }
    }
}

async fn complete_once(marked: &str) -> Completion {
    let source = marked.replacen('|', "", 1);
    let mut session = Session(Harness::start(&[("a.php", &source)]).await);
    session.0.open("a.php", &source).await;
    session.complete(marked).await
}

#[tokio::test]
async fn small_lists_are_complete() {
    let mut session = Session::start().await;
    for marked in [
        controller("$|"),
        controller("$this->|"),
        controller("$this?->res|"),
        controller("self::|"),
        controller("self::$|"),
        controller("$this->render(tem|: 'x');"),
        controller("new \\App\\|"),
        controller("\\App\\Other\\Resp|"),
        "<?php\n\nnamespace App\\Http;\n\nuse App\\|;\n".to_owned(),
        "<?php\n\nfunction make(): Stringab| {}\n".to_owned(),
    ] {
        let completion = session.complete(&marked).await;
        assert!(!completion.items().is_empty(), "{marked}: {}", completion.result);
        assert!(!completion.incomplete(), "{marked}: {}", completion.result);
    }
}

#[tokio::test]
async fn lists_past_the_result_limit_are_incomplete() {
    let completion = complete_once("<?php str|;").await;
    assert_eq!(completion.items().len(), 50);
    assert!(completion.incomplete(), "{}", completion.result);

    for (count, incomplete) in [(50, false), (51, true)] {
        let properties: String = (0..count).map(|index| format!("public int $p{index:02}; ")).collect();
        let marked = format!("<?php final class Wide {{ {properties}}} function read(Wide $wide) {{ $wide->| }}");
        let completion = complete_once(&marked).await;
        assert_eq!(completion.items().len(), 50, "{count} members");
        assert_eq!(completion.incomplete(), incomplete, "{count} members: {}", completion.result);
    }
}

#[tokio::test]
async fn qualified_insertions_keep_the_list_incomplete() {
    let mut session = Session::start().await;
    let completion = session.complete(&controller("new ResponseEm|")).await;
    assert_eq!(completion.item("ResponseEmitter")["textEdit"]["newText"], "\\App\\Other\\ResponseEmitter");
    assert!(completion.items().len() < 50, "{}", completion.result);
    assert!(completion.incomplete(), "{}", completion.result);

    let imported = controller("new ResponseEm|")
        .replace("use App\\Bus\\CommandBus;", "use App\\Bus\\CommandBus;\nuse App\\Other\\ResponseEmitter;");
    let completion = session.complete(&imported).await;
    assert_eq!(completion.item("ResponseEmitter")["textEdit"]["newText"], "ResponseEmitter");
    assert!(!completion.incomplete(), "{}", completion.result);
}

#[tokio::test]
async fn plain_text_qualified_calls_keep_the_list_incomplete() {
    for snippets in [false, true] {
        let capabilities = json!({"textDocument": {"completion": {"completionItem": {"snippetSupport": snippets}}}});
        let mut session = Session::with_capabilities(capabilities).await;
        let completion = session.complete(&controller("respond_wi|")).await;
        let item = completion.item("respond_with");
        let expected = if snippets { r"\\App\\Other\\respond_with($1)" } else { r"\App\Other\respond_with" };
        assert_eq!(item["textEdit"]["newText"], expected, "{item}");
        assert!(completion.items().len() < 50, "{}", completion.result);
        assert_eq!(completion.incomplete(), !snippets, "snippets: {snippets}: {}", completion.result);
    }
}

#[tokio::test]
async fn declaration_keywords_and_space_templates_stay_incomplete() {
    let mut session = Session::start().await;
    let keyword = session.complete("<?php\n\nfunction|").await;
    assert_eq!(keyword.labels(), ["function"], "{}", keyword.result);
    assert!(keyword.incomplete(), "{}", keyword.result);
    let name = session.complete("<?php\n\nfunction_ex|").await;
    assert!(name.labels().contains(&"function_exists"), "{}", name.result);

    let member = session.complete("<?php\n\nclass Draft\n{\n    public function|\n}\n").await;
    assert_eq!(member.labels(), ["public function"], "{}", member.result);
    assert!(member.incomplete(), "{}", member.result);

    let templates = session.request("<?php\n\nclass Draft\n{\n    public |\n}\n", Some(" ")).await;
    assert!(!templates.items().is_empty(), "{}", templates.result);
    assert!(templates.items().iter().all(|item| item["kind"] == 15), "{}", templates.result);
    assert!(templates.incomplete(), "{}", templates.result);
    let typed = session.complete("<?php\n\nclass Draft\n{\n    public f|\n}\n").await;
    assert!(typed.labels().contains(&"float"), "{}", typed.result);
}

#[tokio::test]
async fn items_filter_from_the_start_of_the_typed_word() {
    let mut session = Session::start().await;
    for (marked, label, typed) in [
        (controller("$val|"), "$value", "$val"),
        (controller("$this->res|"), "responder", "res"),
        (controller("$this?->res|ponder"), "responder", "res"),
        (controller("self::cre|"), "create", "cre"),
        (controller("self::$cou|"), "$count", "$cou"),
        (controller("$this->render(tem|);"), "template:", "tem"),
        (controller("$this->render(tem|: 'x');"), "template:", "tem"),
        (controller("new \\App\\Other\\Resp|"), "ResponseEmitter", "Resp"),
        (controller("\\App\\Other\\respond_w|(1);"), "respond_with", "respond_w"),
        (controller("new Respon|"), "Responder", "Respon"),
        ("<?php\n\nfunction make(): strin| {}\n".to_owned(), "string", "strin"),
        ("<?php\n\nnamespace App\\Http;\n\nuse App\\Other\\Resp|;\n".to_owned(), "ResponseEmitter", "Resp"),
    ] {
        let completion = session.complete(&marked).await;
        let item = completion.item(label);
        assert_eq!(completion.typed(item), typed, "{marked}: {item}");
        assert!(starts_with_ignoring_case(filter_text(item), typed), "{marked}: {item}");
        for other in completion.items() {
            assert_eq!(completion.typed(other), typed, "{marked}: {other}");
        }
    }
}

#[tokio::test]
async fn client_filtering_matches_the_server_as_the_user_types() {
    let mut session = Session::start().await;
    for (site, steps) in [
        (controller("$this->|"), &["r", "re", "res", "resp"][..]),
        (controller("$|"), &["v", "va", "val", "valu"]),
        (controller("self::$|"), &["c", "co"]),
        (controller("self::|"), &["cr", "cre"]),
        (controller("new \\App\\|"), &["O", "H", "Ht"]),
        ("<?php\n\nnamespace App\\Http;\n\nuse App\\|;\n".to_owned(), &["H", "Http"]),
    ] {
        let listed = session.complete(&site).await;
        assert!(!listed.incomplete(), "{site}: {}", listed.result);
        for step in steps {
            let filtered: Vec<&str> = listed
                .items()
                .iter()
                .filter(|item| starts_with_ignoring_case(filter_text(item), &format!("{}{step}", listed.typed(item))))
                .map(|item| item["label"].as_str().unwrap())
                .collect();
            assert!(!filtered.is_empty(), "{site} + {step}");
            let asked = session.complete(&site.replacen('|', &format!("{step}|"), 1)).await;
            assert!(!asked.incomplete(), "{site} + {step}: {}", asked.result);
            assert!(asked.items().len() >= filtered.len(), "{site} + {step}: {}", asked.result);
            assert_eq!(asked.labels()[..filtered.len()], filtered, "{site} + {step}: {}", asked.result);
            for item in &asked.items()[filtered.len()..] {
                assert!(!starts_with_ignoring_case(filter_text(item), asked.typed(item)), "{site} + {step}: {item}");
            }
        }
    }
}
