@echo off
rem Installs Paint Helper for the current user. Your paints and projects are not touched.
setlocal
set "PAINT_HELPER_FROM=%~dp0"
set "PAINT_HELPER_INSTALLER=%~f0"
powershell -NoProfile -Command "Invoke-Expression ([regex]::Split([IO.File]::ReadAllText($env:PAINT_HELPER_INSTALLER), '(?m)^#PowerShell\r?$')[1])"
set "RESULT=%ERRORLEVEL%"
pause
exit /b %RESULT%

#PowerShell
$ErrorActionPreference = 'Stop'
try {
    $from = Join-Path $env:PAINT_HELPER_FROM 'paint-helper.exe'
    if (-not (Test-Path -LiteralPath $from)) {
        throw 'paint-helper.exe is not beside install.cmd. Copy the whole folder first, then try again.'
    }
    $folder = Join-Path (Join-Path $env:LOCALAPPDATA 'Programs') 'Paint Helper'
    $program = Join-Path $folder 'paint-helper.exe'
    $new = Join-Path $folder 'paint-helper.new'
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    Copy-Item -LiteralPath $from -Destination $new -Force

    # A running program cannot be replaced, but it can be renamed. It is removed the next time.
    $old = $null
    if (Test-Path -LiteralPath $program) {
        $old = Join-Path $folder ('paint-helper.{0}.old' -f [DateTime]::Now.Ticks)
        Move-Item -LiteralPath $program -Destination $old
    }
    try {
        Move-Item -LiteralPath $new -Destination $program
    } catch {
        if ($old) { Move-Item -LiteralPath $old -Destination $program }
        throw
    }
    Get-ChildItem -LiteralPath $folder -Filter 'paint-helper.*.old' |
        Remove-Item -Force -ErrorAction SilentlyContinue

    $entry = Join-Path ([Environment]::GetFolderPath('Programs')) 'Paint Helper.lnk'
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($entry)
    $shortcut.TargetPath = $program
    $shortcut.WorkingDirectory = $env:USERPROFILE
    $shortcut.Description = 'Paint Helper'
    $shortcut.Save()

    Write-Host "Paint Helper is installed in $folder. Open it from the Start menu."
    exit 0
} catch {
    Write-Host "Paint Helper could not be installed: $($_.Exception.Message)"
    exit 1
}
