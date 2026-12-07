# UPM lifecycle and TUN recovery update

## Changed files
- `src-tauri/src/lib.rs`: managed child process, Windows Job Object kill-on-close, exact TUN route/address cleanup, orphan process recovery command, improved Disconnect and Exit handling.
- `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock`: Windows API dependency for Job Objects.
- `src/services/proxyService.ts`: recovery command binding.
- `src/App.tsx`: Recover orphan control and user feedback.
- `README.md`: lifecycle behavior and verification checklist.

## Safety boundaries
Recovery only targets the exact bundled sing-box executable path and `run -c stdin` process command line when its parent PID no longer exists. TUN cleanup only removes routes through the UPM TUN gateway addresses and the exact UPM TUN interface IP addresses. It does not reset DNS or modify Ethernet/Radmin adapters.

## Validation status
This archive was prepared from the previously supplied UPM protocol-update project. This environment did not have Rust/Cargo available, and `npm ci` did not complete within the available execution window. Therefore Windows `cargo check`, frontend build, and live TUN cleanup tests remain required; this package must not be described as Windows-build-certified until those tests pass.
