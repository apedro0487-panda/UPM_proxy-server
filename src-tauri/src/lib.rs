use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Mutex,
};
use tauri::{Manager, State};

struct EngineState(Mutex<Option<ManagedEngine>>);

struct ManagedEngine {
    child: Child,
    #[cfg(windows)]
    job: WindowsJob,
}

#[cfg(windows)]
struct WindowsJob(windows_sys::Win32::Foundation::HANDLE);

// SAFETY: the HANDLE is uniquely owned by WindowsJob, is only operated on while
// ManagedEngine is protected by EngineState's Mutex, and is closed exactly once in Drop.
#[cfg(windows)]
unsafe impl Send for WindowsJob {}

#[cfg(windows)]
impl Drop for WindowsJob {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn create_kill_on_close_job() -> Result<WindowsJob, String> {
    use windows_sys::Win32::System::JobObjects::{
        CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if handle.is_null() {
        return Err("Windows Job Object 생성에 실패했습니다.".into());
    }
    let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let ok = unsafe {
        SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            &limits as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    };
    if ok == 0 {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(handle);
        }
        return Err("Windows Job Object 종료 정책 설정에 실패했습니다.".into());
    }
    Ok(WindowsJob(handle))
}

#[cfg(windows)]
fn assign_child_to_job(job: &WindowsJob, child: &Child) -> Result<(), String> {
    use std::os::windows::io::AsRawHandle;
    let process = child.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
    let ok =
        unsafe { windows_sys::Win32::System::JobObjects::AssignProcessToJobObject(job.0, process) };
    if ok == 0 {
        Err("sing-box를 Windows Job Object에 등록하지 못했습니다.".into())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn assign_child_to_job(_job: &(), _child: &Child) -> Result<(), String> {
    Ok(())
}

/// Windows에서는 소유권을 검증할 수 있을 때까지 TUN 네트워크 정리를 보류합니다.
/// 기존 어댑터, 라우트, DNS 및 Radmin VPN 설정은 변경하지 않습니다.
fn cleanup_managed_tun(app: &tauri::AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = app;
        Err(
            "TUN 정리를 보류했습니다. 인터페이스 및 라우트 소유권을 안전하게 확인하는 기능이 아직 구현되지 않았습니다. 네트워크 설정은 변경하지 않았습니다.".into()
        )
    }

    #[cfg(not(windows))]
    {
        let _ = app;
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProxyProfile {
    name: String,
    protocol: String,
    server: String,
    port: u16,
    username: Option<String>,
    password: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineStatus {
    running: bool,
    message: String,
}

fn hide_console_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        const CREATE_NO_WINDOW: u32 = 0x08000000;

        command.creation_flags(CREATE_NO_WINDOW);
    }
}

fn prepare_engine_logs() -> Result<(File, File, PathBuf), String> {
    let local_app_data =
        std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA 환경 변수를 찾을 수 없습니다.")?;

    let log_dir = PathBuf::from(local_app_data)
        .join("Universal Proxy Manager")
        .join("logs");

    fs::create_dir_all(&log_dir).map_err(|e| format!("로그 폴더 생성 실패: {e}"))?;

    let log_path = log_dir.join("sing-box.log");
    let backup_path = log_dir.join("sing-box.log.1");

    const MAX_LOG_SIZE: u64 = 2 * 1024 * 1024;

    if let Ok(metadata) = fs::metadata(&log_path) {
        if metadata.len() >= MAX_LOG_SIZE {
            if backup_path.exists() {
                fs::remove_file(&backup_path).map_err(|e| format!("이전 로그 삭제 실패: {e}"))?;
            }

            fs::rename(&log_path, &backup_path).map_err(|e| format!("로그 순환 실패: {e}"))?;
        }
    }

    let stdout_log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|e| format!("로그 파일 열기 실패: {e}"))?;

    let stderr_log = stdout_log
        .try_clone()
        .map_err(|e| format!("로그 파일 복제 실패: {e}"))?;

    Ok((stdout_log, stderr_log, log_path))
}

fn engine_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let resource = app.path().resource_dir().map_err(|e| e.to_string())?;
    let bundled = resource.join("engine").join("sing-box.exe");
    if bundled.exists() {
        return Ok(bundled);
    }

    // Development fallback: <project>/src-tauri/resources/engine/sing-box.exe
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("engine")
        .join("sing-box.exe");
    if dev.exists() {
        return Ok(dev);
    }
    Err("sing-box.exe가 없습니다. README의 엔진 준비 절차를 확인하세요.".into())
}

/// Counts only this application's sing-box binary running with the UPM stdin command.
fn engine_process_count(binary: &std::path::Path) -> Result<usize, String> {
    #[cfg(windows)]
    {
        let target = binary.to_string_lossy().replace("'", "''");
        let script = format!(
            r#"$ErrorActionPreference='Stop'
$target = '{target}'
$engineProcesses = @(Get-CimInstance Win32_Process | Where-Object {{
    $_.ExecutablePath -and $_.ExecutablePath -ieq $target -and
    $_.CommandLine -match 'sing-box\.exe.*run\s+-c\s+stdin'
}})
Write-Output $engineProcesses.Count
"#
        );
        let mut command = Command::new("powershell.exe");
        hide_console_window(&mut command);
        let output = command
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("기존 sing-box 프로세스 확인 실패: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "기존 sing-box 프로세스 확인 실패: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<usize>()
            .map_err(|e| format!("sing-box 프로세스 확인 결과 해석 실패: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = binary;
        Ok(0)
    }
}

fn build_config(p: &ProxyProfile) -> Result<serde_json::Value, String> {
    if p.server.trim().is_empty() {
        return Err("서버 주소를 입력하세요.".into());
    }
    if p.port == 0 {
        return Err("포트는 1~65535 범위여야 합니다.".into());
    }

    // IP literal인 경우에만 프록시 서버 주소를 TUN 경로 제외 대상으로 등록합니다.
    // 도메인 이름은 sing-box의 outbound DNS 해석을 사용하며, IP CIDR로 변환하지 않습니다.
    let server_cidr = p
        .server
        .trim()
        .parse::<std::net::IpAddr>()
        .ok()
        .map(|ip| match ip {
            std::net::IpAddr::V4(_) => format!("{}/32", ip),
            std::net::IpAddr::V6(_) => format!("{}/128", ip),
        });

    let protocol = p.protocol.to_lowercase();
    if protocol != "socks" && protocol != "http" {
        return Err("지원하지 않는 프로토콜입니다. SOCKS5 또는 HTTP를 선택하세요.".into());
    }

    let mut outbound = serde_json::json!({
        "type": if protocol == "socks" { "socks" } else { "http" },
        "tag": "proxy",
        "server": p.server.trim(),
        "server_port": p.port
    });
    if protocol == "socks" {
        outbound["version"] = serde_json::Value::String("5".into());
        // sing-box SOCKS5 outbound는 기본적으로 TCP와 UDP를 모두 활성화합니다.
    }
    if let Some(u) = p.username.as_ref().filter(|v| !v.is_empty()) {
        outbound["username"] = serde_json::Value::String(u.clone());
    }
    if let Some(pass) = p.password.as_ref().filter(|v| !v.is_empty()) {
        outbound["password"] = serde_json::Value::String(pass.clone());
    }

    let mut config = serde_json::json!({
                "log": { "level": "warn", "timestamp": true },
                "dns": {
                    "servers": [{ "type": "https", "tag": "remote-dns", "server": "1.1.1.1", "detour": "proxy" }],
                    "final": "remote-dns",
                    "strategy": "prefer_ipv4"
                },
                "inbounds": [{
                    "type": "tun",
                    "tag": "tun-in",
                    "address": ["172.20.0.1/30", "fdfe:dcba:9876:1::1/126"],
        "auto_route": true,
        "strict_route": true,
        "route_exclude_address": [
            "192.168.0.0/24"
        ]
                }],
                "outbounds": [
                    outbound,
                    { "type": "direct", "tag": "direct" },
                    { "type": "block", "tag": "block" }
                ],
                "route": {
       "rules": if protocol == "http" {
            // HTTP CONNECT outbound는 UDP relay를 제공하지 않으므로 UDP를 명시적으로 거부합니다.
            // SOCKS5에서는 이 규칙을 적용하지 않아 UDP/QUIC를 프록시로 전달합니다.
            vec![serde_json::json!({
                "network": "udp",
                "action": "reject",
                "method": "drop"
            })]
        } else {
            vec![]
        },
        "auto_detect_interface": true,
        "final": "proxy"
    }
            });
    if let Some(cidr) = server_cidr {
        config["inbounds"][0]["route_exclude_address"]
            .as_array_mut()
            .expect("route_exclude_address must be an array")
            .push(serde_json::Value::String(cidr));
    }
    Ok(config)
}

#[tauri::command]
async fn test_engine(app: tauri::AppHandle) -> Result<String, String> {
    let path = engine_path(&app)?;

    let mut command = Command::new(path);
    hide_console_window(&mut command);

    let output = command
        .arg("version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("엔진 실행 실패: {e}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[tauri::command]
async fn validate_proxy_config(
    app: tauri::AppHandle,
    profile: ProxyProfile,
) -> Result<String, String> {
    let config = build_config(&profile)?;
    let serialized = serde_json::to_vec(&config).map_err(|e| e.to_string())?;

    let binary = engine_path(&app)?;

    let mut command = Command::new(binary);
    hide_console_window(&mut command);

    let mut check = command
        .arg("check")
        .arg("-c")
        .arg("stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("설정 검증 실행 실패: {e}"))?;

    let write_result = match check.stdin.take() {
        Some(mut stdin) => stdin.write_all(&serialized),
        None => Err(std::io::Error::other(
            "설정 검증 입력 스트림을 열 수 없습니다.",
        )),
    };

    if let Err(error) = write_result {
        let _ = check.kill();
        let _ = check.wait();
        return Err(format!("설정 전달 실패: {error}"));
    }

    let output = check
        .wait_with_output()
        .map_err(|e| format!("검증 결과 확인 실패: {e}"))?;

    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(format!("sing-box 설정 검증 실패: {error}"));
    }

    Ok("sing-box 설정 검증 성공. TUN은 실행되지 않았습니다.".into())
}

#[tauri::command]
async fn connect_proxy(
    app: tauri::AppHandle,
    state: State<'_, EngineState>,
    profile: ProxyProfile,
) -> Result<String, String> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| "엔진 상태 잠금 오류".to_string())?;

    if guard.is_some() {
        return Err("프록시 엔진이 이미 실행 중입니다.".into());
    }

    let binary = engine_path(&app)?;
    let existing = engine_process_count(&binary)?;
    if existing > 0 {
        return Err(format!(
            "동일한 UPM sing-box 프로세스 {existing}개가 이미 실행 중입니다. 기존 프로세스를 먼저 안전하게 확인하고 복구하세요."
        ));
    }

    let config = build_config(&profile)?;
    let serialized = serde_json::to_vec(&config).map_err(|e| e.to_string())?;
    // 실제 실행 전에 sing-box 설정 검증
    let mut check_command = Command::new(&binary);
    hide_console_window(&mut check_command);

    let mut check = check_command
        .arg("check")
        .arg("-c")
        .arg("stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("설정 검증 프로세스 실행 실패: {e}"))?;
    let check_result = match check.stdin.take() {
        Some(mut stdin) => stdin.write_all(&serialized),
        None => Err(std::io::Error::other(
            "설정 검증 입력 스트림을 열 수 없습니다.",
        )),
    };

    if let Err(error) = check_result {
        let _ = check.kill();
        let _ = check.wait();
        return Err(format!("설정 검증 데이터 전달 실패: {error}"));
    }

    let check_output = check
        .wait_with_output()
        .map_err(|e| format!("설정 검증 결과 확인 실패: {e}"))?;

    if !check_output.status.success() {
        let error = String::from_utf8_lossy(&check_output.stderr);
        return Err(format!("sing-box 설정 검증 실패: {error}"));
    }

    println!("sing-box 설정 검증 성공");

    let (stdout_log, stderr_log, log_path) = prepare_engine_logs()?;

    println!("sing-box 로그 파일: {}", log_path.display());

    let mut run_command = Command::new(binary);
    hide_console_window(&mut run_command);

    #[cfg(windows)]
    let job = create_kill_on_close_job()?;

    let mut child = run_command
        .arg("run")
        .arg("-c")
        .arg("stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::from(stdout_log))
        .stderr(Stdio::from(stderr_log))
        .spawn()
        .map_err(|e| format!("sing-box 시작 실패: {e}"))?;

    #[cfg(windows)]
    if let Err(error) = assign_child_to_job(&job, &child) {
        let mut child = child;
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }

    let write_result = match child.stdin.take() {
        Some(mut stdin) => stdin.write_all(&serialized),
        None => Err(std::io::Error::other(
            "sing-box 설정 입력 스트림을 열 수 없습니다.",
        )),
    };

    if let Err(error) = write_result {
        let _ = child.kill();
        let _ = child.wait();
        let cleanup = cleanup_managed_tun(&app);
        return Err(match cleanup {
            Ok(()) => format!("엔진 설정 전달 실패: {error}"),
            Err(cleanup_error) => format!("엔진 설정 전달 실패: {error}. TUN 정리는 안전을 위해 보류했습니다: {cleanup_error}"),
        });
    }

    // 최대 1초 동안 프로세스의 초기 종료 여부 확인
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_millis(100));

        match child.try_wait() {
            Ok(Some(status)) => {
                let cleanup = cleanup_managed_tun(&app);
                return Err(match cleanup {
                    Ok(()) => format!("sing-box가 시작 직후 종료되었습니다. 종료 상태: {status}. TUN 정리를 완료했습니다."),
                    Err(cleanup_error) => format!("sing-box가 시작 직후 종료되었습니다. 종료 상태: {status}. TUN 정리는 보류했습니다: {cleanup_error}"),
                });
            }
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                let cleanup = cleanup_managed_tun(&app);
                return Err(match cleanup {
                    Ok(()) => format!("엔진 상태 확인 실패: {error}"),
                    Err(cleanup_error) => format!(
                        "엔진 상태 확인 실패: {error}. TUN 정리는 보류했습니다: {cleanup_error}"
                    ),
                });
            }
        }
    }

    *guard = Some(ManagedEngine {
        child,
        #[cfg(windows)]
        job,
    });

    Ok(format!(
        "{} sing-box 프로세스 실행 확인 완료. 실제 프록시 연결은 별도 검증이 필요합니다.",
        profile.name
    ))
}

#[tauri::command]
async fn disconnect_proxy(
    app: tauri::AppHandle,
    state: State<'_, EngineState>,
) -> Result<String, String> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| "엔진 상태 잠금 오류".to_string())?;
    let Some(mut engine) = guard.take() else {
        return Ok("앱이 관리하는 실행 중 프록시 엔진이 없습니다. 기존 고아 프로세스는 별도 확인이 필요합니다.".into());
    };

    match engine.child.try_wait() {
        Ok(Some(_)) => {}
        Ok(None) => {
            if let Err(kill_error) = engine.child.kill() {
                match engine.child.try_wait() {
                    Ok(Some(_)) => {}
                    _ => {
                        *guard = Some(engine);
                        return Err(format!("엔진 종료 실패: {kill_error}"));
                    }
                }
            }
            if let Err(error) = engine.child.wait() {
                *guard = Some(engine);
                return Err(format!("엔진 종료 상태 확인 실패: {error}"));
            }
        }
        Err(error) => {
            *guard = Some(engine);
            return Err(format!("엔진 상태 확인 실패: {error}"));
        }
    }

    // 프로세스 종료 후 UPM이 할당한 TUN 주소/게이트웨이 경로만 정리합니다.
    drop(engine);
    cleanup_managed_tun(&app)?;
    Ok("sing-box 종료 완료. UPM이 사용하는 tun0 주소와 터널 게이트웨이 경로를 정리했습니다. 다른 어댑터와 기존 DNS 설정은 변경하지 않았습니다.".into())
}

#[tauri::command]
async fn recover_orphaned_engine(
    app: tauri::AppHandle,
    state: State<'_, EngineState>,
) -> Result<String, String> {
    // Recover 검사 중에는 EngineState 잠금을 유지하여
    // UPM 내부의 다른 엔진 상태 변경과 겹치지 않도록 합니다.
    let guard = state
        .0
        .lock()
        .map_err(|_| "엔진 상태 잠금 오류".to_string())?;

    if guard.is_some() {
        return Err("현재 UPM이 관리하는 sing-box가 실행 중입니다. 먼저 Disconnect 하세요.".into());
    }

    let binary = engine_path(&app)?;
    let escaped = binary.to_string_lossy().replace("'", "''");

    // 이 단계에서는 프로세스를 검색하고 정보만 반환합니다.
    // Stop-Process 및 TUN 정리 명령은 실행하지 않습니다.
    let script = r#"$ErrorActionPreference='Stop'
$target = '__TARGET__'
$all = @(Get-CimInstance Win32_Process)
$matches = @($all | Where-Object {
    $_.ExecutablePath -and
    $_.ExecutablePath -ieq $target -and
    $_.CommandLine -match 'sing-box\.exe.*run\s+-c\s+stdin'
})

if ($matches.Count -eq 0) {
    Write-Output 'NO_MATCH'
    exit 0
}

foreach ($item in $matches) {
    $parentExists = @(
        $all | Where-Object {
            $_.ProcessId -eq $item.ParentProcessId
        }
    ).Count -gt 0

    if ($parentExists) {
        $parentState = 'PARENT_EXISTS'
    } else {
        $parentState = 'PARENT_MISSING'
    }

    Write-Output (
        "PID={0};PARENT_PID={1};PARENT_STATE={2}" -f
        $item.ProcessId,
        $item.ParentProcessId,
        $parentState
    )
}
"#
    .replace("__TARGET__", &escaped);

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("sing-box 프로세스 확인 실패: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "sing-box 프로세스 확인 실패: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let report = String::from_utf8_lossy(&output.stdout).trim().to_string();

    if report == "NO_MATCH" || report.is_empty() {
        return Ok(
            "검사 대상 sing-box 프로세스가 없습니다. 프로세스와 네트워크 설정은 변경하지 않았습니다."
                .into(),
        );
    }

    Ok(format!(
        "sing-box 프로세스 검색 결과입니다. 자동 종료와 TUN 정리는 수행하지 않았습니다.\n{}",
        report
    ))
}
#[tauri::command]
async fn engine_status(
    app: tauri::AppHandle,
    state: State<'_, EngineState>,
) -> Result<EngineStatus, String> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| "엔진 상태 잠금 오류".to_string())?;

