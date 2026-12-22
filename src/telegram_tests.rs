use grammers_client::sender::RpcError;
use grammers_client::tl;

use super::*;

fn rpc(code: i32, message: &str) -> InvocationError {
    InvocationError::Rpc(RpcError::from(tl::types::RpcError {
        error_code: code,
        error_message: message.into(),
    }))
}

#[test]
fn explain_flood_wait() {
    let text = explain(&rpc(420, "FLOOD_WAIT_300"));
    assert!(text.contains("300"), "{text}");
}

#[test]
fn explain_dead_session() {
    for (code, name) in
        [(401, "AUTH_KEY_UNREGISTERED"), (401, "SESSION_REVOKED"), (406, "AUTH_KEY_DUPLICATED")]
    {
        let text = explain(&rpc(code, name));
        assert!(text.contains("tg-mcp login"), "{name}: {text}");
    }
    assert!(!explain(&rpc(400, "CHANNEL_PRIVATE")).contains("tg-mcp login"));
}

#[test]
fn keep_message_bounds() {
    let at = |s: &str| s.parse::<Timestamp>().unwrap();
    let args = ReadArgs {
        since: Some(at("2026-12-20T00:00:00Z")),
        until: Some(at("2026-12-22T00:00:00Z")),
        after_id: Some(10),
        before_id: Some(20),
        ..ReadArgs::new(ChatRef::Me, 50)
    };
    let mid = at("2026-12-21T00:00:00Z");
    assert_eq!(keep(20, mid, &args), Bound::Skip);
    assert_eq!(keep(19, mid, &args), Bound::Take);
    assert_eq!(keep(11, mid, &args), Bound::Take);
    assert_eq!(keep(10, mid, &args), Bound::Stop);
    assert_eq!(keep(15, at("2026-12-22T00:00:00Z"), &args), Bound::Take);
    assert_eq!(keep(15, at("2026-12-22T00:00:01Z"), &args), Bound::Skip);
    assert_eq!(keep(15, at("2026-12-20T00:00:00Z"), &args), Bound::Take);
    assert_eq!(keep(15, at("2026-12-19T23:59:59Z"), &args), Bound::Stop);
    assert_eq!(keep(1, mid, &ReadArgs::new(ChatRef::Me, 50)), Bound::Take);
}

#[test]
fn dead_session_is_recognised() {
    assert!(is_dead_session(&rpc(406, "AUTH_KEY_DUPLICATED")));
    assert!(is_dead_session(&rpc(401, "SESSION_REVOKED")));
    assert!(!is_dead_session(&rpc(420, "FLOOD_WAIT_300")));
}

/// An expired view-once message has a document without contents; grammers panics on its name.
#[test]
fn expired_media_is_labelled() {
    let raw = tl::enums::MessageMedia::Document(tl::types::MessageMediaDocument {
        ttl_seconds: Some(1),
        ..empty_document()
    });
    let media = Media::from_raw(raw).unwrap();
    assert_eq!(media_label(&media).as_deref(), Some("expired media"));
    assert!(attachment(&media).is_none());
}

#[test]
fn truncated_chat_list_says_so() {
    let chat =
        |id| Chat { id, kind: "група", title: format!("c{id}"), unread: 1, read_up_to: 0 };
    let out = render_chats(vec![chat(1), chat(2), chat(3)], 2);
    assert!(
        out.contains("c2") && !out.contains("| c3 |") && out.contains("Показано перші 2"),
        "{out}"
    );
    assert!(!render_chats(vec![chat(1), chat(2)], 2).contains("Показано"));
}

#[test]
fn incomplete_download_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("media/a.pdf");
    let files = || std::fs::read_dir(dir.path().join("media")).unwrap().count();

    let mut partial = Partial::create(&path).unwrap();
    partial.write(b"abc").unwrap();
    assert!(partial.finish(Some(5)).is_err());
    assert_eq!(files(), 0);

    assert!(Partial::create(&path).unwrap().finish(None).is_err(), "empty file");
    drop(Partial::create(&path).unwrap());
    assert_eq!(files(), 0);

    let mut partial = Partial::create(&path).unwrap();
    partial.write(b"abcde").unwrap();
    partial.finish(Some(5)).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"abcde");
    assert_eq!(files(), 1);
}

#[tokio::test]
async fn only_the_failed_connection_is_closed() {
    let dir = tempfile::tempdir().unwrap();
    let telegram = Telegram::new(crate::session::tests::ready(dir.path()));
    let first = telegram.link().unwrap().generation;
    telegram.0.state().close_if(first);
    let second = telegram.link().unwrap().generation;
    assert_ne!(first, second);
    telegram.0.state().close_if(first);
    assert_eq!(telegram.link().unwrap().generation, second);
}

