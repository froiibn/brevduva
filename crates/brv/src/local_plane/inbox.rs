// Copyright 2026 SEIZIA (Jaeyoung Ko)
// SPDX-License-Identifier: Apache-2.0

//! 수신함 — 턴을 자기 스케줄러(크론·훅)로만 여는 러너의 무인 경로 (2026-12-12, RECEIVER_DESIGN P5).
//!
//! 무인 깨우기는 리시버가 러너 명령을 띄워 턴을 연다. CLI가 없는 앱 호스트는 띄울 명령이 없고 자기
//! 스케줄러로만 턴을 연다 — 그런 바인딩은 깨우는 대신 **수신함 폴더**에 넣는다. 폴더 모양:
//!
//! ```text
//! <설정 디렉터리>/inbox/<org>/<agent>@<channel>/<메시지 id>.json
//! ```
//!
//! - 메시지마다 파일 하나다. 리시버가 원자적으로 만들고(임시 `.tmp` → 이름 바꾸기) 확정·되돌림 때
//!   리시버가 지운다 — 폴더에 있는 `.json` 파일이 곧 아직 확인되지 않은 전달이다. 읽는 쪽은 지우지 않는다.
//! - 파일에는 **표지만** 있다(id·보낸 이·종류·correlation·수락 표). 본문은 수락(`brv receipt <표>` 또는
//!   MCP `receipt`)의 결과로만 나온다 — 읽기와 확인이 한 동작이라 "읽었는데 확인 안 됨"이 없다. 그래서
//!   리시버가 재기동해 표를 잊어도 에이전트가 본문을 봤을 수 없다: 결과 불명이 생기지 않는다(P4).
//! - 리시버가 기동할 때 폴더 전체를 비운다. 옛 프로세스의 표는 무효이고, 그 메시지는 서버가 다시 보낸다.
//!
//! 이 모듈은 파일만 다룬다. 붙들기·연장·되돌리기·확정은 [`super::plane`]이 한다.

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use brevduva_protocol::{Envelope, Expects, Kind};
use serde_json::{Value, json};

/// 설정 디렉터리 아래 수신함 뿌리.
const ROOT: &str = "inbox";
/// 전달 기록의 넘겨받은 쪽 표기 — 세션 id 자리에 쓴다. 세션 id(ULID)와 겹치지 않는다.
pub(crate) const OWNER: &str = "inbox";

/// 바인딩의 수신함 폴더.
pub(crate) fn dir_under(root: &Path, binding: &crate::config::Binding) -> anyhow::Result<PathBuf> {
    let org = binding.org.as_deref().unwrap_or("legacy");
    for part in [org, &binding.agent, &binding.channel] {
        brevduva_protocol::Ident::parse(part)?;
    }
    Ok(root
        .join(ROOT)
        .join(org)
        .join(format!("{}@{}", binding.agent, binding.channel)))
}

/// 수신함 파일 하나의 내용 — 표지만, 본문 없음.
pub(crate) fn marker(
    binding: &str,
    envelope: &Envelope,
    receipt: &str,
    hold_until_unix: u64,
) -> Value {
    json!({
        "v": 1,
        "binding": binding,
        "message_id": envelope.id.as_ref().map(|id| id.as_str()),
        "from": envelope.from.as_str(),
        "kind": envelope.kind,
        "correlation_id": envelope.correlation_id.as_ref().map(|id| id.as_str()),
        "expects_reply": envelope.expects == Some(Expects::Reply) || envelope.kind == Kind::Request,
        "receipt_token": receipt,
        "received_at_unix": now_unix(),
        "hold_until_unix": hold_until_unix,
        "receipt_command": format!("brv receipt {receipt}"),
    })
}

/// 파일을 원자적으로 만든다. 폴더는 소유자 전용으로 좁힌다 — 설정 디렉터리와 같은 권한.
pub(crate) fn write(dir: &Path, message_id: &str, marker: &Value) -> anyhow::Result<PathBuf> {
    brevduva_protocol::MessageId::parse(message_id)
        .with_context(|| format!("not a message id: {message_id:?}"))?;
    std::fs::create_dir_all(dir).with_context(|| format!("could not create {dir:?}"))?;
    crate::config::restrict_dir(dir)?;
    let path = dir.join(format!("{message_id}.json"));
    crate::config::write_secret_file(&path, &serde_json::to_string_pretty(marker)?)?;
    Ok(path)
}

/// 파일을 지운다 — 이미 없으면 그만이다.
pub(crate) fn remove(path: &Path) {
    if let Err(error) = std::fs::remove_file(path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, path = %path.display(), "could not remove an inbox file");
    }
}

/// 리시버 기동 때 수신함 전체를 비운다 — 옛 프로세스의 표는 이 프로세스가 모른다.
pub(crate) fn clear(root: &Path) {
    let dir = root.join(ROOT);
    if let Err(error) = std::fs::remove_dir_all(&dir)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, path = %dir.display(), "could not clear the inbox left by an earlier receiver");
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding() -> crate::config::Binding {
        crate::config::Binding {
            org: Some("personal".into()),
            agent: "maron".into(),
            channel: "secretary".into(),
            description: String::new(),
            wake_dir: None,
            wake_command: None,
            wake_args: None,
            inbox: true,
        }
    }

    #[test]
    fn the_folder_is_named_after_the_binding() {
        let dir = dir_under(Path::new("root"), &binding()).unwrap();
        assert_eq!(
            dir,
            Path::new("root")
                .join("inbox")
                .join("personal")
                .join("maron@secretary")
        );
    }

    #[test]
    fn identifiers_that_could_escape_the_folder_are_refused() {
        let mut bad = binding();
        bad.agent = "..".into();
        assert!(dir_under(Path::new("root"), &bad).is_err());
        assert!(write(Path::new("root"), "../x", &json!({})).is_err());
    }
}
