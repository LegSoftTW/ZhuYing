# 移除注英 Windows 版：從鍵盤清單拿掉、取消註冊、刪除 C:\Program Files\ZhuYing。
# 用法：powershell -ExecutionPolicy Bypass -File scripts\uninstall-windows.ps1
param([switch]$Elevated)
$ErrorActionPreference = 'Stop'

$InstallDir = Join-Path $env:ProgramFiles 'ZhuYing'
$Tip = '0404:{F9D7900F-589D-49DF-B100-78863DA5B99D}{F552C72B-F121-4D55-9166-50BE99D37CA1}'

if ($Elevated) {
    $dll = Join-Path $InstallDir 'zhuying.dll'
    if (Test-Path $dll) { Start-Process "$env:SystemRoot\System32\regsvr32.exe" -ArgumentList '/s', '/u', "`"$dll`"" -Wait }
    $x86 = Join-Path $InstallDir 'zhuying32.dll'
    if (Test-Path $x86) { Start-Process "$env:SystemRoot\SysWOW64\regsvr32.exe" -ArgumentList '/s', '/u', "`"$x86`"" -Wait }
    # 還被 app 載入的檔案刪不掉：改名留著，重新開機後再刪
    Get-ChildItem $InstallDir -ErrorAction SilentlyContinue | ForEach-Object {
        try { Remove-Item $_.FullName -Force } catch { Rename-Item $_.FullName ($_.Name + '.old') -ErrorAction SilentlyContinue }
    }
    Remove-Item $InstallDir -ErrorAction SilentlyContinue
    exit 0
}

$list = Get-WinUserLanguageList
$zh = $list | Where-Object LanguageTag -eq 'zh-Hant-TW'
if ($zh -and $zh.InputMethodTips -contains $Tip) {
    $zh.InputMethodTips.Remove($Tip) | Out-Null
    Set-WinUserLanguageList $list -Force
}
Start-Process powershell -Verb RunAs -Wait -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-Elevated')
Write-Host '已移除注英。學習記錄留在' (Join-Path $env:APPDATA 'ZhuYing') '，不需要可以自行刪除。' -ForegroundColor Green
