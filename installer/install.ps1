<#
.SYNOPSIS
    Installs Solis into the current user's Windows environment (%LOCALAPPDATA%\Programs\Solis),
    creates a Start Menu shortcut, and registers an Apps & Features / Control Panel uninstall entry.
#>
param(
    [switch]$Launch,
    [switch]$NoDesktopShortcut,
    [switch]$Elevated
)

$ErrorActionPreference = "Stop"

$AppName = "Solis"
$AppVersion = "1.3.1"
$Publisher = "Solis (civilbuilds fork)"
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\Solis"
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepoRoot = Split-Path -Parent $ScriptDir

$SourceExe = Join-Path $ScriptDir "solis.exe"
if (-not (Test-Path $SourceExe)) {
    $SourceExe = Join-Path $RepoRoot "target\release\solis.exe"
}
if (-not (Test-Path $SourceExe)) {
    throw "Could not find solis.exe in '$ScriptDir' or '$RepoRoot\target\release'."
}

Write-Host "Stopping any running Solis instance..."
Get-Process -Name "solis" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$TargetExe = Join-Path $InstallDir "solis.exe"
Copy-Item -Path $SourceExe -Destination $TargetExe -Force

foreach ($extra in @("LICENSE", "THIRD-PARTY.txt")) {
    $src = Join-Path $ScriptDir $extra
    if (-not (Test-Path $src)) {
        $src = Join-Path $RepoRoot $extra
    }
    if (Test-Path $src) {
        Copy-Item -Path $src -Destination (Join-Path $InstallDir $extra) -Force
    }
}

$UninstallerSrc = Join-Path $ScriptDir "uninstall.ps1"
$UninstallerDst = Join-Path $InstallDir "uninstall.ps1"
if (Test-Path $UninstallerSrc) {
    Copy-Item -Path $UninstallerSrc -Destination $UninstallerDst -Force
}

# Create Start Menu shortcut
$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$ShortcutPath = Join-Path $StartMenuDir "Solis.lnk"
$WshShell = New-Object -ComObject WScript.Shell
$Shortcut = $WshShell.CreateShortcut($ShortcutPath)
$Shortcut.TargetPath = $TargetExe
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Description = "Solis customizable taskbar for Windows 11"
$Shortcut.Save()

# Estimate size in KB
$TotalBytes = (Get-ChildItem -Path $InstallDir -File -Recurse | Measure-Object -Property Length -Sum).Sum
$SizeKB = [int][math]::Ceiling($TotalBytes / 1024)

# Register in HKCU Uninstall (Apps & Features / Programs and Features)
$UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Solis"
New-Item -Path $UninstallKey -Force | Out-Null
$UninstallCmd = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$UninstallerDst`""
Set-ItemProperty -Path $UninstallKey -Name "DisplayName" -Value $AppName
Set-ItemProperty -Path $UninstallKey -Name "DisplayVersion" -Value $AppVersion
Set-ItemProperty -Path $UninstallKey -Name "Publisher" -Value $Publisher
Set-ItemProperty -Path $UninstallKey -Name "InstallLocation" -Value $InstallDir
Set-ItemProperty -Path $UninstallKey -Name "DisplayIcon" -Value "$TargetExe,0"
Set-ItemProperty -Path $UninstallKey -Name "UninstallString" -Value $UninstallCmd
Set-ItemProperty -Path $UninstallKey -Name "URLInfoAbout" -Value "https://github.com/civilbuilds/solis"
Set-ItemProperty -Path $UninstallKey -Name "InstallDate" -Value (Get-Date -Format "yyyyMMdd")
Set-ItemProperty -Path $UninstallKey -Name "EstimatedSize" -Value $SizeKB -Type DWord
Set-ItemProperty -Path $UninstallKey -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $UninstallKey -Name "NoRepair" -Value 1 -Type DWord

# Clean up any stale standalone autostart binary copy if it differs
$LegacyBin = Join-Path $env:USERPROFILE ".solis\bin\solis.exe"
if ((Test-Path $LegacyBin) -and ($LegacyBin -ne $TargetExe)) {
    Copy-Item -Path $TargetExe -Destination $LegacyBin -Force -ErrorAction SilentlyContinue
}

# Optionally register an elevated logon task so Solis can minimize/restore Administrator apps
if ($Elevated) {
    $isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    if (-not $isAdmin) {
        Write-Warning "Skipping elevated logon task: run PowerShell as Administrator to use -Elevated."
    } else {
        $TaskName = "Solis $env:USERNAME".Trim()
        schtasks.exe /Create /F /TN "$TaskName" /TR "`"$TargetExe`" --logon" /SC ONLOGON /RL HIGHEST | Out-Null
        Write-Host "Elevated logon task registered: $TaskName"
    }
}

Write-Host "Solis $AppVersion installed successfully to $InstallDir"
Write-Host "Start Menu shortcut: $ShortcutPath"
Write-Host "Uninstall registered at: $UninstallKey"

if ($Launch) {
    Start-Process -FilePath $TargetExe -WorkingDirectory $InstallDir
}
