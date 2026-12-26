use std::borrow::Cow;
use std::io;
use std::pin::Pin;
use std::task::Context;
use std::task::Poll;

use serde::Deserialize;
use serde_json::Value;
use serde_json::json;
use tokio::io::AsyncRead;
use tokio::io::ReadBuf;
use tower_lsp_server::jsonrpc::Error;
use tower_lsp_server::jsonrpc::Request;
use tower_lsp_server::jsonrpc::Response;

pub(super) use self::observed::Observed;

mod observed;

const HEADER_LIMIT: usize = 8 * 1024;
const BODY_LIMIT: usize = 16 * 1024 * 1024;
const UNREADABLE: &str = "mago/unreadable";

pub(super) struct FrameReader<R> {
    inner: R,
    input: [u8; HEADER_LIMIT],
    start: usize,
    end: usize,
    header: Vec<u8>,
    body: Vec<u8>,
    remaining: Option<usize>,
    sent: usize,
}

impl<R> FrameReader<R> {
    pub(super) fn new(inner: R) -> Self {
        Self {
            inner,
            input: [0; HEADER_LIMIT],
            start: 0,
            end: 0,
            header: Vec::new(),
            body: Vec::new(),
            remaining: None,
            sent: 0,
        }
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn content_length(header: &[u8]) -> io::Result<usize> {
    if !header.is_ascii() {
        return Err(invalid("language server headers must be ASCII"));
    }
    let header = std::str::from_utf8(header).map_err(|_| invalid("invalid language server header"))?;
    let mut length = None;
    let mut content_type = false;
    for line in header[..header.len() - 4].split("\r\n") {
        let (name, value) = line.split_once(':').ok_or_else(|| invalid("invalid language server header"))?;
        if name.is_empty()
            || !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
            || value.bytes().any(|byte| byte.is_ascii_control() && byte != b'\t')
        {
            return Err(invalid("invalid language server header"));
        }
        let value = value.trim();
        if name.eq_ignore_ascii_case("Content-Length") {
            if length.is_some() || value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(invalid("invalid or duplicate Content-Length"));
            }
            let parsed = value.parse::<usize>().map_err(|_| invalid("invalid Content-Length"))?;
            if parsed > BODY_LIMIT {
                return Err(invalid("language server frame exceeds 16 MiB"));
            }
            length = Some(parsed);
        } else if name.eq_ignore_ascii_case("Content-Type") {
            if content_type {
                return Err(invalid("duplicate Content-Type"));
            }
            content_type = true;
            for parameter in value.split(';').skip(1) {
                if let Some((name, charset)) = parameter.trim().split_once('=')
                    && name.trim().eq_ignore_ascii_case("charset")
                    && !["utf-8", "utf8"].iter().any(|encoding| charset.trim().eq_ignore_ascii_case(encoding))
                {
                    return Err(invalid("language server content must use UTF-8"));
                }
            }
        }
    }
    length.ok_or_else(|| invalid("missing Content-Length"))
}

/// Replace what is not Unicode: raw bytes of a file in another encoding, and escapes of half a
/// surrogate pair. Editors send both, and Tower ends the session when it cannot decode a message.
fn repair(body: &mut Vec<u8>) {
    if let Cow::Owned(text) = String::from_utf8_lossy(body) {
        *body = text.into_bytes();
    }
    let mut at = 0;
    while let Some(next) = memchr::memchr(b'\\', &body[at..]) {
        at += next;
        let unit = |at| {
            let digits = body.get(at..at + 6)?.strip_prefix(b"\\u")?;
            u16::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
        };
        at += match unit(at) {
            Some(0xD800..=0xDBFF) if matches!(unit(at + 6), Some(0xDC00..=0xDFFF)) => 12,
            Some(0xD800..=0xDFFF) => {
                body[at + 2..at + 6].copy_from_slice(b"fffd");
                6
            }
            _ => 2,
        };
    }
}

/// Tower also ends the session at a message that is not valid JSON-RPC. Send a request in its place,
/// which [`unreadable_reply`] answers.
fn replace_unreadable(body: &mut Vec<u8>) {
    // The order in which Tower tries them.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Message {
        Response(#[expect(dead_code)] Response),
        Request(#[expect(dead_code)] Request),
    }

    // Tower skips an empty body.
    if body.is_empty() {
        return;
    }
    let Err(error) = serde_json::from_slice::<Message>(body) else { return };
    tracing::error!(%error, "cannot read a message from the client");
    // Without a method, the ID may be one of ours.
    let id = serde_json::from_slice::<Value>(body)
        .ok()
        .filter(|message| message.get("method").is_some())
        .and_then(|mut message| message.get_mut("id").map(Value::take))
        .filter(|id| id.is_i64() || id.is_string());
    *body =
        json!({ "jsonrpc": "2.0", "id": id, "method": UNREADABLE, "params": error.is_data() }).to_string().into_bytes();
}

pub(super) fn unreadable_reply(request: &Request) -> Option<Response> {
    if request.method() != UNREADABLE {
        return None;
    }
    let error =
        if request.params() == Some(&Value::Bool(true)) { Error::invalid_request() } else { Error::parse_error() };
    Some(Response::from_error(request.id().cloned()?, error))
}

impl<R: AsyncRead + Unpin> AsyncRead for FrameReader<R> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, output: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if output.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        loop {
            match this.remaining {
                Some(0) => {
                    if this.sent == 0 {
                        repair(&mut this.body);
                        replace_unreadable(&mut this.body);
                        // Tower accepts only two case-sensitive headers. Pass it one checked length.
                        this.header = format!("Content-Length: {}\r\n\r\n", this.body.len()).into_bytes();
                    }
                    let unsent = match this.sent.checked_sub(this.header.len()) {
                        Some(sent) => &this.body[sent..],
                        None => &this.header[this.sent..],
                    };
                    if !unsent.is_empty() {
                        let count = output.remaining().min(unsent.len());
                        output.put_slice(&unsent[..count]);
                        this.sent += count;
                        return Poll::Ready(Ok(()));
                    }
                    this.header.clear();
                    this.body.clear();
                    this.remaining = None;
                    this.sent = 0;
                    continue;
                }
                Some(remaining) if this.start < this.end => {
                    let count = remaining.min(this.end - this.start);
                    this.body.extend_from_slice(&this.input[this.start..this.start + count]);
                    this.start += count;
                    this.remaining = Some(remaining - count);
                    continue;
                }
                Some(_) => {}
                None => {
                    while this.start < this.end {
                        this.header.push(this.input[this.start]);
                        this.start += 1;
                        if this.header.ends_with(b"\r\n\r\n") {
                            this.remaining = Some(content_length(&this.header)?);
                            break;
                        }
                        if this.header.len() >= HEADER_LIMIT {
                            return Poll::Ready(Err(invalid("language server headers exceed 8 KiB")));
                        }
                    }
                    if this.remaining.is_some() {
                        continue;
                    }
                }
            }

            let mut input = ReadBuf::new(&mut this.input);
            match Pin::new(&mut this.inner).poll_read(cx, &mut input) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
                Poll::Ready(Ok(())) => {}
            }
            this.start = 0;
            this.end = input.filled().len();
            if this.end == 0 {
                return if this.remaining.is_some() || !this.header.is_empty() {
                    Poll::Ready(Err(io::Error::new(io::ErrorKind::UnexpectedEof, "incomplete language server frame")))
                } else {
                    Poll::Ready(Ok(()))
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::io::AsyncReadExt;
    use tokio::io::AsyncWriteExt;

    use super::*;

    const MESSAGE: &str = r#"{"jsonrpc":"2.0","method":"exit"}"#;

    fn frame(body: &str) -> String {
        format!("Content-Length: {}\r\n\r\n{body}", body.len())
    }

    #[tokio::test]
    async fn split_headers_bodies_and_coalesced_frames_keep_their_bytes() {
        let message = |method: &str| frame(&format!("{{\"jsonrpc\":\"2.0\",\"method\":\"{method}\"}}\r\n\r\n"));
        let input = format!("{}{}{}", message("héllo"), frame(""), message("next"));
        for chunk in [1, 2, 7, input.len()] {
            let (mut writer, reader) = tokio::io::duplex(32);
            let bytes = input.clone();
            let send = tokio::spawn(async move {
                for part in bytes.as_bytes().chunks(chunk) {
                    writer.write_all(part).await.unwrap();
                    tokio::task::yield_now().await;
                }
            });
            let mut actual = Vec::new();
            FrameReader::new(reader).read_to_end(&mut actual).await.unwrap();
            assert_eq!(actual, input.as_bytes());
            send.await.unwrap();
        }
    }

    #[test]
    fn text_that_is_not_unicode_is_replaced() {
        for (body, expected) in [
            (&br#"{"t":"\ud83d"}"#[..], "{\"t\":\"\u{fffd}\"}"),
            (br#"{"t":"\uD83Dx\ude00\n"}"#, "{\"t\":\"\u{fffd}x\u{fffd}\\n\"}"),
            (br#"{"t":"\ud83d\ud83d\ude00"}"#, "{\"t\":\"\u{fffd}\u{1f600}\"}"),
            (br#"{"t":"\\ud83d \\\ud83d \u00e9"}"#, "{\"t\":\"\\\\ud83d \\\\\u{fffd} é\"}"),
            (b"{\"t\":\"caf\xe9\"}", "{\"t\":\"caf\u{fffd}\"}"),
            (br#"{"t":"\ud83"}"#, r#"{"t":"\ud83"}"#),
            (br#"\ud83"#, r#"\ud83"#),
        ] {
            let mut actual = body.to_vec();
            repair(&mut actual);
            let actual = String::from_utf8(actual).unwrap();
            match serde_json::from_str::<Value>(expected) {
                Ok(expected) => assert_eq!(serde_json::from_str::<Value>(&actual).unwrap(), expected),
                Err(_) => assert_eq!(actual, expected),
            }
        }
    }

    #[tokio::test]
    async fn messages_that_are_not_json_rpc_get_an_error_and_the_session_goes_on() {
        let deep = format!("{}{}", "[".repeat(500), "]".repeat(500));
        let cases = [
            (r#"{"jsonrpc":"2.0","id":1,"method":"#, Value::Null, -32700),
            ("not json", Value::Null, -32700),
            ("   ", Value::Null, -32700),
            (r#"{"jsonrpc":"2.0","id":2,"method":"a","params":1e999}"#, Value::Null, -32700),
            (&deep, Value::Null, -32700),
            (r#"[{"jsonrpc":"2.0","id":3,"method":"a"}]"#, Value::Null, -32600),
            ("[]", Value::Null, -32600),
            ("null", Value::Null, -32600),
            (r#"{"id":4,"method":"a"}"#, json!(4), -32600),
            (r#"{"jsonrpc":"1.0","id":"five","method":"a"}"#, json!("five"), -32600),
            (r#"{"jsonrpc":"2.0","id":1.5,"method":"a"}"#, Value::Null, -32600),
            (r#"{"jsonrpc":"2.0","id":[6],"method":"a"}"#, Value::Null, -32600),
            (r#"{"id":7,"result":null}"#, Value::Null, -32600),
            (r#"{"jsonrpc":"2.0","id":8,"id":8,"method":"a"}"#, json!(8), -32600),
        ];
        let next = r#"{"jsonrpc":"2.0","id":99,"method":"textDocument/hover"}"#;
        for (body, id, code) in &cases {
            let (mut output, writer) = tokio::io::duplex(1024 * 1024);
            let input = format!("{}{}", frame(body), frame(next));
            let config = crate::language_server::ServerConfig::default();
            let served = crate::language_server::serve(input.as_bytes(), writer, config);
            let result = tokio::time::timeout(Duration::from_secs(5), served).await.unwrap();
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::UnexpectedEof, "{body}");
            let mut text = String::new();
            output.read_to_string(&mut text).await.unwrap();
            let replies: Vec<Value> = text
                .split("Content-Length: ")
                .filter_map(|reply| serde_json::from_str(reply.split_once("\r\n\r\n")?.1).ok())
                .collect();
            let found: Vec<_> = replies.iter().map(|reply| (&reply["id"], reply["error"]["code"].as_i64())).collect();
            assert_eq!(found, [(id, Some(*code)), (&json!(99), Some(-32002))], "{body}");
        }
    }

    #[tokio::test]
    async fn accepts_header_case_extensions_and_utf8_aliases() {
        for encoding in ["utf-8", "utf8", "UTF-8"] {
            let input = format!(
                "content-length: {}\r\nX-Trace: ignored\r\nContent-Type: application/vscode-jsonrpc; charset={encoding}\r\n\r\n{MESSAGE}",
                MESSAGE.len()
            );
            let mut actual = String::new();
            FrameReader::new(input.as_bytes()).read_to_string(&mut actual).await.unwrap();
            assert_eq!(actual, frame(MESSAGE));
        }
    }

    #[tokio::test]
    async fn rejects_bad_headers_before_forwarding_them() {
        for input in [
            "X-Trace: missing length\r\n\r\n".to_owned(),
            "Content-Length: +1\r\n\r\n".to_owned(),
            "Content-Length: -1\r\n\r\n".to_owned(),
            "Content-Length: 1\r\nContent-Length: 2\r\n\r\n".to_owned(),
            "Content-Length: 184467440737095516160\r\n\r\n".to_owned(),
            "Content-Length: 16777217\r\n\r\n".to_owned(),
            "Content-Length: 1\r\nContent-Type: application/vscode-jsonrpc; charset=latin1\r\n\r\n".to_owned(),
            "Content-Length: 1\r\nX-Trace: é\r\n\r\n".to_owned(),
            "Content-Length: 1\r\nBad Header: value\r\n\r\n".to_owned(),
            "x".repeat(HEADER_LIMIT),
        ] {
            let mut actual = Vec::new();
            let error = FrameReader::new(input.as_bytes()).read_to_end(&mut actual).await.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{input}");
            assert!(actual.is_empty());
        }
        assert_eq!(content_length(b"Content-Length: 16777216\r\n\r\n").unwrap(), BODY_LIMIT);
    }

    #[tokio::test]
    async fn rejects_truncated_headers_and_bodies() {
        for input in ["Content-Length: 2\r\n", "Content-Length: 2\r\n\r\nx"] {
            let error = FrameReader::new(input.as_bytes()).read_to_end(&mut Vec::new()).await.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        }
    }

    #[tokio::test]
    async fn frame_failure_stops_serve_even_if_output_waits() {
        let (reader, _keep_open) = tokio::io::duplex(1);
        let result = tokio::time::timeout(
            Duration::from_secs(5),
            crate::language_server::serve(
                b"Content-Length: 16777217\r\n\r\n".as_slice(),
                reader,
                crate::language_server::ServerConfig::default(),
            ),
        )
        .await
        .unwrap();
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    #[tokio::test]
    async fn output_failure_stops_serve_even_if_input_waits() {
        let (mut client, reader) = tokio::io::duplex(1024);
        let (writer, closed) = tokio::io::duplex(1);
        drop(closed);
        client.write_all(frame(r#"{"jsonrpc":"2.0","id":1,"method":"unknown"}"#).as_bytes()).await.unwrap();
        let result = tokio::time::timeout(
            Duration::from_secs(5),
            crate::language_server::serve(reader, writer, crate::language_server::ServerConfig::default()),
        )
        .await
        .unwrap();
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
    }

    #[tokio::test]
    async fn early_exit_and_eof_fail_the_session() {
        for input in [String::new(), frame(r#"{"jsonrpc":"2.0","method":"exit"}"#)] {
            let result = tokio::time::timeout(
                Duration::from_secs(5),
                crate::language_server::serve(
                    input.as_bytes(),
                    tokio::io::sink(),
                    crate::language_server::ServerConfig::default(),
                ),
            )
            .await
            .unwrap();
            assert!(result.is_err());
        }
    }
}
