param(
    [string]$Version = ""
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Definition
Set-Location -LiteralPath $root

if ($Version -ne "") {
    if ($Version -notmatch '^[0-9]+(\.[0-9]+){1,3}$') {
        throw "Invalid -Version '$Version' (expected e.g. 1.0.2)"
    }
    Write-Host "=== Syncing Launcher Version -> v$Version ===" -ForegroundColor Yellow
    foreach ($relFile in @('Cargo.toml', 'src-tauri\tauri.conf.json', 'package.json')) {
        $fp = Join-Path $root $relFile
        $raw = [System.IO.File]::ReadAllText($fp)
        if ($relFile -eq 'Cargo.toml') {
            $raw = [regex]::Replace($raw, '(?m)^version\s*=\s*"[^"]+"', "version = `"$Version`"")
        } else {
            $raw = [regex]::Replace($raw, '"version"\s*:\s*"[^"]+"', "`"version`": `"$Version`"", 1)
        }
        [System.IO.File]::WriteAllText($fp, $raw, (New-Object System.Text.UTF8Encoding($false)))
    }
}

Write-Host '=== [1/4] Building Universal Mod Chain-Loader (gta6repo-loader -> winmm.dll) ===' -ForegroundColor Cyan
cargo build --release -p gta6repo-loader --target-dir target\loader-build
if ($LASTEXITCODE -ne 0) { throw 'gta6repo-loader release build failed' }
New-Item -ItemType Directory -Force (Join-Path $root 'target') | Out-Null
Copy-Item -LiteralPath (Join-Path $root 'target\loader-build\release\gta6repo_loader.dll') `
          -Destination (Join-Path $root 'target\embedded_winmm_loader.dll') -Force

Write-Host '=== [2/4] Typechecking & Building React + Tailwind Storefront UI (dist-ui) ===' -ForegroundColor Cyan
npm run build
if ($LASTEXITCODE -ne 0) { throw 'Frontend npm run build failed' }

Write-Host '=== [3/4] Building Single-File Portable GTA6Repo-Launcher.exe ===' -ForegroundColor Cyan
$env:TAURI_CONFIG = '{"build":{"frontendDist":"../dist-ui"}}'
cargo build --release -p gta6repo-launcher --features tauri/custom-protocol
if ($LASTEXITCODE -ne 0) { throw 'gta6repo-launcher release build failed' }

$srcExe = Join-Path $root 'target\release\gta6repo-launcher.exe'
$distDir = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $distDir | Out-Null
$outExe = Join-Path $distDir 'GTA6Repo-Launcher.exe'
Copy-Item -LiteralPath $srcExe -Destination $outExe -Force

$hash = (Get-FileHash -LiteralPath $outExe -Algorithm SHA256).Hash.ToLowerInvariant()
$sizeMb = [Math]::Round((Get-Item -LiteralPath $outExe).Length / 1MB, 2)
Write-Host "=== [4/4] Done! ===" -ForegroundColor Green
Write-Host "Portable EXE : $outExe ($sizeMb MB)"
Write-Host "SHA-256      : $hash"
