// Copyright 2026 SEIZIA (Jaeyoung Ko)
// SPDX-License-Identifier: Apache-2.0

//! 스펙 예시 동형 테스트 — PROTOCOL.md의 예시 구조가 crate 타입으로 그대로
//! 표현되는지 검증하는 회귀 지점. 스펙 예시의 `01J5X...` 류 자리표시자는
//! 유효한 ULID로 치환했다 (구조는 동일).

use brevduva_protocol::{
    Address, ClientFrame, ClientOp, Envelope, Expects, Kind, PresenceState, ServerFrame, ServerOp,
};

/// PROTOCOL.md 3장 엔벨로프 예시 (전달된 형태 — id·ts 포함).
#[test]
fn section3_envelope_example() {
    let json = r#"{
        "v": 1,
        "id": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
        "ts": "2026-08-25T09:30:00.000Z",
        "client_key": "01BX5ZZKBKACTAV9WEVGEMMVRZ",
        "from": "backend",
        "to": "agent:frontend",
        "kind": "request",
        "correlation_id": null,
        "expects": "reply",
        "ttl_ms": 600000,
        "hops": 0,
        "content_type": "text/markdown",
        "payload": "로그인 API 응답 포맷이 이렇게 바뀐다...",
        "payload_ref": null,
        "meta": {}
    }"#;
    let envelope: Envelope = serde_json::from_str(json).unwrap();
    envelope.validate_delivered().unwrap();
    assert_eq!(envelope.kind, Kind::Request);
    assert_eq!(envelope.expects, Some(Expects::Reply));
    assert_eq!(envelope.to, Address::parse("agent:frontend").unwrap());

    // 재직렬화 후에도 같은 의미로 읽히는지 (null 필드는 생략 표기로 정규화된다)
    let round: Envelope = serde_json::from_str(&serde_json::to_string(&envelope).unwrap()).unwrap();
    assert_eq!(envelope, round);
}

/// PROTOCOL.md 7장 프레임 예시 — 클라이언트 JOIN/SUB/PUB, 서버 OK/ERR/DELIVER.
#[test]
fn section7_frame_examples() {
    let join: ClientFrame = serde_json::from_str(
        r#"{ "op": "JOIN", "seq": 1, "body": {
            "channel": "myapp",
            "token": "tok-123",
            "capabilities": {
                "agent": "frontend",
                "description": "React 앱 담당",
                "max_inline_bytes": 262144,
                "content_types": ["text/*"],
                "encodings": ["json"],
                "modes": ["poll"],
                "meta": {}
            }
        } }"#,
    )
    .unwrap();
    assert!(matches!(join.op, ClientOp::Join { .. }));

    let publish: ClientFrame = serde_json::from_str(
        r#"{ "op": "PUB", "seq": 3, "body": {
            "v": 1,
            "client_key": "01BX5ZZKBKACTAV9WEVGEMMVRZ",
            "from": "backend",
            "to": "broadcast",
            "kind": "message",
            "expects": "ack",
            "hops": 0,
            "content_type": "text/markdown",
            "payload": "백엔드가 이렇게 바뀌었다 — 영향받는 애들은 맞춰라",
            "meta": {}
        } }"#,
    )
    .unwrap();
    match &publish.op {
        ClientOp::Pub(envelope) => {
            envelope.validate().unwrap();
            // 발행 시점 — 서버 발급 필드는 아직 없다
            assert!(envelope.id.is_none() && envelope.ts.is_none());
        }
        other => panic!("expected PUB, got {other:?}"),
    }

    let deliver: ServerFrame = serde_json::from_str(
        r#"{ "op": "DELIVER", "seq": 101, "body": {
            "v": 1,
            "id": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
            "ts": "2026-08-25T09:30:00.000Z",
            "client_key": "01BX5ZZKBKACTAV9WEVGEMMVRZ",
            "from": "backend",
            "to": "agent:frontend",
            "kind": "request",
            "expects": "reply",
            "hops": 0,
            "content_type": "text/markdown",
            "payload": "스펙 알려줘",
            "meta": {}
        } }"#,
    )
    .unwrap();
    match &deliver.op {
        ServerOp::Deliver(envelope) => envelope.validate_delivered().unwrap(),
        other => panic!("expected DELIVER, got {other:?}"),
    }
}

/// PROTOCOL.md 7장 — 지명 전달 PUB의 OK는 받는 쪽의 지금 수신 상태를 싣는다 (2026-12-04).
/// 필드가 없는 OK(방송·토픽, 이 필드를 모르는 서버)도 그대로 읽힌다.
#[test]
fn section7_pub_ok_carries_the_recipient_state() {
    let ok: ServerFrame = serde_json::from_str(
        r#"{ "op": "OK", "re": 3, "body": { "id": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
            "recipient": { "agent": "frontend", "state": "idle", "last_seen": "2026-11-26T11:22:14Z" } } }"#,
    )
    .unwrap();
    let ServerOp::Ok(body) = &ok.op else {
        panic!("expected OK, got {:?}", ok.op);
    };
    let recipient = body.recipient.as_ref().expect("recipient state");
    assert_eq!(recipient.agent.as_str(), "frontend");
    assert_eq!(recipient.state, PresenceState::Idle);
    assert!(recipient.last_seen.is_some());
    // 타입 필드로 읽혔다 — 전방 호환용 보존 칸으로 흘러가지 않는다
    assert!(body.extra.is_empty(), "{:?}", body.extra);

    let plain: ServerFrame = serde_json::from_str(
        r#"{ "op": "OK", "re": 3, "body": { "id": "01ARZ3NDEKTSV4RRFFQ69G5FAV" } }"#,
    )
    .unwrap();
    let ServerOp::Ok(body) = &plain.op else {
        panic!("expected OK, got {:?}", plain.op);
    };
    assert!(body.recipient.is_none());
    // 없는 필드는 직렬화에서도 생략된다 — 옛 클라이언트가 보는 모양은 그대로다
    assert!(!serde_json::to_string(&plain).unwrap().contains("recipient"));
}

/// PROTOCOL.md 5.4 — 미전달 통지는 `_system`이 내는 실패 보고다 (2026-12-04): 원본을 가리키는
/// `correlation_id`를 달고, 3.1의 판정으로 **최종 응답**이라 답을 기다리던 쪽이 실패로 끝난다.
#[test]
fn section5_4_undelivered_notice_is_a_final_failed_report() {
    let notice: Envelope = serde_json::from_str(
        r#"{
            "v": 1,
            "id": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
            "ts": "2026-12-04T09:30:00.000Z",
            "client_key": "01BX5ZZKBKACTAV9WEVGEMMVRZ",
            "from": "_system",
            "to": "agent:backend",
            "kind": "report",
            "correlation_id": "01BX5ZZKBKACTAV9WEVGEMMVRZ",
            "ttl_ms": 86400000,
            "hops": 0,
            "content_type": "application/json",
            "payload": "{\"status\":\"failed\",\"reason\":\"undelivered-expired\",\"recipient\":\"frontend\",\"recipient_state\":\"idle\",\"recipient_last_seen\":\"2026-11-26T11:22:14Z\",\"detail\":\"the message waited in the recipient's queue until its ttl and was never received\"}",
            "meta": {}
        }"#,
    )
    .unwrap();
    notice.validate_delivered().unwrap();
    assert_eq!(notice.kind, Kind::Report);
    assert_eq!(notice.from.as_str(), "_system");
    assert!(notice.is_final_reply(), "a failed report ends the wait");
    assert!(notice.satisfies_expectation(Expects::Reply));
    assert!(notice.satisfies_expectation(Expects::Ack));
}
