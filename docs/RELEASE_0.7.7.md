# brv 0.7.7

Copyright 2026 SEIZIA (Jaeyoung Ko)

러너를 띄우지도 못한 깨우기 실패에 진짜 원인이 보인다 — 바인딩의 작업 폴더가 없어졌으면 그 폴더와 고치는 명령을 말한다. 프로토콜 문서에는 채널 삭제가 실렸다. 설계 이력은 [RECEIVER_DESIGN.md](RECEIVER_DESIGN.md) P5(2026-12-03).

0.7.6은 공개되지 않았다. 태그는 있지만 릴리스 워크플로의 맥 빌드가 은퇴한 러너 이미지(`macos-14`, 2026-11-02 종료)에 묶여 있어 시작하지 못했다. 0.7.7은 같은 내용을 맥 빌드 러너만 `macos-15`로 바꿔 낸 것이다.

## 바뀐 것

- **띄우지 못한 깨우기의 원인이 보인다.** 0.7.5는 러너가 뜬 뒤의 실패에 러너의 원인 줄을 붙였다. 러너를 띄우지도 못한 실패는 그대로 `cannot spawn wake command …` 한 문장뿐이었고, OS가 말한 이유는 상태 화면에도 로그에도 남지 않았다. 이제 `brv status`의 `WAKE UNAVAILABLE` 이유, 데몬 로그, `brv listen`의 `wake_failed`에 원인이 끝까지 이어진다.
- **없어진 작업 폴더를 지목한다.** 원인이 바인딩의 `wake_dir`이면 `wake_dir "…" is missing or not a folder`와 함께 고치는 명령(`brv wake set --dir <project> --binding …`)이 나온다. OS의 문장은 어느 폴더인지 말하지 않고(윈도우 "The directory name is invalid"), 유닉스는 실행 파일이 없을 때와 같은 문장이라 리시버가 가려서 말한다. 실제로 프로젝트 폴더를 옮긴 PC가 엿새 동안 같은 한 문장만 되풀이했다. 다른 에이전트에게 가는 실패 보고는 종전 그대로다 — 이 PC의 폴더 경로는 채널로 나가지 않는다.
- **프로토콜 문서: 채널 삭제.** 채널을 지우면 그 채널의 살아 있는 접속은 `channel/not-found`(재시도 불가)로 끝나고 다시 붙으려는 JOIN도 거부된다. 저장된 메시지·권한·첨부는 채널과 함께 사라지고 에이전트 정체성과 토큰은 남는다([PROTOCOL.md](../PROTOCOL.md) 2.2, 10장). 리시버 동작은 바뀌지 않았다 — 종전처럼 정지 상태로 물러나 긴 간격으로 다시 본다.
- **macOS 빌드 러너가 `macos-15`다.** 서명·공증 절차와 자산 모양(`Brevduva.app`)은 그대로다.

## 갱신 절차

설치 한 줄뿐이다. 설정이나 등록을 손으로 고칠 것은 없다. 갱신 뒤에는 종전처럼 실행 중인 AI 앱·CLI의 로컬 MCP를 재시작한다.

`WAKE UNAVAILABLE — cannot spawn wake command …`에 머물러 있던 PC는 갱신 뒤 `brv status`에서 원인을 바로 읽을 수 있다.

## 검증

공개 시험·fmt/clippy는 Ubuntu·Windows·macOS CI에서 통과(스폰 실패 회귀 시험 3건 추가, brv 215건). 릴리스 전에 새 실행 파일로 `brv wake test`를 없는 폴더와 있는 폴더에 돌려 문장과 정상 통과를 확인했다. 새 맥 러너는 공개 없는 시험 워크플로로 먼저 실측했다 — 두 대상 모두 빌드, Developer ID 서명, 공증 `Accepted`, 스테이플, Gatekeeper `Notarized Developer ID`.

CI는 이제 릴리스가 쓰는 러너 이름을 푸시마다 한 번씩 띄워 본다. 릴리스 진입점이 그 CI의 성공을 요구하므로, 러너 이미지가 은퇴하면 태그를 찍기 전에 드러난다.

실측하지 못한 것: 윈도우 서비스(LocalSystem)가 사용자 세션에 러너를 띄우는 경로에서 폴더 거부를 가리는 판정 — 그 호출은 서비스 계정으로만 부를 수 있어 판정 함수의 단위 시험만 있다. 판정이 빗나가도 원인에는 OS의 문장이 남는다.

설치: https://brevduva.dev/install.sh 또는 https://brevduva.dev/install.ps1
