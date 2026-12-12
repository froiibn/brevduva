// Copyright 2026 SEIZIA (Jaeyoung Ko)
// SPDX-License-Identifier: Apache-2.0

//! 셸의 프록시 변수를 서비스로 옮기기 (2026-12-12).
//!
//! 리시버는 OS 서비스로 돈다(P1). 서비스 프로세스는 사용자 셸의 환경을 받지 못하므로, 셸에서
//! `HTTPS_PROXY`를 설정해도 서비스의 HTTP·WS 접속(`ws_proxy`)은 그것을 모른다. 서비스 정의
//! 자체에 적는 길은 윈도우에서 관리자 승인이 필요해, 승격 없이 도는 `brv daemon restart`
//! (설정 변경·설치 한 줄이 부른다)가 닿지 못한다.
//!
//! 그래서 `brv daemon install`·`brv daemon restart`가 **실행한 셸의 프록시 변수를 서비스
//! 프로필 폴더의 `proxy.env`에 그대로 옮겨 적고**(셸에 없으면 파일을 지운다 — 셸이 기준),
//! 설정을 바꾸는 명령이 부르는 재기동은 **더하거나 고치기만 하고 지우지 않는다**(`Missing` —
//! 2026-12-12 번복: 처음엔 이 길도 지웠다). 서비스는 시작할 때(스레드가 생기기 전) 그 파일의 값 가운데 자기 환경에 없는 것만 입는다.
//! 서비스 환경에 이미 있는 값(관리자가 서비스에 직접 준 값)이 이긴다. 입은 값은 깨우는 러너에도
//! 그대로 상속된다. 파일은 주소에 자격 증명이 있을 수 있어 토큰 파일과 같은 방식으로 쓴다.

use std::path::{Path, PathBuf};

/// 옮기는 변수 — reqwest·`ws_proxy`의 판정기가 읽는 것과 같다(대소문자 각각).
pub const NAMES: [&str; 8] = [
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "ALL_PROXY",
    "all_proxy",
    "NO_PROXY",
    "no_proxy",
];

const FILE_NAME: &str = "proxy.env";

/// 서비스 프로필(`config.toml`) 옆의 `proxy.env`.
pub fn file_for(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(FILE_NAME)
}

/// 주어진 환경에서 옮길 변수 — 비어 있는 값은 없는 것으로 본다.
fn capture(env: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    NAMES
        .iter()
        .filter_map(|name| {
            env(name)
                .filter(|v| !v.trim().is_empty())
                .map(|v| ((*name).to_owned(), v))
        })
        .collect()
}

fn render(vars: &[(String, String)]) -> String {
    let mut text = String::from(
        "# brv: proxy settings carried from the shell that ran `brv daemon install`/`restart`.\n\
         # Rewritten on every install/restart — change the shell's variables, not this file.\n",
    );
    for (name, value) in vars {
        text.push_str(&format!("{name}={value}\n"));
    }
    text
}

/// 파일 내용 해석 — 아는 이름만, 주석·빈 줄·모르는 이름은 버린다.
fn parse(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (name, value) = line.split_once('=')?;
            let name = name.trim();
            let value = value.trim();
            (NAMES.contains(&name) && !value.is_empty())
                .then(|| (name.to_owned(), value.to_owned()))
        })
        .collect()
}

/// 저장된 값 — 파일이 없거나 읽을 수 없으면 빈 목록.
pub fn saved(config_path: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(file_for(config_path))
        .map(|t| parse(&t))
        .unwrap_or_default()
}

/// 서비스가 기동 때 입을 값 — 저장된 것 가운데 지금 환경에 없는 것만.
pub fn to_adopt(config_path: &Path, env: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    saved(config_path)
        .into_iter()
        .filter(|(name, _)| env(name).is_none_or(|v| v.trim().is_empty()))
        .collect()
}

/// 저장돼 있는데 지금 셸에는 없는 값을 어떻게 할지 (2026-12-12 사용자 결정).
///
/// 앱 호스트의 훅·크론에는 로그인 셸의 프록시 변수가 없다. 거기서 `brv wake set` 같은 설정 변경을
/// 실행했다고 서비스의 프록시가 지워지면, 프록시 뒤의 머신은 다음 기동부터 채널에 붙지 못한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// 셸이 기준 — 지운다. 서비스를 직접 다루는 명령(`brv daemon install`·`restart`, 설치 한 줄)만
    Remove,
    /// 남긴다 — 설정을 바꾸는 명령이 곁들여 하는 등록·재기동
    Keep,
}

/// `carry`가 한 일.
#[derive(Debug, PartialEq, Eq)]
pub enum Carried {
    /// 파일이 이미 셸과 같았다(또는 둘 다 없었다)
    Unchanged,
    /// 셸에 없는 값이 있지만 남겼다(`Missing::Keep`) — 파일은 그대로다
    Kept(Vec<(String, String)>),
    /// 셸의 값으로 새로 쓰거나 고쳐 썼다
    Written(Vec<(String, String)>),
    /// 셸에 값이 없어 파일을 지웠다
    Removed,
}

