# Universal Proxy Manager

Windows 10/11용 Tauri 2 + React + Rust 데스크톱 프록시 관리 프로그램의 초기 소스 프로젝트입니다.

## 현재 포함된 기능
- 대시보드 UI
- SOCKS5 / HTTP CONNECT 서버 입력 폼 (프로토콜별 UDP 라우팅 정책)
- sing-box 실행 파일 존재 및 버전 확인 명령
- sing-box 설정 JSON 생성
- 엔진 프로세스 시작/중지 인터페이스
- 엔진 프로세스 상태 확인
- 인증정보는 sing-box 설정 JSON을 표준 입력(stdin)으로 전달하며 별도 임시 설정 파일은 생성하지 않음

## 중요: 현재 단계의 제한
이 패키지는 통합 개선 작업본입니다. Windows 실기기 검증 및 서명된 배포 전에는 완제품으로 간주하면 안 됩니다.
- `sing-box.exe` 1.14.7은 `src-tauri/resources/engine/`에 포함되어 있습니다. 배포 시 공식 릴리스 체크섬을 별도로 확인해야 합니다.
- Wintun 드라이버/DLL 배포 및 설치가 자동화되어 있지 않습니다.
- TUN 연결에는 관리자 권한과 Windows 라우팅 변경이 필요합니다. 현재 앱은 관리자 권한 상승 및 서비스 기반 네트워크 제어를 구현하지 않았습니다.
- 프로세스 종료만으로 모든 Windows 네트워크 경로가 정상 복구된다고 보장할 수 없습니다.
- 임시 설정 파일의 Windows ACL 제한 및 비정상 종료 후 정리 기능이 아직 구현되지 않았으므로 실제 계정 비밀번호를 입력하지 마세요.
- Kill Switch는 아직 구현/검증되지 않았습니다. 현재 UI에도 미완성 상태로 표시됩니다.
- SOCKS5 outbound는 sing-box 기본 TCP/UDP 지원을 사용하도록 구성합니다. 실제 UDP/QUIC 성공 여부는 프록시 사업자의 SOCKS5 UDP ASSOCIATE 및 UDP relay 지원 여부에 따라 달라집니다. HTTP CONNECT outbound는 일반 UDP relay를 제공하지 않으므로 HTTP 모드에서 UDP를 reject/drop하여 직접 연결 누출을 방지합니다.
- DNS-over-HTTPS 서버는 `detour: proxy`로 프록시 outbound를 사용하도록 설정했습니다. 실제 DNS 누출 여부는 Windows 실기기에서 패킷 캡처로 검증해야 합니다.
- `26.0.0.0/8`의 광범위한 TUN 예외 경로를 제거했습니다. 기존 예외는 목적지 트래픽을 TUN 밖으로 보낼 수 있어 제거했습니다.
- IPv6 목적지 연결은 프록시 제공업체의 IPv6 egress 지원에 좌우됩니다. IPv6를 일괄 차단하지 않고 IPv4 우선 DNS 전략(`prefer_ipv4`)으로 듀얼 스택 연결을 유지합니다.
- 현재 연결 성공 메시지는 프로세스 시작 요청을 뜻하며 외부 IP가 바뀌었다는 보증이 아닙니다.

따라서 이 빌드를 중요한 네트워크 환경에서 글로벌 라우팅 용도로 사용하지 마세요. 현재 단계에서는 실제 프록시 자격 증명도 입력하지 마세요.

## 개발 환경
- Node.js LTS
- Rust stable MSVC toolchain
- Microsoft C++ Build Tools (Desktop development with C++)
- Microsoft Edge WebView2 Runtime
- Windows 10/11 x64

공식 Tauri Windows prerequisites:
https://v2.tauri.app/start/prerequisites/

## 실행
```powershell
npm install
npm run tauri dev
```

## 빌드
```powershell
npm run tauri build
```

NSIS 설치 프로그램은 `src-tauri/target/release/bundle/nsis/` 아래에 생성됩니다.

## 엔진 준비
1. 공식 sing-box 릴리스에서 Windows x64 실행 파일을 받습니다.
2. 체크섬을 공식 릴리스 정보와 대조합니다.
3. 파일명을 `sing-box.exe`로 하여 `src-tauri/resources/engine/`에 배치합니다.
4. 개발 모드에서 `Check engine`으로 버전을 확인합니다.

공식 프로젝트:
- sing-box: https://github.com/SagerNet/sing-box
- sing-box TUN docs: https://sing-box.sagernet.org/configuration/inbound/tun/
- Wintun: https://www.wintun.net/

## Windows 실기기에서 반드시 완료할 검증
1. 관리자 권한 및 Wintun 드라이버 설치·서명·복구 테스트
2. UPM 비정상 종료/강제 종료 후 Windows 라우팅 및 DNS 원상복구 테스트
3. DNS 및 IPv6 누출 패킷 캡처 테스트
4. HTTP CONNECT 업체의 IPv6 목적지 지원 여부 확인
5. Gemini/ChatGPT/Chrome 로그인·WebSocket·백그라운드 API 테스트
6. UDP/QUIC 미지원 앱에서 TCP fallback이 실제로 발생하는지 확인

## 다음 개발 필수 항목
1. Windows 관리자 권한/서비스 경계 설계
2. Wintun 설치·버전·서명 검증
3. 라우트/DNS 변경 전 상태 백업 및 예외 복구
4. 안전한 프로세스 감독과 비정상 종료 복구
5. Windows Credential Manager 또는 DPAPI 기반 자격 증명 저장
6. Kill Switch와 IPv6/DNS 누출 테스트
7. 외부 IP 및 DNS 경로 검증을 통과한 경우에만 Connected 표시
8. Windows 10/11 실제 기기 테스트 후 서명된 설치 프로그램 배포


## Engine process lifecycle and recovery (Windows)

- UPM assigns the managed `sing-box.exe` process to a Windows Job Object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`. This prevents the managed engine from surviving after the UPM process exits or crashes.
- Normal Disconnect and normal application Exit terminate the managed engine, then remove only UPM's known `tun0` routes (next hops `172.20.0.2` / `fdfe:dcba:9876:1::2`) and the exact TUN addresses (`172.20.0.1/30`, `fdfe:dcba:9876:1::1/126`). Other adapters, Radmin VPN, and DNS server settings are not reset.
- `Recover orphan` only targets this installation's exact `sing-box.exe` path with the `run -c stdin` command line whose parent process no longer exists. It does not terminate a process with a live parent.
- If Windows terminates UPM abnormally, the Job Object kills sing-box. On the next UPM launch, use **Recover orphan** to clean up the narrowly-scoped TUN routes/addresses left behind by an abrupt termination.
- The recovery routine intentionally does not reset DNS settings because doing so could overwrite a user's pre-existing static DNS configuration. Check DNS manually after recovery if the previous engine session changed adapter DNS.

### Important verification

Build and runtime validation must be performed on Windows with the packaged sing-box engine. Verify Connect, Disconnect, normal window close, forced UPM process termination, relaunch + Recover orphan, and confirm that unrelated Ethernet / Radmin VPN routes and DNS settings remain unchanged. A successful process start alone does not certify proxy authentication, UDP relay, DNS leak protection, or IPv6 egress.
