# UPM 작업 기록 - 프로토콜/듀얼스택 1차 통합

## 반영
- SOCKS outbound에 SOCKS5 version 명시.
- SOCKS5 모드에서는 UDP 차단 규칙을 넣지 않음. sing-box SOCKS outbound의 기본 TCP/UDP 기능을 사용.
- HTTP CONNECT 모드에서는 UDP reject/drop 유지하여 UDP 직접 누출 방지.
- IPv6 전체 reject 규칙 제거. TUN 듀얼스택 주소는 유지.
- DNS 전략을 ipv4_only가 아닌 prefer_ipv4로 변경하여 IPv4 우선 + IPv6 fallback 유지.
- 프록시 서버 주소에 IPv4/IPv6 literal 외에 hostname도 입력할 수 있도록 IP 전용 검증 제거. IP literal인 경우만 해당 서버 IP를 route_exclude_address에 추가.
- UI에서 선택된 프로토콜의 전송 특성을 표시하고 기본 프로필을 SOCKS5로 변경.

## 검증
- 포함된 sing-box 1.14.7 JSON schema를 이용해 SOCKS5/HTTP 양쪽 대표 설정 JSON을 정적 검증: 통과.
- 이 실행 환경에는 Windows Rust toolchain/cargo/Wine이 없어 Windows 빌드 및 sing-box.exe 실행 검증은 수행하지 못함.
- 실제 SOCKS5 UDP ASSOCIATE/UDP relay, IPv6 egress, DNS leak, TUN route 복구는 사용자 Windows 환경에서 실측 필요.

## 아직 완제품으로 인증할 수 없는 부분
- Windows 관리자 권한 상승 및 서비스 기반 TUN lifecycle.
- 앱/OS 비정상 종료 시 네트워크 경로/DNS 원상복구.
- Kill Switch, 연결 health-check, 외부 IP 확인.
- SOCKS5 UDP 및 IPv6 실제 upstream 지원 여부 검증.
- 프록시 서버 hostname의 bootstrap DNS 및 DNS detour 루프 여부 실기기 검증.
- 자격 증명 보호 저장소(DPAPI/Windows Credential Manager).

기존 백업 파일과 기존 프로젝트 파일 구조는 보존했습니다. DB/환경변수/다른 프로젝트는 관련이 없어 변경하지 않았습니다.
