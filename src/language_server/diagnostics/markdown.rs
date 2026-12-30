use mago_server::diagnostics::code_spans;
use mago_server::diagnostics::message_lines;

const DETAIL: &str = "\n = ";
const HELP: &str = "Help: ";
const HARD_BREAK: &str = "\\\n";
const LINE: &str = "\n";

pub(super) fn render(message: &str) -> String {
    let mut markdown = Markdown { rendered: String::with_capacity(message.len()), indent: "", gap: "", start: true };
    let mut list = false;
    for (index, block) in message.split(DETAIL).enumerate() {
        let help = block.strip_prefix(HELP).filter(|_| index > 0);
        let (prefix, indent) = match (index, help) {
            (0, _) => ("", ""),
            (_, Some(_)) => ("\n\n**Help:** ", ""),
            _ if list => ("\n- ", "  "),
            _ => ("\n\n- ", "  "),
        };

        list = index > 0 && help.is_none();
        markdown.block(prefix, indent, help.unwrap_or(block));
    }

    markdown.rendered
}

struct Markdown {
    rendered: String,
    indent: &'static str,
    gap: &'static str,
    start: bool,
}

impl Markdown {
    fn block(&mut self, prefix: &str, indent: &'static str, block: &str) {
        self.rendered.push_str(prefix);
        self.indent = indent;
        self.gap = "";
        self.start = true;
        for (index, line) in message_lines(block).map(str::trim_start).enumerate() {
            if index > 0 && self.gap.is_empty() {
                self.gap = HARD_BREAK;
            }

            let mut end = 0;
            for span in code_spans(line) {
                self.text(&line[end..span.start]);
                self.code(&line[span.start..span.end]);
                end = span.end;
            }

            self.text(&line[end..]);
        }
    }

    fn text(&mut self, text: &str) {
        let text = if self.gap.is_empty() { text } else { text.trim_start() };
        if !text.is_empty() {
            self.open();
            escape(&mut self.rendered, text, self.start);
            self.start = false;
        }
    }

    fn code(&mut self, span: &str) {
        let width = span.bytes().take_while(|&byte| byte == b'`').count();
        let code = &span[width..span.len() - width];
        if !code.contains(['\r', '\n']) {
            self.open();
            self.rendered.push_str(span);
            self.start = false;
            return;
        }

        let code = code.strip_prefix(' ').and_then(|code| code.strip_suffix(' ')).unwrap_or(code);
        let fence = "`".repeat(code.split(|character| character != '`').map(str::len).max().unwrap_or(0).max(2) + 1);
        self.rendered.truncate(self.rendered.trim_end_matches([' ', '\t']).len());
        if !self.rendered.is_empty() {
            self.line("");
        }

        self.rendered.push_str(&fence);
        for line in code.lines().flat_map(|line| line.split('\r')) {
            self.line(line);
        }

        self.line(&fence);
        self.gap = LINE;
    }

    fn line(&mut self, text: &str) {
        self.rendered.push_str(LINE);
        self.rendered.push_str(self.indent);
        self.rendered.push_str(text);
    }

    fn open(&mut self) {
        if !self.gap.is_empty() {
            self.rendered.push_str(self.gap);
            self.rendered.push_str(self.indent);
            self.gap = "";
            self.start = true;
        }
    }
}

fn escape(rendered: &mut String, text: &str, start: bool) {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    for (index, character) in text.char_indices() {
        let opens_a_block = start
            && match character {
                '#' | '+' | '-' | '=' | '>' => index == 0,
                '.' | ')' => index > 0 && index == digits,
                _ => false,
            };
        if opens_a_block || matches!(character, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '&' | '~' | '^' | '|') {
            rendered.push('\\');
        }

        rendered.push(character);
    }
}

#[cfg(test)]
mod tests {
    use pulldown_cmark::CodeBlockKind;
    use pulldown_cmark::Event;
    use pulldown_cmark::Options;
    use pulldown_cmark::Parser;
    use pulldown_cmark::Tag;
    use pulldown_cmark::TagEnd;

    use super::*;

    #[test]
    fn details_are_a_list_and_help_is_its_own_paragraph() {
        let rendered = render("Title `a`.\n = Detail `b`.\n = Another (one).\n   More.\n = Help: Next.\n   Then `c`.");
        assert_eq!(
            rendered,
            "Title `a`.\n\n- Detail `b`.\n- Another (one).\\\n  More.\n\n**Help:** Next.\\\nThen `c`."
        );
        assert_eq!(
            blocks(&rendered),
            ["Title `a`.", "- Detail `b`.", "- Another (one).\nMore.", "**Help:** Next.\nThen `c`."]
        );
        assert_eq!(render("Title."), "Title.");
        assert_eq!(render("Title.\n = Help: Next."), "Title.\n\n**Help:** Next.");
        assert_eq!(render("Help: me"), "Help: me");
        assert_eq!(render(""), "");
    }

