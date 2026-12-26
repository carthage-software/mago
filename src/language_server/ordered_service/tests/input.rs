use super::*;

#[test]
fn ranged_changes_are_not_coalesced() {
    let request = change("file:///test.php", 1, "\"\n😀\\");
    let mut ranged = serde_json::to_value(&request).unwrap();
    ranged["params"]["contentChanges"][0]["range"] = json!({
        "start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 1}
    });

    assert!(full_change(&serde_json::from_value(ranged).unwrap()).is_none());
}

#[tokio::test(flavor = "current_thread")]
async fn replacing_text_reuses_its_byte_budget() {
    let (mut service, ready, release) = blocked_service(1);
    let block = Request::build("block").id(1).finish();
    let replacement = change("file:///test.php", 3, &"x".repeat(1024));
    let total =
        encoded_size(&block, INPUT_BYTES_LIMIT).unwrap() + encoded_size(&replacement, INPUT_BYTES_LIMIT).unwrap();
    service.input = InputBudget::new(total);
    let first = service.call(block);
    timeout(DEADLINE, ready).await.unwrap().unwrap();
    let queued = service.call(change("file:///test.php", 2, "old"));
    assert!(service.call(replacement).await.unwrap().is_none());
    assert_eq!(service.input.retained_bytes(), total);
    assert_eq!(service.inner.calls.created.load(Ordering::Relaxed), 3);
    release.send(()).unwrap();
    timeout(DEADLINE, queued).await.unwrap().unwrap();
    first.await.unwrap();
    processed(&service, 2).await;
    assert_eq!(*service.inner.calls.methods.lock().unwrap(), ["block", "textDocument/didChange"]);
    timeout(DEADLINE, async {
        while service.input.retained_bytes() != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "current_thread")]
async fn coalescing_requires_rising_versions() {
    for version in [1, 2] {
        let (mut service, ready, release) = blocked_service(2);
        let first = service.call(Request::build("block").id(1).finish());
        timeout(DEADLINE, ready).await.unwrap().unwrap();
        let second = service.call(change("file:///test.php", 2, "new"));
        let third = service.call(change("file:///test.php", version, "old"));
        assert_eq!(service.inner.calls.created.load(Ordering::Relaxed), 3);
        release.send(()).unwrap();
        timeout(DEADLINE, third).await.unwrap().unwrap();
        second.await.unwrap();
        first.await.unwrap();
        processed(&service, 3).await;
        assert_eq!(
            *service.inner.calls.methods.lock().unwrap(),
            ["block", "textDocument/didChange", "textDocument/didChange"]
        );
    }
}

#[tokio::test(flavor = "current_thread")]
async fn notification_bytes_pass_the_budget_and_hold_requests_back() {
    let (mut service, ready, release) = blocked_service(4);
    service.call(Request::build("initialize").id(9).finish()).await.unwrap();
    let block = Request::build("block").id(1).finish();
    let block_size = encoded_size(&block, INPUT_BYTES_LIMIT).unwrap();
    service.input = InputBudget::new(block_size);
    let first = service.call(block);
    timeout(DEADLINE, ready).await.unwrap().unwrap();
    let change = change("file:///test.php", 1, &"x".repeat(1024));
    assert!(timeout(DEADLINE, service.call(change)).await.unwrap().unwrap().is_none());
    assert_eq!(service.inner.calls.created.load(Ordering::Relaxed), 3);
    assert!(service.input.retained_bytes() > block_size + 1024);
    let busy = service.call(Request::build("query").id(2).finish()).await.unwrap().unwrap();
    assert_eq!(busy.error().unwrap().code, ErrorCode::ServerError(-32000));
    assert!(!*service.stopped.borrow());
    release.send(()).unwrap();
    assert!(first.await.unwrap().unwrap().is_ok());
    timeout(DEADLINE, async {
        while service.input.retained_bytes() != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(service.call(Request::build("query").id(2).finish()).await.unwrap().unwrap().is_ok());
}

#[tokio::test(flavor = "current_thread")]
async fn cancellation_frees_payload_bytes_when_the_budget_is_full() {
    let (mut service, ready, release) = blocked_service(1);
    let block = Request::build("block").id(1).finish();
    let request = Request::build("queued").id(2).finish();
    let block_size = encoded_size(&block, INPUT_BYTES_LIMIT).unwrap();
    let limit = block_size + encoded_size(&request, INPUT_BYTES_LIMIT).unwrap();
    service.input = InputBudget::new(limit);
    let first = service.call(block);
    timeout(DEADLINE, ready).await.unwrap().unwrap();
    let queued = service.call(request);
    assert_eq!(service.input.retained_bytes(), limit);
    service.call(cancel(2)).await.unwrap();
    assert_eq!(queued.await.unwrap().unwrap().error().unwrap().code, ErrorCode::RequestCancelled);
    assert_eq!(service.input.retained_bytes(), block_size);
    release.send(()).unwrap();
    timeout(DEADLINE, first).await.unwrap().unwrap();
    assert_eq!(service.input.retained_bytes(), 0);
}

#[tokio::test(flavor = "current_thread")]
async fn dropping_the_service_releases_active_and_queued_payloads() {
    let started = Arc::new(Notify::new());
    let signal = Arc::clone(&started);
    let mut service = lsp_service(TestServer(signal, Arc::default()));
    let retained = service.input.counter();
    service.call(initialize(1)).await.unwrap();
    let active = service.call(hover(2));
    timeout(DEADLINE, started.notified()).await.unwrap();
    let queued = service.call(change("file:///test.php", 1, &"x".repeat(1024)));
    assert!(retained.load(Ordering::Relaxed) > 1024);
    drop(service);
    assert!(timeout(DEADLINE, active).await.unwrap().unwrap().is_none());
    assert!(timeout(DEADLINE, queued).await.unwrap().unwrap().is_none());
    timeout(DEADLINE, async {
        while retained.load(Ordering::Relaxed) != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "current_thread")]
async fn alternating_documents_keep_one_queued_text_each_until_another_message() {
    let (mut service, ready, release) = blocked_service(2);
    let first = service.call(Request::build("block").id(1).finish());
    timeout(DEADLINE, ready).await.unwrap().unwrap();
    for version in 1..=20 {
        for uri in ["file:///a.php", "file:///b.php"] {
            service.call(change(uri, version, &"x".repeat(1024))).await.unwrap();
        }
    }
    assert_eq!(service.inner.calls.created.load(Ordering::Relaxed), 41);
    assert!(service.input.retained_bytes() < 3 * 1024 + 512);
    let queued = service.queue.tasks();
    queued.spawn(async {});
    service.call(change("file:///a.php", 21, "after")).await.unwrap();
    service.call(Request::build("textDocument/didSave").finish()).await.unwrap();
    service.call(change("file:///b.php", 21, "after")).await.unwrap();
    release.send(()).unwrap();
    first.await.unwrap();
    processed(&service, 6).await;
    assert_eq!(
        *service.inner.calls.methods.lock().unwrap(),
        [
            "block",
            "textDocument/didChange",
            "textDocument/didChange",
            "textDocument/didChange",
            "textDocument/didSave",
            "textDocument/didChange"
        ]
    );
}

#[tokio::test(flavor = "current_thread")]
async fn only_well_formed_buffer_writes_make_the_job_before_them_wait() {
    let open = |params| Request::build("textDocument/didOpen").params(params).finish();
    let document = json!({ "uri": "file:///a.php", "languageId": "php", "version": 1, "text": "" });
    for (request, follows) in [
        (open(json!({ "textDocument": document })), true),
        (open(json!({ "textDocument": { "uri": "file:///a.php" } })), false),
        (change("file:///a.php", 1, ""), true),
        (Request::build("textDocument/didSave").finish(), false),
        (Request::build("textDocument/hover").id(2).finish(), false),
    ] {
        let method = request.to_string();
        let (mut service, ready, release) = blocked_service(2);
        let first = service.call(Request::build("block").id(1).finish());
        timeout(DEADLINE, ready).await.unwrap().unwrap();
        let tasks = service.queue.tasks();
        assert!(!tasks.buffer_follows());
        let reply = service.call(request);
        assert_eq!(tasks.buffer_follows(), follows, "{method}");
        release.send(()).unwrap();
        first.await.unwrap();
        drop(reply);
    }
}
