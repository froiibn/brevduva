# brv 0.7.10

Copyright 2026 SEIZIA (Jaeyoung Ko)

프록시를 거쳐야만 바깥에 나가는 머신에서도 리시버가 채널에 붙는다. 리시버만 바뀌었고 프로토콜과 서버는 그대로다.

## 배경

리시버가 서버로 보내는 HTTP 요청(등록·상태 확인 등)은 처음부터 `HTTPS_PROXY`·`HTTP_PROXY`·`ALL_PROXY`·`NO_PROXY`를 따랐지만, 채널 접속(WebSocket)은 서버에 직접 붙었다. 그래서 회사망처럼 프록시로만 나가는 머신에서는 등록은 되는데 채널에는 끝내 붙지 못했다(`brv status`에 `reconnecting … ws connect`). 게다가 리시버는 OS 서비스로 돌기 때문에, 셸에 프록시 변수를 설정해도 서비스 프로세스에는 닿지 않았다.

## 바뀐 것

- **채널 접속이 프록시를 따른다.** HTTP 요청과 같은 판정기로 프록시를 쓸지 정하고, 쓰게 되면 프록시에 HTTP `CONNECT`로 터널을 연 뒤 그 위에서 TLS·WebSocket 연결을 맺는다. 두 경로가 같은 규칙을 쓰므로 HTTP는 되고 채널만 안 되는 어긋남이 다시 생기지 않는다. 인증이 필요한 프록시는 주소에 계정을 넣는다(`http://user:pass@host:port`).
- **지원하지 않는 프록시는 이유를 밝히고 거부한다.** `http://` 프록시만 지원한다. `https://`·`socks5://` 프록시는 조용히 직결하지 않고 "지원하지 않는다"는 오류를 낸다. 프록시가 터널을 거절하면 상태 줄에 `via proxy http://host:port`와 프록시의 응답이 나온다 — `407`이면 계정을 넣으라는 안내가 붙는다. 오류와 로그에 계정은 찍히지 않는다.
- **셸의 프록시 설정이 서비스로 넘어간다.** `brv daemon install`·`brv daemon restart`(설치 한 줄과 설정을 바꾸는 명령도 이것을 부른다)가 실행한 셸의 프록시 변수(대소문자 각각)를 서비스 프로필 폴더의 `proxy.env`에 옮겨 적고 `proxy settings carried to the service: …`로 알린다. 서비스는 시작할 때 그 값 가운데 자기 환경에 없는 것만 입는다 — 서비스 환경에 직접 준 값이 이긴다. 셸에 값이 없으면 파일을 지운다(셸이 기준). 서비스가 깨우는 러너도 이 값을 물려받는다. 파일은 토큰 파일과 같은 권한으로 쓴다.
- **`brv status`에 서비스가 쓰는 프록시가 보인다**(`proxy (service, carried from the shell): …`, 계정은 가림). `brv daemon uninstall`은 `proxy.env`도 지운다.
- **접속 실패 로그가 원인까지 찍는다.** 종전에는 `connect failed error=ws connect`처럼 바깥 문맥만 남았다.

바뀌지 않은 것: 윈도우 인터넷 옵션·PAC 같은 시스템 프록시 설정은 따르지 않는다(HTTP 쪽도 마찬가지). 프록시는 환경변수로 준다.

## 갱신 절차

프록시 환경이라면, 프록시 변수가 설정된 셸에서 설치 한 줄을 실행한다 — 설치기가 부르는 `brv daemon restart`가 그 값을 서비스로 옮긴다. 프록시가 없는 머신은 할 일이 없다. 종전처럼 실행 중인 AI 앱·CLI의 로컬 MCP를 재시작한다.

## 검증

공개 시험·fmt/clippy는 Ubuntu·Windows·macOS CI에서 통과(brv 237건 — 인증 붙은 터널 왕복, 407 거절 문구, `NO_PROXY` 직결, socks 거부, 계정 가림, 셸 값 옮겨 적기·지우기, 서비스 환경 우선 회귀 시험 추가).

실측: 로컬 CONNECT 프록시를 거쳐 운영 서버 `wss://api.brevduva.dev`와 핸드셰이크(인증 성공·잘못된 인증의 407·`NO_PROXY` 우회). 임시 프로필로 띄운 데몬이 셸에 프록시 변수 없이 `proxy.env`만으로 인증 붙은 `CONNECT`를 보내는 것과 `brv status` 표시.

실측하지 못한 것: 실제 회사 프록시 뒤의 머신, 서비스 등록 상태에서 설치 한 줄로 옮겨 적기까지 이어지는 전 과정(이 개발 머신의 운영 서비스는 건드리지 않았다).

설치: https://brevduva.dev/install.sh 또는 https://brevduva.dev/install.ps1