    #[test]
    fn source_text_never_turns_into_markup() {
        for text in [
            "<script> *value* __construct [link](https://example.com) ![x](y) &amp; ~~a~~ x^2^ H~2~O",
            "# heading",
            "+ item",
            "- item",
            "--- rule",
            "=== rule",
            "> quote",
            "1. first",
            "23) second",
            "[ ] task",
            "[^1]: note",
            "a | b",
            "App\\Foo\\*",
            "ends with \\",
            "Expected one of `Class`, found #1 (a-b): \"c\", 'd' = 1.5!",
        ] {
            for message in [
                text.to_owned(),
                format!("T\n = {text}"),
                format!("T\n = Help: {text}"),
                format!("T\n = a\n   {text}\n = {text}"),
                format!("T\n = `a\nb`\n   {text}"),
            ] {
                blocks(&render(&message));
                let shown = blocks(&render(&message)).concat();
                assert!(shown.contains(text), "{message:?}: {shown:?}");
            }
        }

        assert_eq!(render("Argument #1 of `f`: non-empty (a, b)."), "Argument #1 of `f`: non-empty (a, b).");
        assert_eq!(render("Literal `` ` ``."), "Literal `` ` ``.");
        assert_eq!(render("Whitespace `   `."), "Whitespace `   `.");
    }

    #[test]
    fn backticks_never_pair_across_lines() {
        let rendered = render("Odd ` tick\n = Help: `code` and `\n = Other ` end");
        assert_eq!(blocks(&rendered), ["Odd ` tick", "**Help:** `code` and `", "- Other ` end"]);
        assert!(rendered.contains("Odd \\` tick"));
    }

    #[test]
    fn multi_line_code_spans_become_fenced_blocks_and_single_line_spans_stay_inline() {
        let message = "expected `string('a\\nb')`, but found `string('a\nb')`.\n = This has type `string('SELECT id,\n\nWHERE id = 1')`\n = Then `x\ny` and more\n   on a line\n = Help: Use:\n   `return [\r\n        1,\r\n    ];`";
        let rendered = render(message);
        assert_eq!(
            rendered,
            "expected `string('a\\nb')`, but found\n```\nstring('a\nb')\n```\n.\n\n- This has type\n  ```\n  string('SELECT id,\n  \n  WHERE id = 1')\n  ```\n- Then\n  ```\n  x\n  y\n  ```\n  and more\\\n  on a line\n\n**Help:** Use:\n```\nreturn [\n        1,\n    ];\n```"
        );
        assert_eq!(
            blocks(&rendered),
            [
                "expected `string('a\\nb')`, but found",
                "```\nstring('a\nb')\n",
                ".",
                "- This has type",
                "```\nstring('SELECT id,\n\nWHERE id = 1')\n",
                "- Then",
                "```\nx\ny\n",
                "and more\non a line",
                "**Help:** Use:",
                "```\nreturn [\n        1,\n    ];\n",
            ]
        );
        let padded = render("Use `` `a\nb` `` or ```` ```\nx ````.");
        assert_eq!(padded, "Use\n```\n`a\nb`\n```\nor\n````\n```\nx\n````\n.");
        assert_eq!(blocks(&padded), ["Use", "```\n`a\nb`\n", "or", "```\n```\nx\n", "."]);
    }

    #[test]
    fn a_block_may_start_with_a_code_block() {
        for (message, expected) in [
            ("`a\nb`", &["```\na\nb\n"][..]),
            ("T\n = `a\nb`\n = c", &["T", "- ", "```\na\nb\n", "- c"]),
            ("T\n = Help: `a\rb`", &["T", "**Help:**", "```\na\nb\n"]),
        ] {
            assert_eq!(blocks(&render(message)), expected, "{message:?}");
        }
    }

    fn blocks(markdown: &str) -> Vec<String> {
        let mut blocks: Vec<String> = Vec::new();
        let options = Options::ENABLE_TABLES
            | Options::ENABLE_FOOTNOTES
            | Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_TASKLISTS
            | Options::ENABLE_HEADING_ATTRIBUTES
            | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS
            | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
            | Options::ENABLE_GFM
            | Options::ENABLE_SUPERSCRIPT
            | Options::ENABLE_SUBSCRIPT;
        let mut in_code = false;
        for event in Parser::new_ext(markdown, options) {
            match event {
                Event::Start(Tag::Paragraph) => blocks.push(String::new()),
                Event::Start(Tag::Item) => blocks.push("- ".into()),
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) if info.is_empty() => {
                    in_code = true;
                    blocks.push("```\n".into());
                }
                Event::End(TagEnd::CodeBlock) => in_code = false,
                Event::Text(text) => {
                    if !in_code && blocks.last().is_none_or(|block| block.starts_with("```")) {
                        blocks.push(String::new());
                    }

                    blocks.last_mut().unwrap().push_str(&text.replace("\r\n", "\n"));
                }
                Event::Code(code) => {
                    let block = blocks.last_mut().unwrap();
                    block.push('`');
                    block.push_str(&code);
                    block.push('`');
                }
                Event::HardBreak => blocks.last_mut().unwrap().push('\n'),
                Event::Start(Tag::Strong) | Event::End(TagEnd::Strong) => blocks.last_mut().unwrap().push_str("**"),
                Event::Start(Tag::List(None)) | Event::End(_) => {}
                event => panic!("unexpected {event:?} in {markdown:?}"),
            }
        }

        blocks
    }
}
