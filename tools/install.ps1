# Installs Soleira for the current user, without admin:
#   %LOCALAPPDATA%\Programs\Soleira\<version>  (one folder per version: Soleira.exe and soleira_tap.dll)
#   Start Menu shortcut "Soleira"
#   starts with Windows (kept off when you had turned it off)
# Settings live in %USERPROFILE%\.soleira: an install or an update never touches them.
#
# From the source folder:       powershell -ExecutionPolicy Bypass -File tools\install.ps1
# From an unpacked release zip: powershell -ExecutionPolicy Bypass -File install.ps1
# The taskbar goes back to the one of Windows before anything is replaced or removed.
# Uninstall:                    powershell -ExecutionPolicy Bypass -File install.ps1 -Remove
#   it asks whether the settings go too; -DeleteData or -KeepData answers beforehand
#
# -NoStart does not open Soleira at the end. -Root, -ShortcutDir and -RunKey move the install folder, the shortcut folder and
# the Run key, for trying it out in a throwaway folder (set SOLEIRA_HOME too, so the data also stays out of the way).
param(
    [string]$From = "",
    [switch]$Remove,
    [switch]$DeleteData,
    [switch]$KeepData,
    [switch]$NoStart,
    [string]$Root = "",
    [string]$ShortcutDir = "",
    [string]$RunKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
)
$ErrorActionPreference = "Stop"

$root = if ($Root) { $Root } else { Join-Path $env:LOCALAPPDATA "Programs\Soleira" }
$menuDir = if ($ShortcutDir) { $ShortcutDir } else { [Environment]::GetFolderPath("Programs") }
$menu = Join-Path $menuDir "Soleira.lnk"
$data = Join-Path $(if ($env:SOLEIRA_HOME) { $env:SOLEIRA_HOME } else { $env:USERPROFILE }) ".soleira"
$pt = (Get-UICulture).TwoLetterISOLanguageName -eq "pt"
function Say([string]$portuguese, [string]$english) { if ($pt) { $portuguese } else { $english } }

function Installed-Exe { Get-ChildItem -Path $root -Filter "Soleira.exe" -Recurse -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1 }