/// 셸(이 프로세스)의 프록시 변수를 서비스 프로필 옆 파일에 옮겨 적는다.
pub fn carry(config_path: &Path, missing: Missing) -> anyhow::Result<Carried> {
    carry_with(config_path, missing, |name| std::env::var(name).ok())
}

/// 저장된 값 위에 셸의 값을 얹는다. 대소문자만 다른 이름은 같은 설정이다 — 셸이 `https_proxy`를 주면
/// 저장된 `HTTPS_PROXY`는 옛 값이므로 남기지 않는다. 순서는 `NAMES`(파일과 비교할 수 있게).
fn overlay(saved: &[(String, String)], shell: &[(String, String)]) -> Vec<(String, String)> {
    let find = |vars: &[(String, String)], name: &str| {
        vars.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
    };
    NAMES
        .iter()
        .filter_map(|name| {
            let value = if shell.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
                find(shell, name)
            } else {
                find(saved, name)
            };
            value.map(|v| ((*name).to_owned(), v))
        })
        .collect()
}

fn carry_with(
    config_path: &Path,
    missing: Missing,
    env: impl Fn(&str) -> Option<String>,
) -> anyhow::Result<Carried> {
    let path = file_for(config_path);
    let shell = capture(env);
    let vars = match missing {
        Missing::Remove => shell.clone(),
        Missing::Keep => overlay(&saved(config_path), &shell),
    };
    if vars.is_empty() {
        return match std::fs::remove_file(&path) {
            Ok(()) => Ok(Carried::Removed),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Carried::Unchanged),
            Err(e) => Err(anyhow::Error::new(e).context(format!("cannot remove {path:?}"))),
        };
    }
    if saved(config_path) == vars {
        return Ok(if vars == shell {
            Carried::Unchanged
        } else {
            Carried::Kept(vars)
        });
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
        // 주소에 자격 증명이 있을 수 있다 — 토큰 파일과 같은 좁힌 폴더·원자적 쓰기.
        // 서비스 프로필 폴더를 직접 좁힌다(`secure_config_dir`는 이 프로세스의 프로필 폴더를 본다)
        if let Err(e) = crate::config::restrict_dir(dir) {
            eprintln!("warning: could not restrict permissions on {dir:?}: {e}");
        }
    }
    crate::config::write_secret_file(&path, &render(&vars))?;
    Ok(Carried::Written(vars))
}

