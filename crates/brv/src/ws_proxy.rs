// Copyright 2026 SEIZIA (Jaeyoung Ko)
// SPDX-License-Identifier: Apache-2.0

//! 서버 WS 접속의 프록시 대응 (2026-12-12).
//!
//! 서버로 가는 HTTP 요청(reqwest)은 처음부터 `HTTPS_PROXY`·`HTTP_PROXY`·`ALL_PROXY`·
//! `NO_PROXY`(대소문자 둘 다)를 따랐지만, WS는 서버에 직접 TCP로 붙었다. 그래서 프록시를
//! 거쳐야만 바깥에 나가는 머신에서는 등록(HTTP)은 되는데 채널 접속(WS)만 실패했다.
//!
//! 여기서는 프록시 판정을 reqwest와 **같은 판정기**(`hyper_util` `Matcher::from_system`,
//! reqwest가 기본으로 쓰는 것)로 하고, 걸리면 프록시에 HTTP `CONNECT`로 터널을 연 뒤 그 위에서
//! TLS·WS 핸드셰이크를 한다. 두 경로가 같은 판정기를 쓰므로 HTTP는 되고 WS는 안 되는 어긋남이
//! 다시 생기지 않는다.
//!
//! 지원 범위: `http://` 프록시(주소의 `user:pass@`는 `Proxy-Authorization: Basic`으로).
//! `https://`·`socks5://` 프록시는 이유를 밝힌 오류로 거부한다(조용히 직결하지 않는다).

use std::time::Duration;

use anyhow::{Context as _, bail};
use hyper::Uri;
use hyper_util::client::proxy::matcher::{Intercept, Matcher};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

pub(crate) type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// 프록시가 CONNECT에 답하기를 기다리는 시간 — 그 뒤의 TLS·WS 핸드셰이크는 직결과 같다.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// CONNECT 응답 머리의 상한 — 넘으면 프록시가 아니라고 본다.
const MAX_CONNECT_RESPONSE: usize = 16 * 1024;

/// 서버 WS에 붙는다. 환경의 프록시 설정을 reqwest와 같은 규칙으로 따른다.
pub(crate) async fn connect(url: &str) -> anyhow::Result<Ws> {
    connect_with(url, &Matcher::from_system()).await
}

/// `connect`의 본체 — 시험이 환경변수 대신 판정기를 직접 넘길 수 있게 나눴다.
pub(crate) async fn connect_with(url: &str, proxies: &Matcher) -> anyhow::Result<Ws> {
    let target = Target::parse(url)?;
    let Some(proxy) = proxies.intercept(&target.match_uri) else {
        let (ws, _) = tokio_tungstenite::connect_async(url)
            .await
            .context("ws connect")?;
        return Ok(ws);
    };
    let via = proxy_label(&proxy);
    let tunnel = open_tunnel(&proxy, &target)
        .await
        .with_context(|| format!("ws connect via proxy {via}"))?;
    let (ws, _) = tokio_tungstenite::client_async_tls(url, tunnel)
        .await
        .with_context(|| format!("ws handshake through proxy {via}"))?;
    Ok(ws)
}

/// 접속 대상 — 판정용 `http(s)://` 주소와 CONNECT에 쓸 `host:port`.
struct Target {
    match_uri: Uri,
    authority: String,
}

impl Target {
    fn parse(url: &str) -> anyhow::Result<Self> {
        let uri: Uri = url.parse().with_context(|| format!("bad ws url {url}"))?;
        let (scheme, default_port) = match uri.scheme_str() {
            Some("wss") => ("https", 443),
            Some("ws") => ("http", 80),
            other => bail!("unsupported ws scheme {other:?} in {url}"),
        };
        let host = uri
            .host()
            .with_context(|| format!("no host in ws url {url}"))?;
        let port = uri.port_u16().unwrap_or(default_port);
        // `Uri::host()`는 IPv6를 대괄호째 돌려준다 — CONNECT 대상에도 그대로 쓴다
        let authority = format!("{host}:{port}");
        let match_uri = format!("{scheme}://{authority}/")
            .parse()
            .context("proxy match uri")?;
        Ok(Self {
            match_uri,
            authority,
        })
    }
}

