# brv 0.7.12

Copyright 2026 SEIZIA (Jaeyoung Ko)

로그인 셸이 아닌 곳(앱의 훅·크론)에서 `brv` 설정을 바꿔도 리시버가 스스로 재기동하고, 서비스의 프록시 설정이 사라지지 않는다. 리시버만 바뀌었고 프로토콜과 서버는 그대로다.

## 배경

0.7.11의 수신함을 켠 리눅스 머신에서 `brv wake set --inbox`가 설정은 바꿨지만 재기동에 실패했다(`Failed to connect to bus: No medium found`). 사용자가 `systemctl --user restart brv-daemon`을 직접 쳐야 했다. systemd는 사용자 서비스 관리자를 `XDG_RUNTIME_DIR`로 찾는데, 로그인 세션이 아닌 곳에는 이 변수가 없다.

같은 경로를 살피다 하나를 더 찾았다. 설정을 바꾸는 명령은 재기동하면서 셸의 프록시 변수를 서비스로 옮기는데, 셸에 값이 없으면 서비스 쪽 값을 지웠다. 프록시 뒤의 머신에서 프록시 변수가 없는 훅·크론으로 설정을 바꾸면, 리시버가 다음 기동부터 채널에 붙지 못하게 된다.

## 바뀐 것

- **리눅스: 로그인 세션이 아니어도 서비스 등록·해제·재기동이 된다.** `XDG_RUNTIME_DIR`이 비어 있으면 `/run/user/<uid>`를 채워 `systemctl --user`를 부른다. 이미 있는 값은 건드리지 않는다. 사용자 서비스 관리자가 돌고 있지 않으면 `loginctl enable-linger`를 안내한다.
- **설정을 바꾸는 명령은 서비스의 프록시 값을 지우지 않는다.** `brv wake set`·`brv init`처럼 설정을 바꾸는 명령은 셸에 있는 값을 더하거나 고치기만 한다. 셸에 없는 값을 남겼으면 `proxy settings kept on the service: …`로 알린다(주소의 계정은 가린다). 대소문자만 다른 이름은 같은 설정으로 보고 셸의 값으로 바꾼다.
- **지우려면** 프록시 변수가 없는 셸에서 `brv daemon restart`를 실행한다. `brv daemon install`·`brv daemon restart`와 설치 한 줄은 0.7.10과 같이 셸이 기준이다.

## 갱신 절차

설치 한 줄. 프록시를 쓰는 머신은 **프록시 변수가 있는 셸에서** 실행한다 — 설치 한 줄은 셸에 없는 프록시 값을 지운다. 종전처럼 실행 중인 AI 앱·CLI의 로컬 MCP를 재시작한다.

## 검증

공개 시험·fmt/clippy는 Ubuntu·Windows·macOS CI에서 통과(brv 248건 — 런타임 폴더 판정, 프록시 변수 없는 셸에서의 설정 변경이 저장된 값을 남기는 것의 회귀 시험 추가).

실측: Ubuntu 24.04(WSL)에서 `XDG_RUNTIME_DIR`을 빼면 같은 오류가 나고 `/run/user/<uid>`로 채우면 `systemctl --user`가 동작하는 것.

실측하지 못한 것: 등록된 리눅스 서비스에서 이 버전의 `brv wake set`이 재기동까지 끝나는 전 과정, 프록시 뒤 머신의 훅에서 실행했을 때.

설치: https://brevduva.dev/install.sh 또는 https://brevduva.dev/install.ps1
