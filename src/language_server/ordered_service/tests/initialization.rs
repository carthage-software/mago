use super::*;

struct InitializingServer {
    calls: Arc<AtomicUsize>,
    started: Arc<Notify>,
    release: Arc<Notify>,
    fail_first: bool,
}

impl LanguageServer for InitializingServer {
    async fn initialize(&self, _: InitializeParams) -> JsonRpcResult<InitializeResult> {
        if self.calls.fetch_add(1, Ordering::Relaxed) == 0 {
            self.started.notify_one();
            self.release.notified().await;
            if self.fail_first {
                return Err(Error::internal_error());
            }
        }
        Ok(InitializeResult::default())
    }

    async fn shutdown(&self) -> JsonRpcResult<()> {
        Ok(())
    }
}

/// Holds the worker until the sender fires.
fn block(service: &OrderedService<LspService<InitializingServer>>) -> (oneshot::Sender<()>, Handler) {
    let (release, wait) = oneshot::channel();
    let handler = Box::pin(async move {
        wait.await.unwrap();
        Ok(None)
    });
    let (_, reply, _) = service.queue.enqueue(None, handler, false, service.stopped()).unwrap();
    (release, reply)
}

#[tokio::test(flavor = "current_thread")]
async fn a_pending_initialize_rejects_another_initialize() {
    let calls = Arc::new(AtomicUsize::new(0));
    let started = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let backend = InitializingServer {
        calls: Arc::clone(&calls),
        started: Arc::clone(&started),
        release: Arc::clone(&release),
        fail_first: false,
    };
    let mut service = lsp_service(backend);
    assert!(
        service
            .call(Request::build("initialize").params(json!({"capabilities": {}})).finish())
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    let first = service.call(initialize(1));
    timeout(DEADLINE, started.notified()).await.unwrap();
    let second = service.call(initialize(2));
    release.notify_one();
    assert!(timeout(DEADLINE, first).await.unwrap().unwrap().unwrap().is_ok());
    let response = timeout(DEADLINE, second).await.unwrap().unwrap().unwrap();
    assert_eq!(response.error().map(|error| error.code), Some(ErrorCode::InvalidRequest));
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[tokio::test(flavor = "current_thread")]
async fn initialize_can_retry_after_an_error() {
    let calls = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(Notify::new());
    release.notify_one();
    let backend = InitializingServer { calls: Arc::clone(&calls), started: Arc::default(), release, fail_first: true };
    let mut service = lsp_service(backend);
    let response = timeout(DEADLINE, service.call(initialize(1))).await.unwrap().unwrap().unwrap();
    assert_eq!(response.error().unwrap().code, ErrorCode::InternalError);
    assert!(matches!(*service.session.lock().unwrap(), SessionState::Starting));
    assert!(timeout(DEADLINE, service.call(initialize(2))).await.unwrap().unwrap().unwrap().is_ok());
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    assert!(matches!(*service.session.lock().unwrap(), SessionState::Running));
}

#[tokio::test(flavor = "current_thread")]
async fn dropping_a_queued_initialize_reply_still_initializes_and_frees_its_id() {
    let calls = Arc::new(AtomicUsize::new(0));
    let release = Arc::new(Notify::new());
    release.notify_one();
    let backend = InitializingServer { calls: Arc::clone(&calls), started: Arc::default(), release, fail_first: false };
    let mut service = lsp_service(backend);
    let (release, blocker) = block(&service);
    drop(service.call(initialize(1)));
    release.send(()).unwrap();
    timeout(DEADLINE, blocker).await.unwrap().unwrap();
    // This reply proves the worker has passed the dropped initialize reply.
    timeout(DEADLINE, service.call(Request::build("before-retry").id(2).finish())).await.unwrap().unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    assert!(matches!(*service.session.lock().unwrap(), SessionState::Running));
    let reuse = hover(1);
    let response = timeout(DEADLINE, service.call(reuse)).await.unwrap().unwrap().unwrap();
    assert_eq!(response.error().unwrap().code, ErrorCode::MethodNotFound);
}

#[tokio::test(flavor = "current_thread")]
async fn dropping_a_queued_request_reply_frees_its_id() {
    let release = Arc::new(Notify::new());
    release.notify_one();
    let backend = InitializingServer { calls: Arc::default(), started: Arc::default(), release, fail_first: false };
    let mut service = lsp_service(backend);
    service.call(initialize(1)).await.unwrap();
    let (release, blocker) = block(&service);
    drop(service.call(hover(2)));
    release.send(()).unwrap();
    timeout(DEADLINE, blocker).await.unwrap().unwrap();
    timeout(DEADLINE, service.call(Request::build("before-retry").id(3).finish())).await.unwrap().unwrap();
    let response = timeout(DEADLINE, service.call(hover(2))).await.unwrap().unwrap().unwrap();
    assert_eq!(response.error().unwrap().code, ErrorCode::MethodNotFound);
}

#[tokio::test(flavor = "current_thread")]
async fn cancelled_initialization_allows_retry() {
    for queued in [false, true] {
        let calls = Arc::new(AtomicUsize::new(0));
        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let backend = InitializingServer {
            calls: Arc::clone(&calls),
            started: Arc::clone(&started),
            release: Arc::clone(&release),
            fail_first: false,
        };
        let mut service = lsp_service(backend);
        let blocker = queued.then(|| block(&service));
        let reply = service.call(initialize(1));
        if !queued {
            timeout(DEADLINE, started.notified()).await.unwrap();
        }
        service.call(cancel(1)).await.unwrap();
        let response = timeout(DEADLINE, reply).await.unwrap().unwrap().unwrap();
        assert_eq!(response.error().unwrap().code, ErrorCode::RequestCancelled);
        assert!(matches!(*service.session.lock().unwrap(), SessionState::Starting));
        if let Some((unblock, blocker)) = blocker {
            unblock.send(()).unwrap();
            timeout(DEADLINE, blocker).await.unwrap().unwrap();
            assert_eq!(calls.load(Ordering::Relaxed), 0);
        }
        release.notify_one();
        assert!(timeout(DEADLINE, service.call(initialize(1))).await.unwrap().unwrap().unwrap().is_ok());
        assert_eq!(calls.load(Ordering::Relaxed), if queued { 1 } else { 2 });
        assert!(matches!(*service.session.lock().unwrap(), SessionState::Running));
    }
}
