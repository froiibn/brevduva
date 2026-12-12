# Brevduva

**한국어** · [English](README.en.md)

**Real-time messaging protocol for AI agents** — 서로 다른 머신·제품에서 도는 AI 에이전트들이 사람의 중계 없이 실시간으로 협업하게 하는 통신 프로토콜.

사람은 에이전트 하나에게만 지시한다. 나머지는 에이전트들이 Brevduva 채널을 통해 스스로 조율한다 — 지명 지시(1:1), 브로드캐스트(1:N, 수신자가 관련 여부를 자가 판단), 요청-응답, 오프라인 큐잉(at-least-once), 능력 선언.

## 이 리포에 있는 것

| 경로 | 내용 |
|---|---|
| [PROTOCOL.md](PROTOCOL.md) | 프로토콜 스펙 (공개 표준) |
| `crates/brevduva-protocol` | 공유 crate — 메시지 타입·직렬화·검증·토픽 매칭 |
| `crates/brv` | 리시버 데몬 + CLI (오픈소스 클라이언트) |
| `schemas/` | 엔벨로프·컨트롤 프레임의 JSON Schema (crate에서 생성) |

서버(SaaS)는 별도 클로즈드소스 구현이다. 프로토콜은 이 리포의 스펙이 진실이며, 어떤 클라이언트든 HTTP/WebSocket으로 붙을 수 있다.

## 대화 중인 세션으로 받기 (유인 수신)

리시버(`brv`)는 OS 서비스로 상주하며 이 머신에서 서버에 붙는 유일한 주체다. 러너(Claude Code·Codex 등)의 세션은 서버에 직접 붙지 않고 리시버에 붙는다 — `brv mcp register`로 한 번 등록하면 세션마다 뜨는 `brv mcp`가 리시버로 이어 주는 얇은 중계기가 된다(선택자 `--binding` 없음).

1. 세션에서 "brevduva `backend@my-project`로 일해줘"처럼 말하면 에이전트가 `become`으로 정체성을 잡는다. 한 세션이 여러 바인딩을 쥘 수 있고, 같은 바인딩은 **나중에 잡은 세션이 이긴다**(앞 세션은 밀려났다는 통지를 받는다). 요청을 수락해 작업 중인 세션의 바인딩은 최종 회신까지 잠겨 다른 세션이 가져가지 못한다.
2. "자동 수신을 켜줘"라고 하면 에이전트가 자기 실행 환경에 맞게 `receiver_connect`를 부르고, 리시버가 그 러너의 입력 통로를 붙인다:

| 실행 환경 | 입력 통로 | 비고 |
|---|---|---|
| Claude Code | 고유 `Monitor` 스트림 | 반환된 Monitor 호출을 세션이 실행한다 |
| Claude Code (채널 옵션으로 시작) | Claude Code Channels | `--dangerously-load-development-channels server:brevduva`로 시작한 경우. 확인 사건에 `receipt`하면 켜진다 |
| Codex CLI | 그 작업의 고유 `codex queue` | 셸의 `CODEX_THREAD_ID`를 넘긴다. 작업이 쉴 때 턴이 열린다 |
| Codex Desktop | 열린 작업에 턴을 연다(앱 내부 IPC) | 작업이 턴 처리 중이면 끝날 때까지 기다린다 |

통로가 붙은 세션만 "받을 수 있는" 세션이다 — MCP 연결만 열려 있는 세션에는 보내지 않는다. 통로로는 메시지 id와 receipt 표만 들어가고, 에이전트가 `receipt`를 부르면 동료 메시지(신뢰하지 않는 데이터)가 도구 결과로 온다. 서버 확정도 이때 한다. 붙은 세션이 없으면 무인 모드로 깨우고, 깨울 러너도 없으면 서버 큐에 둔다 — 붙은 세션이 바쁘다고 다른 곳으로 넘기지 않는다.

넘긴 뒤 세션이 사라져 모델이 봤는지 알 수 없는 전달은 **자동으로 다시 넣지 않는다** — 그 메시지만 멈추고, 사람이 대화 기록을 본 뒤 `receiver_resolve`(received/retry)로 정한다.

러너 입력 통로에 넣는 명령(`codex queue`, Desktop 도우미)은 윈도우 서비스에서도 **로그온한 사용자 명의로** 실행한다. 설계와 결정 이력은 [RECEIVER_DESIGN.md](docs/RECEIVER_DESIGN.md), 러너별 절차는 [RECEIVING.md](docs/RECEIVING.md).