    let mut exited_engine = false;
    let running = if let Some(engine) = guard.as_mut() {
        match engine.child.try_wait() {
            Ok(Some(_)) => {
                exited_engine = true;
                false
            }
            Ok(None) => true,
            Err(error) => return Err(format!("sing-box 상태 확인 실패: {error}")),
        }
    } else {
        false
    };

    if exited_engine {
        let engine = guard.take();
        drop(engine); // Close the Job Object before checking/cleaning TUN.
        cleanup_managed_tun(&app)?;
    }
    drop(guard);

    Ok(EngineStatus {
        running,
        message: if running {
            "sing-box 프로세스가 실행 중입니다.".into()
        } else {
            "실행 중인 sing-box 프로세스가 없습니다.".into()
        },
    })
}

pub fn run() {
    let app = tauri::Builder::default()
        .manage(EngineState(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![
            connect_proxy,
            disconnect_proxy,
            engine_status,
            test_engine,
            validate_proxy_config,
            recover_orphaned_engine
        ])
        .build(tauri::generate_context!())
        .expect("Universal Proxy Manager 초기화 실패");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            let state = app_handle.state::<EngineState>();

            match state.0.lock() {
                Ok(mut guard) => {
                    if let Some(mut engine) = guard.take() {
                        match engine.child.kill() {
                            Ok(()) => match engine.child.wait() {
                                Ok(status) => {
                                    println!("App exit: sing-box process finished: {status}");
                                }
                                Err(error) => {
                                    eprintln!("App exit: sing-box wait failed: {error}");
                                }
                            },
                            Err(error) => {
                                eprintln!(
                                    "App exit: sing-box kill failed; relying on Job Object close: {error}"
                                );
                            }
                        }

                        // Closing the Job Object enforces KILL_ON_JOB_CLOSE.
                        drop(engine);

                        // This function independently checks whether the UPM
                        // sing-box process is still running before TUN cleanup.
                        if let Err(error) = cleanup_managed_tun(app_handle) {
                            eprintln!("App exit: TUN cleanup deferred: {error}");
                        } else {
                            println!("App exit: managed TUN cleanup completed.");
                        }
                    } else {
                        eprintln!(
                            "App exit: no managed engine found; TUN cleanup skipped."
                        );
                    }
                }
                Err(error) => {
                    eprintln!("App exit: EngineState mutex lock failed: {error}");
                }
            };
        }
    });
}