/// 오류·로그에 쓸 프록시 이름 — 주소의 자격 증명은 빼고 `scheme://host:port`만.
fn proxy_label(proxy: &Intercept) -> String {
    let uri = proxy.uri();
    format!(
        "{}://{}:{}",
        uri.scheme_str().unwrap_or("?"),
        uri.host().unwrap_or("?"),
        uri.port_u16()
            .map_or_else(|| "?".to_string(), |p| p.to_string())
    )
}

async fn open_tunnel(proxy: &Intercept, target: &Target) -> anyhow::Result<TcpStream> {
    let uri = proxy.uri();
    match uri.scheme_str() {
        Some("http") => {}
        Some(other) => bail!(
            "{other}:// proxies are not supported for the channel connection — use an http:// proxy"
        ),
        None => bail!("proxy address has no scheme"),
    }
    let host = uri.host().context("proxy address has no host")?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let port = uri.port_u16().unwrap_or(80);

    let mut stream = timeout(CONNECT_TIMEOUT, TcpStream::connect((host, port)))
        .await
        .context("timed out reaching the proxy")?
        .context("cannot reach the proxy")?;

    let mut request = format!(
        "CONNECT {0} HTTP/1.1\r\nHost: {0}\r\nProxy-Connection: Keep-Alive\r\n",
        target.authority
    );
    if let Some(auth) = proxy.basic_auth() {
        let auth = auth
            .to_str()
            .context("proxy credentials are not valid header text")?;
        request.push_str(&format!("Proxy-Authorization: {auth}\r\n"));
    }
    request.push_str("\r\n");
    stream
        .write_all(request.as_bytes())
        .await
        .context("sending CONNECT to the proxy")?;

    let head = timeout(CONNECT_TIMEOUT, read_response_head(&mut stream))
        .await
        .context("timed out waiting for the proxy to answer CONNECT")??;
    let status_line = head.lines().next().unwrap_or_default();
    let code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse::<u16>().ok())
        .with_context(|| format!("proxy answered CONNECT with {status_line:?}"))?;
    if !(200..300).contains(&code) {
        let hint = if code == 407 {
            " — the proxy needs credentials (put them in the proxy address: http://user:pass@host:port)"
        } else {
            ""
        };
        bail!(
            "proxy refused CONNECT {}: {status_line}{hint}",
            target.authority
        );
    }
    Ok(stream)
}

