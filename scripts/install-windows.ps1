# 建置並安裝注英 Windows 版到 C:\Program Files\ZhuYing，註冊後加進「中文（台灣）」的鍵盤清單。
# 用法：powershell -ExecutionPolicy Bypass -File scripts\install-windows.ps1
# 需要 Rust（rustup）；複製檔案與註冊時會跳出系統管理員權限確認。
param(
    # 內部用：以系統管理員身分執行時只做複製與註冊
    [string]$Elevated
)
$ErrorActionPreference = 'Stop'

$Root = Split-Path -Parent $PSScriptRoot
$InstallDir = Join-Path $env:ProgramFiles 'ZhuYing'
$Tip = '0404:{F9D7900F-589D-49DF-B100-78863DA5B99D}{F552C72B-F121-4D55-9166-50BE99D37CA1}'

function Copy-Locked($Source, $Target) {
    # 已載入的 DLL 不能覆蓋，但可以改名：舊檔改名後放新的，舊的等 app 關掉後再清
    if (Test-Path $Target) {
        try { Remove-Item $Target -Force } catch {
            Rename-Item $Target ("{0}.{1}.old" -f (Split-Path -Leaf $Target), [DateTime]::Now.Ticks)
        }
    }
    Copy-Item $Source $Target
}

function Register-Dll($Regsvr32, $Dll) {
    # regsvr32 是視窗程式，直接呼叫不會等它結束，也拿不到結束代碼
    $process = Start-Process $Regsvr32 -ArgumentList '/s', "`"$Dll`"" -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "註冊 $Dll 失敗（$($process.ExitCode)）" }
}

if ($Elevated) {
    try {
        New-Item -ItemType Directory -Force $InstallDir | Out-Null
        Get-ChildItem $InstallDir -Filter '*.old' | ForEach-Object { try { Remove-Item $_.FullName -Force } catch {} }
        $build = $Elevated
        Copy-Locked (Join-Path $build 'zhuying.dat') (Join-Path $InstallDir 'zhuying.dat')
        Copy-Locked (Join-Path $build 'zhuying.dll') (Join-Path $InstallDir 'zhuying.dll')
        Register-Dll "$env:SystemRoot\System32\regsvr32.exe" (Join-Path $InstallDir 'zhuying.dll')
        $x86 = Join-Path $build 'zhuying32.dll'
        if (Test-Path $x86) {
            Copy-Locked $x86 (Join-Path $InstallDir 'zhuying32.dll')
            Register-Dll "$env:SystemRoot\SysWOW64\regsvr32.exe" (Join-Path $InstallDir 'zhuying32.dll')
        }
        exit 0
    } catch {
        Write-Host $_ -ForegroundColor Red
        Read-Host '按 Enter 關閉'
        exit 1
    }
}

Push-Location $Root
try {
    $build = Join-Path $Root 'build\windows'
    New-Item -ItemType Directory -Force $build | Out-Null

    Write-Host '建置 64 位元 DLL…'
    cargo build --release -p zhuying-tsf
    if ($LASTEXITCODE -ne 0) { throw '建置失敗' }
    Copy-Item 'target\release\zhuying.dll' (Join-Path $build 'zhuying.dll') -Force

    # 32 位元的 app 需要 32 位元的 DLL；有裝 i686 工具鏈才建
    if ((rustup target list --installed) -contains 'i686-pc-windows-msvc') {
        Write-Host '建置 32 位元 DLL…'
        cargo build --release -p zhuying-tsf --target i686-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw '建置 32 位元失敗' }
        Copy-Item 'target\i686-pc-windows-msvc\release\zhuying.dll' (Join-Path $build 'zhuying32.dll') -Force
    } else {
        Remove-Item (Join-Path $build 'zhuying32.dll') -ErrorAction SilentlyContinue
        Write-Host '略過 32 位元 DLL（rustup target add i686-pc-windows-msvc 後可支援 32 位元 app）' -ForegroundColor Yellow
    }

    Write-Host '編譯詞庫…'
    cargo run --quiet --release -p zhuying-core --bin datagen -- data\lexicon.txt data\bigrams.txt data\english.txt (Join-Path $build 'zhuying.dat')
    if ($LASTEXITCODE -ne 0) { throw '詞庫編譯失敗' }

    Write-Host '安裝到' $InstallDir '（需要系統管理員權限）…'
    $process = Start-Process powershell -Verb RunAs -Wait -PassThru -ArgumentList @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-Elevated', "`"$build`""
    )
    if ($process.ExitCode -ne 0) { throw '安裝失敗' }

    # 加進目前使用者的「中文（台灣）」鍵盤清單
    $list = Get-WinUserLanguageList
    $zh = $list | Where-Object LanguageTag -eq 'zh-Hant-TW'
    if (-not $zh) {
        $list.Add('zh-Hant-TW')
        $zh = $list | Where-Object LanguageTag -eq 'zh-Hant-TW'
        $zh.InputMethodTips.Clear()
    }
    if ($zh.InputMethodTips -notcontains $Tip) {
        $zh.InputMethodTips.Add($Tip)
        Set-WinUserLanguageList $list -Force
    }
    Write-Host '完成：按 Win+空白鍵切換到「注英」。已經開著的程式要重新開啟才會換上新版。' -ForegroundColor Green
} finally {
    Pop-Location
}
