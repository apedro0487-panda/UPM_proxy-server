$ErrorActionPreference = "Stop"
$dest = Join-Path $PSScriptRoot "..\src-tauri\resources\engine"
New-Item -ItemType Directory -Force -Path $dest | Out-Null
Write-Host "공식 sing-box Windows x64 릴리스에서 sing-box.exe를 내려받아"
Write-Host "$dest\sing-box.exe 에 배치하세요."
Write-Host "다운로드한 릴리스의 체크섬을 공식 배포 정보와 대조한 뒤 사용하세요."
Write-Host "자동 다운로드/설치 및 드라이버 설치는 아직 수행하지 않습니다."