/// 응답 머리(빈 줄까지)만 읽는다. 터널이 열린 뒤의 바이트(TLS)는 남겨 둬야 하므로 한 바이트씩.
async fn read_response_head(stream: &mut TcpStream) -> anyhow::Result<String> {
    let mut head = Vec::with_capacity(256);
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream
            .read(&mut byte)
            .await
            .context("reading the proxy's CONNECT answer")?
            == 0
        {
            bail!("proxy closed the connection before answering CONNECT");
        }
        head.push(byte[0]);
        if head.len() > MAX_CONNECT_RESPONSE {
            bail!("proxy's CONNECT answer is too long");
        }
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{SinkExt as _, StreamExt as _};
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::Message;

    /// 한 번 받고 받은 글을 되돌려 주는 WS 서버. 주소를 돌려준다.
    async fn echo_ws_server() -> std::net::SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(socket).await.unwrap();
            if let Some(Ok(msg)) = ws.next().await {
                ws.send(msg).await.unwrap();
            }
        });
        addr
    }

    /// CONNECT 하나를 받아 `answer`로 답하고, 2xx면 대상과 양방향으로 잇는 프록시.
    /// 받은 요청 머리를 `seen`으로 넘긴다.
    async fn fake_proxy(
        answer: &'static str,
    ) -> (std::net::SocketAddr, tokio::sync::oneshot::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (seen_tx, seen_rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let (mut client, _) = listener.accept().await.unwrap();
            let head = read_response_head(&mut client).await.unwrap();
            let target = head
                .lines()
                .next()
                .unwrap()
                .split_whitespace()
                .nth(1)
                .unwrap()
                .to_string();
            seen_tx.send(head).unwrap();
            client.write_all(answer.as_bytes()).await.unwrap();
            if answer.starts_with("HTTP/1.1 2") {
                let mut upstream = TcpStream::connect(target).await.unwrap();
                let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
            }
        });
        (addr, seen_rx)
    }

    #[tokio::test]
    async fn tunnels_through_http_proxy_with_credentials() {
        let server = echo_ws_server().await;
        let (proxy, seen) = fake_proxy("HTTP/1.1 200 Connection established\r\n\r\n").await;
        let matcher = Matcher::builder()
            .http(format!("http://alice:s3cret@{proxy}"))
            .build();

        let mut ws = connect_with(&format!("ws://{server}/v1/ws"), &matcher)
            .await
            .unwrap();
        ws.send(Message::text("ping")).await.unwrap();
        let echoed = ws.next().await.unwrap().unwrap();
        assert_eq!(echoed.into_text().unwrap().as_str(), "ping");

        let head = seen.await.unwrap();
        assert!(head.starts_with(&format!("CONNECT {server} HTTP/1.1\r\n")));
        // alice:s3cret → Basic YWxpY2U6czNjcmV0
        assert!(head.contains("Proxy-Authorization: Basic YWxpY2U6czNjcmV0\r\n"));
    }

    #[tokio::test]
    async fn proxy_refusal_is_reported_with_status_and_hint() {
        let (proxy, _seen) = fake_proxy("HTTP/1.1 407 Proxy Authentication Required\r\n\r\n").await;
        let matcher = Matcher::builder().http(format!("http://{proxy}")).build();

        let err = connect_with("ws://127.0.0.1:9/v1/ws", &matcher)
            .await
            .unwrap_err();
        let text = format!("{err:#}");
        assert!(
            text.contains(&format!("via proxy http://{proxy}")),
            "{text}"
        );
        assert!(text.contains("407"), "{text}");
        assert!(text.contains("needs credentials"), "{text}");
    }

    #[tokio::test]
    async fn no_proxy_list_connects_directly() {
        let server = echo_ws_server().await;
        // 프록시 주소는 아무도 듣지 않는 곳 — 거기로 가면 실패한다
        let matcher = Matcher::builder()
            .http("http://127.0.0.1:9")
            .no("127.0.0.1")
            .build();

        let mut ws = connect_with(&format!("ws://{server}/v1/ws"), &matcher)
            .await
            .unwrap();
        ws.send(Message::text("direct")).await.unwrap();
        assert!(ws.next().await.unwrap().is_ok());
    }

    #[tokio::test]
    async fn unsupported_proxy_scheme_is_refused_not_bypassed() {
        let matcher = Matcher::builder().https("socks5://127.0.0.1:1080").build();
        let err = connect_with("wss://brv.example.com/v1/ws", &matcher)
            .await
            .unwrap_err();
        let text = format!("{err:#}");
        assert!(
            text.contains("socks5:// proxies are not supported"),
            "{text}"
        );
        // 자격 증명 없는 이름만 드러난다
        assert!(text.contains("via proxy socks5://127.0.0.1:1080"), "{text}");
    }

    #[test]
    fn target_maps_ws_schemes_and_default_ports() {
        let t = Target::parse("wss://brv.example.com/v1/ws").unwrap();
        assert_eq!(t.authority, "brv.example.com:443");
        assert_eq!(t.match_uri.scheme_str(), Some("https"));
        let t = Target::parse("ws://10.0.0.5:8080/v1/ws").unwrap();
        assert_eq!(t.authority, "10.0.0.5:8080");
        assert_eq!(t.match_uri.scheme_str(), Some("http"));
    }

    #[test]
    fn proxy_label_hides_credentials() {
        let matcher = Matcher::builder()
            .https("http://bob:hunter2@proxy.corp:3128")
            .build();
        let proxy = matcher
            .intercept(&"https://brv.example.com/".parse().unwrap())
            .unwrap();
        assert_eq!(proxy_label(&proxy), "http://proxy.corp:3128");
    }
}
