[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$ErrorActionPreference = 'Stop'

function Get-UninstallTarget($entry) {
    if ($entry.WindowsInstaller -eq 1 -and $entry.PSChildName -match '^\{[0-9a-f-]{36}\}$') {
        return @{ exe = (Join-Path $env:SystemRoot 'System32\msiexec.exe'); args = '/x ' + $entry.PSChildName }
    }
    $command = [Environment]::ExpandEnvironmentVariables([string]$entry.UninstallString).Trim()
    if ($command -match '^(?:"([^"]+\.exe)"|(.+?\.exe))(?:\s+(.*))?$') {
        $exe = if ($Matches[1]) { $Matches[1] } else { $Matches[2] }
        if ($exe -match '^(?:[A-Za-z]:[\\/]|\\\\)' -and [IO.File]::Exists($exe)) {
            return @{ exe = $exe; args = [string]$Matches[3] }
        }
    }
}

$protected = '桌面小助手|my[ -]?assistant|com\.myassistant'
$registry = @(
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
    'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
    'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
$installed = @(Get-ItemProperty -Path $registry -ErrorAction SilentlyContinue |
    Where-Object { $_.DisplayName -and $_.SystemComponent -ne 1 -and !$_.ParentKeyName })
$byName = @{}
foreach ($installedApp in $installed) {
    $key = [string]$installedApp.DisplayName
    if ($byName.ContainsKey($key)) { $byName[$key] = $null }
    else { $byName[$key] = $installedApp }
}
$uninstallers = @{}
$rows = [System.Collections.Generic.List[object]]::new()
$usedRegistry = [System.Collections.Generic.HashSet[string]]::new()

foreach ($start in @(Get-StartApps -ErrorAction SilentlyContinue)) {
    if (!$start.AppID -or !$start.Name) { continue }
    $entry = $byName[[string]$start.Name]
    $id = 'start:' + $start.AppID
    $isProtected = ($start.Name + ' ' + $start.AppID + ' ' + $entry.UninstallString) -match $protected
    $target = if ($entry -and !$entry.NoRemove -and !$isProtected) { Get-UninstallTarget $entry }
    $method = if ($isProtected) { 'protected' } elseif ($target) { 'registered' } else { 'settings' }
    if ($target) { $uninstallers[$id] = $target }
    if ($entry) { $null = $usedRegistry.Add($entry.PSPath) }
    $rows.Add(@{ id = $id; name = [string]$start.Name; publisher = [string]$entry.Publisher; version = [string]$entry.DisplayVersion; canOpen = $true; uninstall = $method; iconPath = [Environment]::ExpandEnvironmentVariables([string]$entry.DisplayIcon) })
}

foreach ($entry in $installed) {
    if ($usedRegistry.Contains($entry.PSPath)) { continue }
    $id = 'registry:' + $entry.PSPath
    $isProtected = ($entry.DisplayName + ' ' + $entry.UninstallString + ' ' + $entry.InstallLocation) -match $protected
    $target = if (!$entry.NoRemove -and !$isProtected) { Get-UninstallTarget $entry }
    $method = if ($isProtected) { 'protected' } elseif ($target) { 'registered' } else { 'settings' }
    if ($target) { $uninstallers[$id] = $target }
    $rows.Add(@{ id = $id; name = [string]$entry.DisplayName; publisher = [string]$entry.Publisher; version = [string]$entry.DisplayVersion; canOpen = $false; uninstall = $method; iconPath = [Environment]::ExpandEnvironmentVariables([string]$entry.DisplayIcon) })
}

if ($env:MY_ASSISTANT_APP_MODE -eq 'uninstall') {
    $target = $uninstallers[$env:MY_ASSISTANT_APP_ID]
    if (!$target) { throw 'The app has no available registered uninstaller.' }
    if ($target.args) { Start-Process -FilePath $target.exe -ArgumentList $target.args }
    else { Start-Process -FilePath $target.exe }
    [Console]::Write('[]')
} elseif ($env:MY_ASSISTANT_APP_MODE -eq 'find') {
    ConvertTo-Json -InputObject @($rows | Where-Object { $_.id -ceq $env:MY_ASSISTANT_APP_ID }) -Compress
} else {
    ConvertTo-Json -InputObject @($rows | Sort-Object { $_.name }) -Compress
}