# Explorer keeps the piece loaded until it restarts, and a file in use can be moved but not deleted: it goes to the temporary
# folder, which Windows cleans, and nothing of Soleira is left behind
function Remove-Folder([string]$folder) {
    Remove-Item -Recurse -Force $folder -ErrorAction SilentlyContinue
    if (-not (Test-Path $folder)) { return }
    Get-ChildItem $folder -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object {
        Move-Item -LiteralPath $_.FullName -Destination (Join-Path ([IO.Path]::GetTempPath()) ("soleira-" + [guid]::NewGuid().ToString("N") + ".old")) -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -Recurse -Force $folder -ErrorAction SilentlyContinue
}

function Stop-Soleira {
    $exe = Installed-Exe
    if ($exe) {
        # it gives the taskbar back and leaves, and its window too; only what is still there after that is ended
        Start-Process $exe.FullName -ArgumentList "--quit" -Wait
    }
    Get-Process -Name "Soleira" -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith("$root\", [StringComparison]::OrdinalIgnoreCase) } | Stop-Process -Force
    # even then the piece inside Explorer notices, and gives the taskbar back by itself
}

if ($Remove) {
    if (-not $DeleteData -and -not $KeepData) {
        $answer = Read-Host (Say "Apagar também os ajustes da Soleira? (s/N)" "Also delete the settings of Soleira? (y/N)")
        $DeleteData = $answer -match '^\s*[sy]'
    }
    Stop-Soleira
    if ($DeleteData) { Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue }
    Remove-ItemProperty -Path $RunKey -Name "Soleira" -ErrorAction SilentlyContinue
    # and what the Task Manager keeps about it
    Remove-ItemProperty -Path ($RunKey -replace "Run$", "Explorer\StartupApproved\Run") -Name "Soleira" -ErrorAction SilentlyContinue
    Remove-Item -Force $menu -ErrorAction SilentlyContinue
    # the item that gives the taskbar back, which the program puts there when it opens
    $programs = [Environment]::GetFolderPath("Programs")
    $shell = New-Object -ComObject WScript.Shell
    foreach ($name in "Devolver a barra do Windows", "Give the Windows taskbar back") {
        $link = Join-Path $programs "$name.lnk"
        if ((Test-Path $link) -and $shell.CreateShortcut($link).TargetPath.StartsWith("$root\", [StringComparison]::OrdinalIgnoreCase)) { Remove-Item -Force $link }
    }
    Remove-Folder $root
    if (Test-Path $root) { Write-Host (Say "Um arquivo de $root só pode ser apagado depois que o Windows reiniciar. Ele já não faz nada." "One file in $root can only be deleted after Windows restarts. It does nothing any more.") }
    if ($DeleteData) { Write-Host (Say "Soleira removida, com os ajustes." "Soleira removed, with its settings.") }
    else { Write-Host (Say "Soleira removida. Os ajustes continuam em $data." "Soleira removed. Its settings stay in $data.") }
    exit 0
}

if (-not $From -and (Test-Path (Join-Path $PSScriptRoot "Soleira.exe"))) {
    # running from an unpacked release zip
    $From = $PSScriptRoot
}
if (-not $From) {
    $From = Join-Path (Split-Path -Parent $PSScriptRoot) "target\package\release"
    if (-not (Test-Path (Join-Path $From "Soleira.exe"))) { & (Join-Path $PSScriptRoot "build.ps1") }
}
$new = Join-Path $From "Soleira.exe"
$tap = Join-Path $From "soleira_tap.dll"
if (-not (Test-Path $new) -or -not (Test-Path $tap)) { throw "Soleira.exe and soleira_tap.dll not found in $From" }
$version = (Get-Item $new).VersionInfo.ProductVersion
if (-not ($version -match '^\d+\.\d+\.\d+$')) { throw "could not read the version of Soleira.exe" }
$dest = Join-Path $root $version

# a Soleira that was here and did not start with Windows: the person turned that off, and it stays off
$had = [bool](Installed-Exe)
$started = [bool](Get-ItemProperty -Path $RunKey -Name "Soleira" -ErrorAction SilentlyContinue)

Stop-Soleira
New-Item -ItemType Directory -Force $dest | Out-Null
$exe = Join-Path $dest "Soleira.exe"
Copy-Item $new $exe -Force
# the piece that Explorer loads. Installing the same version again finds it in use, and it is the same file
$piece = Join-Path $dest "soleira_tap.dll"
$same = (Test-Path $piece) -and (Get-FileHash $piece).Hash -eq (Get-FileHash $tap).Hash
if (-not $same) { Copy-Item $tap $piece -Force }

$shell = New-Object -ComObject WScript.Shell
New-Item -ItemType Directory -Force $menuDir | Out-Null
$lnk = $shell.CreateShortcut($menu)
$lnk.TargetPath = $exe
$lnk.WorkingDirectory = $dest
$lnk.IconLocation = "$exe,0"
$lnk.Description = Say "Soleira: estilos para a barra de tarefas" "Soleira: styles for the taskbar"
$lnk.Save()

if (-not $had -or $started) {
    if (-not (Test-Path $RunKey)) { New-Item -Path $RunKey -Force | Out-Null }
    Set-ItemProperty -Path $RunKey -Name "Soleira" -Value ('"' + $exe + '" --startup')
}

# other version folders (older installs) go
Get-ChildItem -Path $root -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^\d+\.\d+\.\d+' -and $_.Name -ne $version } | ForEach-Object {
    Remove-Folder $_.FullName
}

Write-Host (Say "Instalado em $dest" "Installed in $dest")
if (-not $NoStart) { Start-Process $exe }