/// 사람에게 보일 한 줄 — 주소의 `user:pass@`는 가린다.
pub fn describe(vars: &[(String, String)]) -> String {
    vars.iter()
        .map(|(name, value)| format!("{name}={}", mask_credentials(value)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn mask_credentials(value: &str) -> String {
    let Some(scheme_end) = value.find("://") else {
        return value.to_owned();
    };
    let rest = &value[scheme_end + 3..];
    let authority_end = rest.find('/').unwrap_or(rest.len());
    match rest[..authority_end].rfind('@') {
        Some(at) => format!("{}***@{}", &value[..scheme_end + 3], &rest[at + 1..]),
        None => value.to_owned(),
    }
}

/// `carry`를 하고 결과를 사용자에게 한 줄로 알린다 — 실패해도 설치·재기동은 계속한다.
pub fn carry_and_report(config_path: &Path, missing: Missing) {
    match carry(config_path, missing) {
        Ok(Carried::Written(vars)) => {
            println!("proxy settings carried to the service: {}", describe(&vars))
        }
        Ok(Carried::Removed) => {
            println!("proxy settings removed from the service (this shell has none)")
        }
        Ok(Carried::Kept(vars)) => println!(
            "proxy settings kept on the service: {} (not all set in this shell — to drop them, run `brv daemon restart` from a shell without them)",
            describe(&vars)
        ),
        Ok(Carried::Unchanged) => {}
        Err(e) => {
            println!("warning: could not carry this shell's proxy settings to the service: {e:#}")
        }
    }
}

/// 서비스 등록을 지울 때 — 이 기능이 만든 파일도 지운다(수칙 9).
pub fn remove(config_path: &Path) {
    let _ = std::fs::remove_file(file_for(config_path));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |name| map.get(name).cloned()
    }

    fn temp_profile(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("brv-proxy-env-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("config.toml")
    }

    #[test]
    fn carry_mirrors_the_shell_and_removes_when_gone() {
        let config = temp_profile("mirror");
        let shell = env_of(&[
            ("HTTPS_PROXY", "http://alice:pw@proxy.corp:3128"),
            ("no_proxy", "localhost,.corp"),
            ("HTTP_PROXY", "  "),
        ]);
        let written = carry_with(&config, Missing::Remove, &shell).unwrap();
        assert_eq!(
            written,
            Carried::Written(vec![
                (
                    "HTTPS_PROXY".into(),
                    "http://alice:pw@proxy.corp:3128".into()
                ),
                ("no_proxy".into(), "localhost,.corp".into()),
            ])
        );
        // 같은 셸로 다시 — 손대지 않는다
        assert_eq!(
            carry_with(&config, Missing::Remove, &shell).unwrap(),
            Carried::Unchanged
        );
        // 셸에서 값이 빠지면 파일도 빠진다
        assert_eq!(
            carry_with(&config, Missing::Remove, env_of(&[])).unwrap(),
            Carried::Removed
        );
        assert!(!file_for(&config).exists());
        assert_eq!(
            carry_with(&config, Missing::Remove, env_of(&[])).unwrap(),
            Carried::Unchanged
        );
        let _ = std::fs::remove_dir_all(config.parent().unwrap());
    }

    /// 2026-12-12 사용자 결정: 훅·크론에서 설정을 바꿨다고 서비스의 프록시가 사라지지 않는다.
    #[test]
    fn a_config_change_from_a_shell_without_proxies_keeps_the_saved_ones() {
        let config = temp_profile("keep");
        // 저장된 것이 없으면 만들지 않는다
        assert_eq!(
            carry_with(&config, Missing::Keep, env_of(&[])).unwrap(),
            Carried::Unchanged
        );
        assert!(!file_for(&config).exists());
        let shell = env_of(&[
            ("HTTPS_PROXY", "http://old.corp:3128"),
            ("NO_PROXY", "localhost"),
        ]);
        carry_with(&config, Missing::Keep, &shell).unwrap();
        assert_eq!(
            carry_with(&config, Missing::Keep, &shell).unwrap(),
            Carried::Unchanged
        );
        let before = saved(&config);
        assert_eq!(
            carry_with(&config, Missing::Keep, env_of(&[])).unwrap(),
            Carried::Kept(before.clone())
        );
        assert_eq!(saved(&config), before);
        // 셸이 준 값은 고친다 — 대소문자만 다른 옛 값은 남기지 않고, 셸에 없는 나머지는 남긴다
        let merged = vec![
            ("https_proxy".to_owned(), "http://new.corp:3128".to_owned()),
            ("NO_PROXY".to_owned(), "localhost".to_owned()),
        ];
        assert_eq!(
            carry_with(
                &config,
                Missing::Keep,
                env_of(&[("https_proxy", "http://new.corp:3128")])
            )
            .unwrap(),
            Carried::Written(merged.clone())
        );
        assert_eq!(saved(&config), merged);
        let _ = std::fs::remove_dir_all(config.parent().unwrap());
    }

    #[test]
    fn service_adopts_only_what_its_environment_lacks() {
        let config = temp_profile("adopt");
        carry_with(
            &config,
            Missing::Remove,
            env_of(&[
                ("HTTPS_PROXY", "http://proxy.corp:3128"),
                ("NO_PROXY", "localhost"),
            ]),
        )
        .unwrap();
        // 서비스 환경에 관리자가 준 NO_PROXY가 있으면 그것이 이긴다
        let adopt = to_adopt(&config, env_of(&[("NO_PROXY", "10.0.0.0/8")]));
        assert_eq!(
            adopt,
            vec![("HTTPS_PROXY".into(), "http://proxy.corp:3128".into())]
        );
        let _ = std::fs::remove_dir_all(config.parent().unwrap());
    }

    #[test]
    fn parse_ignores_comments_and_unknown_names() {
        let vars = parse("# note\n\nHTTPS_PROXY=http://p:1\nPATH=/evil\nNO_PROXY=\n");
        assert_eq!(vars, vec![("HTTPS_PROXY".into(), "http://p:1".into())]);
    }

    #[test]
    fn describe_hides_credentials() {
        let text = describe(&[
            (
                "HTTPS_PROXY".into(),
                "http://bob:hunter2@proxy.corp:3128".into(),
            ),
            ("NO_PROXY".into(), "localhost".into()),
        ]);
        assert_eq!(
            text,
            "HTTPS_PROXY=http://***@proxy.corp:3128, NO_PROXY=localhost"
        );
        assert!(!text.contains("hunter2"));
    }

    #[cfg(unix)]
    #[test]
    fn file_is_private() {
        use std::os::unix::fs::PermissionsExt as _;
        let config = temp_profile("mode");
        carry_with(
            &config,
            Missing::Remove,
            env_of(&[("HTTPS_PROXY", "http://u:p@h:1")]),
        )
        .unwrap();
        let mode = std::fs::metadata(file_for(&config))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(config.parent().unwrap());
    }
}