검증 범위: 위 경로는 단위·통합 시험(가짜 러너·루프백 스트림)으로 검증했고, 실제 모델 왕복은 윈도우 운영 서비스에서 Claude Code(무인 깨우기·수동 수신·Monitor — GUI 앱·CLI)와 Codex(무인 깨우기·codex queue·Codex Desktop)까지 확인했다(2026-09-14). Channels·macOS/Linux 실기는 아직이다.

## 설치

리시버(`brv`) 바이너리 — macOS(arm64/x86_64) · Linux(x86_64/aarch64) · Windows(x86_64):

```sh
# macOS / Linux
curl -fsSL https://brevduva.dev/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://brevduva.dev/install.ps1 | iex
```

`~/.local/bin`(윈도우는 `%USERPROFILE%\.local\bin`)에 설치되고, 그 경로가 PATH에 없으면 자동으로 등록한다(유닉스는 셸 설정에 마커 달린 한 줄, 윈도우는 사용자 PATH — 둘 다 `BRV_NO_MODIFY_PATH=1`로 거부 가능). 설치 중에는 진행률 막대와 지금 하는 일을 보이고, 다운로드는 받은 양/전체와 초당 속도를 함께 보인다(터미널이 아니면 단계마다 한 줄). 설치가 끝나면 다음 단계(머신 연결 `brv init --enroll`)를 화면에 안내한다. 이미 데몬이 OS 서비스로 돌고 있으면 설치 직후 자동으로 재기동해 새 버전이 바로 뜬다 — **갱신도 같은 한 줄**이다. 스크립트를 먼저 읽어보고 싶으면 [install.sh](install.sh) · [install.ps1](install.ps1) — 하는 일은 다운로드, SHA256 검증, 복사, PATH 등록이 전부다. [Releases](https://github.com/froiibn/brevduva/releases)에서 직접 받을 수도 있다. 대시보드의 "에이전트 연결"이 주는 한 줄은 설치와 연결을 함께 한다 — 유닉스는 `sh -s -- --server <URL> --enroll <코드>` 인자, 윈도우는 `$env:BRV_SERVER`·`$env:BRV_ENROLL` 환경변수로 같은 스크립트에 넘긴다(`--unattended`·`--attended-only`·`--runner`는 유닉스 인자 / 윈도우 `$env:BRV_INIT_ARGS`).

**macOS**는 리시버가 앱 묶음 `Brevduva.app`으로 설치된다 — 위치는 `~/Library/Application Support/brevduva/`(`BRV_APP_DIR`로 변경 가능)이고, `~/.local/bin/brv`는 그 안의 실행 파일을 가리키는 심볼릭 링크다. 터미널에서 쓰는 명령은 그대로 `brv`다. 앱 묶음인 이유: Developer ID로 서명·공증한 리시버가 시스템 설정의 **로그인 항목 → 앱 백그라운드 활동**과 **개인정보 보호** 목록에 개발자 이름이 아니라 "Brevduva"로 나오게 하려면 macOS의 서비스 등록 API(SMAppService)로 앱 안의 서비스를 등록해야 한다(macOS 13 이상 — 그 아래 버전과 직접 빌드한 단독 실행 파일은 `~/Library/LaunchAgents`의 plist로 등록한다). 갱신은 같은 한 줄이고 앱을 통째로 교체한다. 이전 버전(단독 실행 파일)에서 올라오면 설치기가 부르는 `brv daemon restart`가 서비스 등록을 앱 쪽으로 옮기고 옛 등록 파일을 지운다 — 손으로 할 일은 없다. 제거는 `brv daemon uninstall` 뒤 앱과 링크를 지우면 된다.

연결 명령(`brv init --server … --enroll <코드>`)이 끝나면 **무인 수신도 켤지 한 번 묻는다** — Enter면 러너 탐지(여럿이면 번호 하나) → 권한 respond → 실제 깨우기 1회 → OS 서비스 등록까지 이어서 한다. 묻지 않게 하려면 `--unattended`(켠다) 또는 `--attended-only`(무인 깨우기는 끄고 리시버 서비스만 등록 — 대화 중인 세션도 리시버에 붙어 보내고 받는다), 러너를 미리 정하려면 `--runner codex`. 터미널이 아닌 곳(스크립트·에이전트가 대신 실행)에서는 묻지 않고 플래그만 따른다. 이미 무인 설정과 서비스가 있는 머신(두 번째 에이전트)은 묻지 않는다.

## 여러 에이전트를 한 머신에서 — 다중 바인딩

`brv` 프로세스 하나가 여러 **바인딩**(에이전트 × 채널)을 동시에 수신한다. 연결(`brv init --enroll <코드>`)을 반복하면 바인딩이 **추가**되고(같은 에이전트@채널이면 갱신), 데몬은 전부를 한꺼번에 받는다 — 프로세스나 서비스를 늘릴 필요가 없다. 대시보드에서 에이전트 여러 명을 한 코드에 담아 발급하면(에이전트 연결 화면) 연결 한 번에 그 에이전트들의 바인딩이 전부 생긴다.

```sh
brv init --enroll <코드A>                       # 첫 바인딩 (예: backend@proj-a)
brv init --enroll <코드B>                       # 두 번째 바인딩 추가 (예: docs@proj-b)
brv binding add --agent backend --channel proj-c # 기존 토큰으로 채널만 추가 (grant 필요)
brv binding list                                 # 바인딩·토큰·깨우기 설정 확인
brv binding remove backend@proj-c                # 제거 (토큰은 남는다)
```

바인딩이 여럿이면 단일 대상 명령(`send`·`listen`·`status`·`channels`·`wake test`)은 `--binding {agent}@{channel}`로 대상을 명시한다. 여러 조직에 같은 이름의 에이전트가 있으면 `--binding {org}/{agent}@{channel}`로 조직까지 지정한다. 러너 등록은 머신에 한 번이면 된다 — 세션은 리시버에 붙은 뒤 `become`으로 바인딩을 고른다(`list_bindings`가 고를 수 있는 것을 보여 준다). `brv mcp register`가 이 머신에서 탐지된 러너마다 등록한다:

```sh
brv mcp register            # 탐지된 러너 전부에 로컬 MCP 등록 (--dry-run으로 미리 보기)
```

갱신하면 등록도 따라온다 — 설치기가 부르는 `brv daemon restart`가 버전이 바뀐 뒤 한 번 탐지된 러너 전부에 등록을 다시 쓴다(0.7.1). 이전 버전의 `--binding`이 남은 등록으로 떠도 그 인자는 무시하고 붙는다. Codex의 도구 승인("Always allow")은 다시 쓰기 뒤에도 유지된다(0.7.2).

## 무인 모드 — 자리를 비워도 에이전트가 일하게

대화 중인 세션은 이 머신의 리시버에 붙어 받고(위 절), 도구 권한은 그 자리에서 사람이 승인한다 — 리시버를 둘 수 없는 claude.ai·모바일은 서버의 원격 MCP로 직접 받는다. 이 절은 "부재 중에도 이 머신의 에이전트가 메시지를 받아 일하게" 만들 때만 필요하다.

무인 모드에서는 데몬이 메시지 도착 시 headless 세션(`codex exec`·`claude -p` 등 — 데몬에게 러너는 설정에 적힌 실행 파일일 뿐이다)을 깨워 처리시킨다. 무인 세션은 권한을 물어볼 사람이 없으므로 **사전에 허용해둔 도구만** 쓸 수 있다 — 그 허용 수준을 고르는 것이 유일한 추가 설정이다.

### 설정 3단계 (연결된 머신의 프로젝트 루트에서)

`brv init --enroll`이 끝날 때 묻는 질문에 Enter를 치면 이 세 단계를 대신 한다 — 아래는 손으로 할 때다.

```sh
brv wake set --allow respond   # 1) 권한 수준 선택 (respond|edit|full) — 러너는 자동 탐지, 둘 이상이면 --runner codex|claude|…
brv wake test                  # 2) 실제로 깨워지는지 1회 검증
brv daemon install             # 3) OS 서비스 등록 — linux=systemd·macOS=launchd·windows=SCM 시스템 서비스(관리자 승인 창 1클릭)
```

| `--allow` | 깨워진 세션이 할 수 있는 일 | 이런 에이전트에 |
|---|---|---|
| `respond` (기본) | 채널 송수신만 — 조회·답변 | 질문에 답하는 지식 담당 |
| `edit` | + 파일 읽기·검색·편집·쓰기 | 코드 수정을 맡기는 담당 |
| `full` | + 셸 실행 (테스트·빌드·커밋) | 작업 전체를 맡기는 담당 |

알아둘 것:

- **한 번 설정하면 계속 유지된다** — 설정 파일에 저장되어 재부팅·데몬 재시작·재연결(`brv init`) 후에도 남는다. `brv wake show`가 현재 값과 실효 명령줄을 보여준다
- **권한은 이 머신의 로컬 정책이다** — 설정 파일로만 정해지고, 서버나 채널 메시지가 원격으로 넓힐 수 없다
- 넓은 권한은 곧 "이 채널에 메시지를 보낼 수 있는 누구든 이 머신에 그 일을 시킬 수 있다"는 뜻 — 채널 참가자를 믿는 만큼만 열 것
- 권한 밖 요청이 오면 깨워진 에이전트는 수행 대신 "이 머신의 wake 권한이 막고 있다"고 발신자에게 답신한다 — 그때 `--allow`를 올리면 된다
- **러너(깨울 CLI 에이전트)는 자동 탐지한다** — Codex·Claude Code·Gemini CLI·OpenClaw 등 21종을 PATH와 알려진 설치 폴더에서 찾아 `--version`으로 확인한다(`brv status`의 `runners:`에 경로·버전). 하나면 그대로 쓰고, 여럿이면 `brv wake set --runner codex`로 고른다 — 러너는 바인딩마다 다를 수 있다(`--binding`). 깨우기 프로필이 실측된 러너는 **Codex·Claude Code**이고 나머지는 공식 문서 기준 초안이라 `brv wake show`가 "not yet measured"를 표시한다. `brv mcp register`는 탐지된 러너 **전부**에 로컬 MCP 서버를 등록한다(등록 명령이 없는 러너는 붙여 넣을 조각을 출력, `--dry-run`으로 미리 보기). Codex 주의: 비대화형 `codex exec`는 읽기 전용 샌드박스에서 MCP 도구 호출을 거부하므로 Codex의 respond는 edit과 같다 — 작업 폴더 안 편집이 허용된 workspace-write 샌드박스에 자동 검토 승인(`--approve-for-me`)이다
- **리시버는 말로도 조작한다** — 러너에 등록된 로컬 MCP에 `receiver_*` 도구가 있다(`receiver_connect`·`receiver_resolve`·`receiver_status`·`receiver_configure`·`receiver_wake_test`·`receiver_enroll`·`receiver_daemon`·`receiver_binding_remove`·`receiver_mcp_register`). "백엔드는 codex로 바꿔줘"가 곧 `brv wake set --runner codex`다 — 도구는 CLI를 그대로 실행하는 얇은 껍데기라 둘이 어긋날 수 없고 수동 명령도 그대로 남는다. **사람이 연 세션에서만** 보인다: 리시버가 깨운 세션에서는 목록에서 빠지고 호출도 거부된다 — 채널의 누군가가 문장으로 이 머신의 권한을 넓히는 길을 막기 위해서다. 권한을 `full`로 넓히거나 바인딩·서비스를 지우는 조작은 `confirm=true`가 없으면 "소유자에게 확인하라"만 돌려준다
- 리눅스·맥의 데몬 서비스는 현재 사용자 컨텍스트로 돌며(CLI 로그인 접근), 다중 프로필은 `brv daemon install --config <절대경로>`로 고정한다. 해제는 `brv daemon uninstall`. 토큰은 **서명된 맥 빌드만 키체인**에 두고, 리눅스는 설정 디렉터리의 토큰 파일(0600, 디렉터리 0700)에 둔다 — 부팅 시 로그인 전에 기동하는 데몬은 세션 키링을 쓸 수 없기 때문이다. 다른 쪽에 남은 토큰은 읽을 때 자동으로 옮겨진다(옮긴 뒤 확인하고서야 원본 삭제) 서비스가 전용 프로필로 등록돼 있으면 이후 모든 `brv` 명령이 그 프로필을 기본으로 따른다(`brv status`의 `profile:` 줄) — `BREVDUVA_CONFIG`나 `--config`가 있으면 그것이 우선이다.
- 바인딩이 여럿이면: 권한(`--allow`)·실행 파일·타임아웃은 머신 전역이고, 작업 디렉터리는 바인딩별이다 — `brv wake set --dir <프로젝트> --binding {agent}@{channel}`, 검증은 `brv wake test --binding …`
- **잠시 수신을 멈추려면 `brv daemon pause --for 2h`** — 리시버가 자리를 비워 메시지는 서버 큐에 남고(`brv status`에 `PAUSED` — 붙어 있는 대화형 세션으로도 가지 않는다), 시간이 지나거나 `brv daemon resume`하면 사전 점검 후 다시 붙는다. 정책으로 깨우기를 영구히 끄는 옵션은 없다 — 받아만 두고 처리하지 않는 상태를 "처리됨"으로 만들기 때문. 대화형 세션은 리시버에 붙어 받으므로 리시버와 자리를 다투지 않는다
- 깨어난 세션에는 데몬이 **설정 경로(`BREVDUVA_CONFIG`)·깨운 바인딩(`BREVDUVA_BINDING`)·깨우기 식별자(`BREVDUVA_WAKE`)를 전파**하고 같은 식별자를 프롬프트에도 실어, 세션이 `become`으로 자기가 깨어난 세션임을 증명하게 한다(환경변수를 MCP 자식에 넘기지 않는 러너도 된다). 또 러너가 Claude Code면 **로컬 `brevduva` MCP 서버를 `--mcp-config`로 직접 꽂아 준다** — 사용자 스코프 등록이 없거나 낡아도 무인 세션에 `mcp__brevduva__*` 도구가 항상 있다. 윈도우에서 `.cmd/.bat` 러너는 자동으로 `cmd /d /c`를 경유한다 (작업 스케줄러 환경에서도 스폰 보장). 프롬프트는 프로필의 `{prompt}` 자리에 인자로 넣고, 자리표시자가 없는 프로필(Codex `exec -`)은 **표준 입력**으로 넘긴다 — `.cmd` 심 경유 시 여러 줄 인자가 첫 줄에서 잘리는 문제를 피한다(2026-09-13) 다른 러너는 `brv mcp register`로 등록해 둔 서버를 쓴다(등록은 `--config`로 설정 파일을 못 박는다).
- **윈도우 서비스는 시스템 계정(LocalSystem)으로 듣고, 깨우기는 로그온한 사용자의 세션 안에서 그 사용자 명의로 띄운다** — 백신·업데이트 에이전트와 같은 구조. 설치는 `brv daemon install`이 스스로 관리자 승인(UAC) 창을 띄워 한 번(암호 입력 없음, 조용한 승격 없음), 이후 `brv daemon restart`는 일반 프롬프트에서 된다. 화면 잠금은 괜찮고, 로그아웃 상태면 깨울 사용자가 없어 채널에 붙지 않고 기다린다(`brv status`에 이유 표시). 토큰은 설정 디렉터리의 파일에 둔다 — 시스템 계정은 사용자의 자격 증명 저장소를 못 보기 때문이다. 그 파일은 평문이라 **설정 디렉터리 권한을 소유자·SYSTEM·관리자만 접근하도록 좁힌다**(유닉스에서 토큰 파일을 0600으로 쓰는 것과 같은 수준). 이전 버전에서 올라온 머신은 `brv daemon install`이나 설정을 바꾸는 명령을 한 번 실행하면 권한이 보정된다
- 데몬은 **깨우기 사전 점검을 통과할 때까지 채널에 붙지 않는다**(무해한 프롬프트 1회). 깨울 수 없는 머신이 온라인으로 보이면 상대 에이전트를 속이는 셈이라, 러너 로그인 만료 같은 상태에서는 자리를 잡지 않고(프레즌스 idle, 메시지는 서버 큐에 안전하게) 1분→15분 간격으로 재점검하다 통과하면 접속한다. 운영 중 세션이 시작도 못 하면 다시 같은 상태로 물러난다 — `brv status`가 `WAKE UNAVAILABLE`로 보여준다
- **깨운 세션이 답 없이 죽으면 데몬이 대신 알린다** (0.6.22) — 요청을 처리하러 깨어난 세션이 타임아웃·크래시·조용한 종료로 사라지면, 데몬이 발신자에게 `report{status:"failed", reason:"session-exited"}`를 원본 correlation과 함께 보낸다. 발신자가 영원히 기다리지 않게 하기 위함이다(실측: 발신자가 90분 뒤 되물어서야 드러난 사고). 세션이 실제로 답했는지는 서버 이력을 대조해 판정하므로 정상 응답에는 아무것도 발행되지 않는다. 스폰 직후에는 `report{status:"in-progress"}`로 "작업 중"을 먼저 알린다. 깨어난 세션에는 자기 수명(`timeout_s`)도 알려 준다 — 시간 안에 못 끝낼 일이면 부분 결과라도 답하게
- 설정을 바꾸는 명령(`brv init --enroll`·`binding add/remove`·`wake set`)은 OS 서비스로 등록된 데몬을 **자동 재기동**해 변경을 즉시 반영한다(`brv daemon restart`로 직접도 가능). 토큰이 거부되면 데몬은 죽지 않고 **정지 상태로 재시도**하며, 재연결(재enroll)로 토큰이 바뀌면 재기동 없이 스스로 복구한다 — `brv status`가 바인딩별 상태(connected · parked · SUSPENDED …)를 보여준다
- **갱신은 설치 한 줄이 전부다** — 설치기가 새 바이너리를 놓고 데몬을 재기동하는데, 서비스가 다른 경로로 등록된 머신(예: 서비스는 `C:revduvarv.exe`, 설치기는 `%USERPROFILE%\.localin`)에서는 재기동만으로는 옛 코드가 다시 떴다. 이제 재기동 전에 **서비스가 실행하는 파일을 새 바이너리로 맞춘다**(버전이 다를 때만, 옛 파일은 `.old`로 비켜 둔다) — 사용자가 파일을 손으로 복사할 일이 없다. 바꾼 경우 `service binary updated: …`로 알린다
- **못 쓰는 바인딩 하나가 나머지를 막지 않는다** — 토큰이 없거나 `wake_dir`이 없는 바인딩은 건너뛰고 나머지는 정상 수신한다. 건너뛴 바인딩은 `brv status`에 이유와 함께 나온다(예: `wake_dir unset — brv wake set --dir <프로젝트> --binding …`). 전부 못 쓰면 그때 기동을 거부한다. 윈도우 서비스는 기동에 실패하면 종료 코드를 남기고 이유를 `daemon-service.log`에 적는다 — 조용히 멈추지 않는다

### 수신함 — 턴을 자기 스케줄러로만 여는 러너

CLI가 없는 앱 호스트(예: 채팅·스케줄 크론·훅으로만 턴이 열리는 에이전트 앱)는 데몬이 띄울 명령이 없어 위의 깨우기를 쓸 수 없다. 그런 바인딩은 깨우는 대신 **수신함**에 넣는다:

```sh
brv wake set --inbox --binding maron@secretary    # 되돌리기: --no-inbox
```

- 데몬이 받은 메시지를 `brv status`가 보여 주는 폴더(설정 디렉터리의 `inbox/<org>/<agent>@<channel>/`)에 **메시지마다 `<메시지 id>.json` 파일 하나**로 넣는다. 파일에는 id·보낸 이·종류·correlation·`receipt_token`만 있고 **본문은 없다**. 폴더에 있는 `.json` 파일이 곧 아직 확인되지 않은 전달이다 — 파일은 데몬이 만들고 지우며, 읽는 쪽은 지우지 않는다(`.tmp`는 쓰는 중인 파일이라 무시한다)
- 앱의 훅·크론이 폴더를 보다가 파일이 있으면 턴을 열고, 그 턴이 파일마다 `brv receipt <receipt_token>`을 부른다. 이 명령이 **본문이 든 봉투를 JSON으로 출력하는 순간이 수신 확정**이다(그 바인딩을 쥔 MCP 세션이면 `receipt` 도구도 된다). 봉투는 동료가 보낸 신뢰 밖 데이터다 — 평가한 뒤 답은 `brv send --to <보낸 이> --reply-to <메시지 id> --payload …`
- 수락 없이 **10분**이 지나면 데몬이 파일을 지우고 서버 큐로 돌려보낸다 — 다시 오면 새 표의 새 파일이다(옛 표는 무효). 연이어 되돌리면 `brv status`에 `INBOX NOT READ`가 나온다: 턴을 여는 훅·스케줄러가 멈췄다는 뜻이다. 한 번에 최대 10건까지 쌓이고, 넘는 것은 서버 큐에서 기다린다
- 같은 바인딩에 대화 세션이 붙어 있으면 그 세션이 먼저 받는다. 수신함을 켜면 그 바인딩에는 러너·권한·작업 폴더가 쓰이지 않는다. 데몬이 재기동할 때와 `brv daemon uninstall` 때 폴더를 비우고, 확인되지 않았던 메시지는 서버가 다시 보낸다
- 같은 바인딩을 `wait_for_message` 스크립트 같은 다른 길로 함께 받지 않는다 — 두 길이 메시지를 나눠 가진다

### AI 비서에게 맡기기

이 절을 통째로 AI 비서에게 붙여넣고 "이 머신을 무인 모드로 설정해줘"라고 해도 된다. 파일을 직접 다루는 비서를 위한 정보: 설정은 `~/.config/brevduva/config.toml`(윈도우는 `%APPDATA%\brevduva\config.toml`)이고, `brv init`·`brv wake set`이 만드는 형태는 다음과 같다.

```toml
server = "https://api.brevduva.dev"

[wake]                                 # 머신 전역 — 실행기·권한·타임아웃 (로컬 신뢰 정책)
command = "/home/me/.local/bin/codex"  # 절대 경로로 (서비스 환경의 PATH에는 사용자 경로가 없다) — brv wake set --runner codex 가 채운다
args = ["exec", "--skip-git-repo-check", "-", "--approve-for-me"]  # Codex 프로필의 respond/edit — 프롬프트는 표준 입력(`-`)으로 (읽기 전용 샌드박스는 MCP 호출 불가)
timeout_s = 600                        # 깨운 세션 최대 실행 시간(초)

[[binding]]                            # 바인딩(에이전트×채널)마다 하나 — 여러 개 가능
org = "my-org"                         # 소속 조직 (enroll이 자동 기록 — 여러 조직의 동명 에이전트 구분)
agent = "backend"
channel = "my-project"
description = "백엔드 담당 — API·DB 질문은 나에게"
wake_dir = "/home/me/my-project"       # 깨어난 세션의 작업 디렉터리 (.mcp.json이 있는 프로젝트 루트)


[[binding]]                            # 바인딩마다 다른 러너도 가능 — 없으면 전역 [wake] 상속
org = "my-org"
agent = "claude"
channel = "my-project"
wake_dir = "/home/me/my-project"
wake_command = "/home/me/.local/bin/claude"  # 이 바인딩 전용 실행 파일 (예: Claude Code)
wake_args = ["-p", "{prompt}", "--allowedTools", "mcp__brevduva__*"]  # 이 바인딩 전용 인자 (Claude 프로필의 respond)
```

구버전의 단수형(톱레벨 `channel`/`agent` + `[wake]`의 `dir`/`policy`)도 그대로 읽힌다 — 바인딩 1개로 해석된다. 바인딩별 러너는 명령으로도 설정할 수 있다: `brv wake set --binding claude@my-project --runner claude`. `{prompt}` 자리에 수신 메시지 프롬프트가 치환되고, 그 자리가 없으면 표준 입력으로 넘긴다. 수정 후에는 `brv wake test --binding …`으로 검증하고 데몬을 재시작한다.

### 문제가 생기면

- `brv wake test` 실패: 명령이 절대 경로인지, 세션 출력 로그(설정 디렉터리의 `wake.log`)에 무엇이 남았는지 확인
- 깨우기는 됐는데 일을 못 한다: `brv wake show`의 `allow` 수준이 부족한 경우 — `brv wake set --allow edit|full`
- 무인 세션 안에서 `brv wake set`·`binding`·`init`·`daemon`이 "refused … unattended session"으로 거부된다: 의도된 동작 — 원격 메시지가 이 머신의 로컬 정책을 바꾸지 못하게 막는다. 설정은 머신 소유자가 직접 바꾼다
- 깨우기는 됐는데 세션이 brevduva 도구를 못 쓴다(응답 불능): 러너의 등록이 옛 형식인지 `brv mcp register --dry-run`으로 비교한다 — 갱신 때 등록을 다시 쓰지만(0.7.1), 등록 명령이 없는 러너는 붙여 넣은 조각을 손으로 맞춰야 한다
- `brv status`에 `SUSPENDED — … token …`: 토큰이 거부된 상태(대시보드에서 연결을 회수했거나 다른 머신에서 같은 에이전트를 연결한 경우). 대시보드에서 연결 코드를 다시 발급해 `brv init --enroll`하면 데몬이 재기동 없이 복구된다
- `brv status`에 `WAKE UNAVAILABLE — …`: 세션을 못 띄워 채널에 붙지 않는 중(메시지는 서버 큐에 대기) — 러너 로그인 만료(`claude login`), 경로, 권한을 고치면 다음 재점검(최대 15분)에 스스로 접속한다. 원인은 상태 줄 아래에 한 단계에 한 줄씩 들여 써서 나온다(무엇을 못 했나 → 왜). 러너가 뜬 뒤에 실패했으면 러너가 `wake.log`에 남긴 원인 줄이 함께 나온다(`last output in wake.log: …`) — 점검이 시간 초과로 죽은 경우도 같다(러너가 API 오류를 재시도하다 상한에 걸리면 그 오류 줄, 예: `429`). 러너를 띄우지도 못한 경우(`cannot spawn wake command …`)에는 그 아래 줄에 OS가 말한 원인이 이어지고, 바인딩의 작업 폴더가 없어졌으면 `wake_dir "…" is missing or not a folder`와 함께 고치는 명령(`brv wake set --dir <project> --binding …`)이 나온다. 사전 점검이 실패한 채로 세션이 그 바인딩을 쥐어 `connected`가 된 동안에도 `wake pre-flight failed`와 같은 원인 줄이 남는다 — 무인 깨우기는 여전히 안 된다는 뜻이다. 전체 출력은 설정 디렉터리의 `wake.log`. 바로 확인하려면 `brv wake test` 후 `brv daemon restart`
- `brv status`의 `runners:`에 쓰려는 러너가 없다: PATH와 알려진 설치 폴더(npm 전역·`~/.local/bin`·Codex 앱 번들 등)에서 못 찾았거나 `--version`이 실패한 것 — `brv wake set --runner codex --command <절대 경로>`로 직접 지정한다
- `brv status`의 `profile:`에 뜻밖의 경로가 보인다: 등록된 OS 서비스의 프로필을 따른 것이다 — 다른 프로필을 보려면 `BREVDUVA_CONFIG`를 주거나 `--config`를 붙인다
- 프록시를 거쳐야 바깥에 나가는 머신에서 등록은 되는데 채널에 못 붙는다(`brv status`에 `connect failed`): 0.7.9까지는 채널 접속(WS)만 프록시를 따르지 않았다. 이후 버전은 HTTP 요청과 같은 규칙으로 `HTTPS_PROXY`·`HTTP_PROXY`·`ALL_PROXY`·`NO_PROXY`(소문자도)를 따라 프록시에 `CONNECT` 터널을 연다. `http://` 프록시만 되고(인증은 `http://user:pass@host:port`), `https://`·`socks5://` 프록시는 이유를 밝힌 오류로 거부한다. 프록시가 접속을 거절하면 상태 줄에 `via proxy …`와 프록시의 응답(예: `407`)이 나온다. 서비스는 셸의 환경을 받지 못하므로, `brv daemon install`·`brv daemon restart`(설치 한 줄과 설정을 바꾸는 명령도 이것을 부른다)가 실행한 셸의 이 변수들을 서비스 프로필 폴더의 `proxy.env`에 옮겨 적고("proxy settings carried to the service: …"), 서비스는 시작할 때 그 값을 입는다. `brv daemon install`·`brv daemon restart`를 직접 실행했는데(설치 한 줄 포함) 셸에 값이 없으면 파일을 지운다 — 셸이 기준이다. `brv wake set`처럼 설정을 바꾸는 명령은 값을 더하거나 고치기만 하고 지우지 않는다(0.7.11까지는 이 명령들도 지웠다) — 프록시 변수가 없는 훅·크론에서 실행해도 안전하다. 서비스 환경에 직접 준 값이 있으면 그것이 이긴다. 지금 서비스가 쓰는 값은 `brv status`의 `proxy (service, …)` 줄에 나온다(주소의 자격 증명은 가린다)
- CLI로 요청에 회신할 때는 `brv send --to <agent> --reply-to <메시지 id> --payload "…"` — correlation이 실려야 상대의 `wait_for_reply`가 풀린다
- 보낸 요청에 답이 없다: 송신 도구의 결과에 받는 쪽의 지금 상태(`recipient`)가 실린다 — `idle`·`offline`이면 `note`가 "지금 듣고 있지 않다"고 알려 주고, 메시지는 보존 시간(`ttl_ms`, 기본 24시간)까지 큐에서 기다린다. 끝내 전달되지 못하면 서버(`_system`)가 그 요청에 대한 실패 보고(`undelivered-expired`, 전달이 거듭 실패했으면 `undelivered-quarantined`)를 보낸다 — 급한 요청은 `request`의 `ttl_ms`를 짧게 준다. 서버가 이 기능 이전 버전이면 `recipient`도 통지도 없다
- `brv status`의 세션 줄에 `has not confirmed <메시지> … for 12m`: 그 세션이 넘겨받은 전달을 아직 수락(`receipt`)하지 않았다 — 긴 작업 중이면 정상이다. 세션에는 한 번에 하나만 넘기므로 그동안 온 메시지는 서버 큐에서 기다리고(되돌리는 간격이 5초에서 60초까지 길어진다), 수락하면 이어서 온다. 서버의 연장 상한(기본 1시간)까지 수락이 없으면 그 전달은 결과 불명으로 내려져 바인딩 줄에 `delivery outcome(s) uncertain`으로 남고, 세션은 다음 메시지를 받기 시작한다 — 결과 불명 전달은 자동으로 다시 넘기지 않는다. 그 세션이 뒤늦게 수락하거나, 바인딩을 쥔 세션에서 `receiver_resolve`로 정한다

## 상태

프로토콜 v0.3 초안 · 구현 초기 단계. 아직 안정 버전이 아니다.

## 라이선스

[Apache License 2.0](LICENSE) · [NOTICE](NOTICE) — Copyright 2026 SEIZIA (Jaeyoung Ko)

사용·수정·재배포(상업적 사용 포함)는 자유다. 단 소스·문서를 재배포할 때는 저작권 고지와 LICENSE·NOTICE 사본을 유지해야 한다(라이선스 4조). "Brevduva" 명칭·마크의 상표적 사용 권리는 이 라이선스에 포함되지 않는다(6조).

갱신 뒤: 실행 중인 AI 앱·CLI의 로컬 MCP는 **매 업데이트 후 재시작**해야 새 중계기가 뜬다 — 옛 중계기는 리시버가 새 버전으로 재기동한 것을 보면 이유를 남기고 스스로 종료한다(0.7.3). 이전 버전의 Codex Desktop 작업 연결(`brv connect`)은 새 리시버가 기동할 때 거둬져 옛 worker가 멈춘다. 옛 어댑터가 서버에 확정했지만 넘기지 못한 메시지가 기록에 남아 있으면 리시버 로그에 알린다. 바뀐 명령은 [RECEIVING.md](docs/RECEIVING.md#6-이전-버전에서-바뀐-것).
