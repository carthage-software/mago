use serde_json::Value;
use serde_json::json;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio::io::DuplexStream;
use tokio::time::Duration;
use tokio::time::timeout;

pub struct LspClient {
    stream: DuplexStream,
    next_id: i64,
    rx: Vec<u8>,
    pending_notifications: Vec<Value>,
    server_requests: Vec<Value>,
    registration: Option<Value>,
}

impl LspClient {
    pub fn take_pending_notifications(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.pending_notifications)
    }

    pub fn server_requests(&self) -> &[Value] {
        &self.server_requests
    }

    pub async fn settle(&mut self) {
        const MARKER: &str = "mago/settled";
        self.send_notification("mago/testBarrier", json!({ "type": 4, "message": MARKER })).await;
        let mut kept = Vec::new();
        loop {
            let message = self.await_notification("window/logMessage").await;
            if message["params"]["message"] == MARKER {
                break;
            }
            kept.push(message);
        }
        self.pending_notifications.splice(0..0, kept);
    }

    pub async fn await_notification(&mut self, method: &str) -> Value {
        if let Some(index) = self.pending_notifications.iter().position(|message| message["method"] == method) {
            return self.pending_notifications.remove(index);
        }
        let mut registration = None;
        loop {
            let message = self.read_message(10).await;
            if message["method"] == method && message.get("id").is_none() {
                self.registration = registration;
                return message;
            }

            if message["method"] == "client/registerCapability" {
                registration = Some(message);
            } else if message.get("method").is_some() && message.get("id").is_some() {
                self.write(json!({ "jsonrpc": "2.0", "id": message["id"], "result": null })).await;
                self.server_requests.push(message);
            } else {
                self.pending_notifications.push(message);
            }
        }
    }

    pub fn new(stream: DuplexStream) -> Self {
        Self {
            stream,
            next_id: 0,
            rx: Vec::with_capacity(8192),
            pending_notifications: Vec::new(),
            server_requests: Vec::new(),
            registration: None,
        }
    }

    pub async fn send_request(&mut self, method: &str, params: Value) -> i64 {
        self.next_id += 1;
        self.write(json!({ "jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params })).await;
        self.next_id
    }

    pub async fn send_notification(&mut self, method: &str, params: Value) {
        self.write(json!({ "jsonrpc": "2.0", "method": method, "params": params })).await;
    }

    pub async fn respond(&mut self, id: Value, result: Value) {
        self.write(json!({ "jsonrpc": "2.0", "id": id, "result": result })).await;
    }

    pub async fn respond_error(&mut self, id: Value, error: Value) {
        self.write(json!({ "jsonrpc": "2.0", "id": id, "error": error })).await;
    }

    async fn write(&mut self, msg: Value) {
        let body = serde_json::to_string(&msg).expect("json encode");
        let framed = format!("Content-Length: {}\r\n\r\n{}", body.len(), body);
        self.stream.write_all(framed.as_bytes()).await.expect("lsp write");
    }

    pub async fn read_message(&mut self, timeout_secs: u64) -> Value {
        if let Some(registration) = self.registration.take() {
            return registration;
        }

        timeout(Duration::from_secs(timeout_secs), async {
            loop {
                if let Some(msg) = self.try_pop_message() {
                    return msg;
                }

                let mut chunk = [0u8; 4096];
                let n = self.stream.read(&mut chunk).await.expect("lsp read");
                if n == 0 {
                    panic!("lsp stream closed before a complete message arrived");
                }
                self.rx.extend_from_slice(&chunk[..n]);
            }
        })
        .await
        .expect("lsp read timed out")
    }

    fn try_pop_message(&mut self) -> Option<Value> {
        const SEPARATOR: &[u8] = b"\r\n\r\n";
        let separator_pos = self.rx.windows(SEPARATOR.len()).position(|w| w == SEPARATOR)?;
        let header = std::str::from_utf8(&self.rx[..separator_pos]).expect("lsp header utf-8");

        let content_length: usize = header
            .lines()
            .find_map(|line| line.strip_prefix("Content-Length:"))
            .map(|v| v.trim())
            .and_then(|v| v.parse().ok())
            .expect("Content-Length header");

        let body_start = separator_pos + SEPARATOR.len();
        if self.rx.len() < body_start + content_length {
            return None;
        }

        let body_end = body_start + content_length;
        let value: Value = serde_json::from_slice(&self.rx[body_start..body_end]).expect("lsp body json");

        self.rx.drain(..body_end);

        Some(value)
    }

    pub async fn await_response(&mut self, expected_id: i64, timeout_secs: u64) -> Value {
        loop {
            let msg = self.read_message(timeout_secs).await;
            if msg.get("method").is_none() && msg.get("id").and_then(|v| v.as_i64()) == Some(expected_id) {
                return msg;
            }
            if msg.get("method").is_some() && msg.get("id").is_none() {
                self.pending_notifications.push(msg);
            } else if msg.get("method").is_some() {
                self.write(json!({ "jsonrpc": "2.0", "id": msg["id"], "result": null })).await;
                self.server_requests.push(msg);
            }
        }
    }
}