/// After `tg-mcp login` a running server must pick up the new session.
#[tokio::test]
async fn dead_session_drops_the_connection() {
    let dir = tempfile::tempdir().unwrap();
    let telegram = Telegram::new(crate::session::tests::ready(dir.path()));
    let before = telegram.link().unwrap().generation;
    let result = telegram
        .run(QUERY_TIMEOUT, |_| async { Err(Fail::Api(rpc(401, "SESSION_REVOKED"))) })
        .await;
    assert!(result.unwrap_err().contains("tg-mcp login"));
    assert_ne!(telegram.link().unwrap().generation, before);
}

#[tokio::test]
async fn library_panic_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let telegram = Telegram::new(crate::session::tests::ready(dir.path()));
    let result = telegram.run(QUERY_TIMEOUT, |_| async { panic!("boom") }).await;
    assert!(result.unwrap_err().contains("внутрішня помилка"));
}

fn empty_document() -> tl::types::MessageMediaDocument {
    tl::types::MessageMediaDocument {
        nopremium: false,
        spoiler: false,
        video: false,
        round: false,
        voice: false,
        document: None,
        alt_documents: None,
        video_cover: None,
        video_timestamp: None,
        ttl_seconds: None,
    }
}

/// Login codes arrive from Telegram's own account; showing them would let a prompt injection
/// take over the user's account.
#[test]
fn login_codes_are_hidden() {
    let code = "Код для входу: 12345";
    let shown = |peer, sender| visible_text(is_service(peer, sender), code);
    assert!(!shown(777000, Some(777000)).contains("12345"));
    assert!(!shown(777000, None).contains("12345"));
    assert!(!shown(-100123, Some(777000)).contains("12345"));
    assert_eq!(shown(-100123, Some(5)), code);
}

/// Even without the text, seeing that a query matched would let a code be guessed digit by digit.
#[test]
fn search_does_not_reveal_hidden_hits() {
    let hit = |id| Msg {
        id,
        chat: None,
        sender: Some("Оля".into()),
        time: Timestamp::UNIX_EPOCH,
        reply_to: None,
        text: "12".into(),
        media: None,
    };
    let run = |limit, scan, peers: &[i64]| {
        let mut hits = Hits::new(limit, scan);
        let mut id = 0;
        for &peer in peers {
            if hits.is_full() {
                break;
            }
            id += i32::from(peer != SERVICE_IDS[0]);
            hits.offer(is_service(peer, None), true, || hit(id));
        }
        (hits.found.iter().map(|m| m.id).collect::<Vec<_>>(), hits.is_cut())
    };
    let service = SERVICE_IDS[0];
    assert_eq!(run(5, 9, &[service]), run(5, 9, &[]));
    assert_eq!(run(2, 9, &[service, 1, service, 1, 1]), run(2, 9, &[1, 1, 1]));
    assert_eq!(run(5, 2, &[service, 1, 1, 1]), run(5, 2, &[1, 1, 1]));
    assert!(is_service(-100123, Some(SERVICE_IDS[0])));
    assert!(!is_service(-100123, Some(5)));
}

/// Every name lookup used to walk all chats, so a few in a row hit Telegram's rate limit.
#[tokio::test(flavor = "current_thread")]
async fn parallel_lookups_share_one_walk() {
    let walks = std::cell::Cell::new(0);
    let walk = || async {
        walks.set(walks.get() + 1);
        tokio::task::yield_now().await;
        Ok::<_, String>(walks.get())
    };
    let shared = Shared::default();
    let minute = Duration::from_secs(60);
    let (a, b, c) =
        tokio::join!(shared.get(minute, walk), shared.get(minute, walk), shared.get(minute, walk));
    assert_eq!((*a.unwrap(), *b.unwrap(), *c.unwrap()), (1, 1, 1));
    assert_eq!(*shared.get(Duration::ZERO, walk).await.unwrap(), 2, "an old list is reread");
}

#[tokio::test(flavor = "current_thread")]
async fn failed_walk_is_not_kept() {
    let shared = Shared::default();
    let minute = Duration::from_secs(60);
    assert!(shared.get(minute, || async { Err::<i32, _>("flood") }).await.is_err());
    assert_eq!(*shared.get(minute, || async { Ok::<_, &str>(7) }).await.unwrap(), 7);
}

/// The "Verification Codes" bot delivers codes for signing in to other services.
#[test]
fn codes_of_other_services_are_hidden() {
    assert!(is_service(489000, None));
    assert!(is_service(-100123, Some(489000)));
}
