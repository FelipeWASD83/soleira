# Builds Soleira (release) and makes the package that goes into a GitHub release:
#   dist\Soleira-<version>-win-x64.zip  (Soleira.exe, soleira_tap.dll, install.ps1, LICENSE)
#   dist\Soleira-<version>-win-x64.zip.sha256
# Usage: powershell -ExecutionPolicy Bypass -File tools\build.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path "Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
Write-Host "Soleira $version"

# the C runtime goes inside the exe: nothing to install on the PC before it. And the folders of whoever builds it stay out
# of it: the compiler writes the path of every source file next to its messages.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" }
$rustHome = (& rustc --print sysroot).Trim()
$flags = "-Ctarget-feature=+crt-static", "--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$rustHome=rust", "--remap-path-prefix=$root=soleira"
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $root "target\package" }
& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "cargo-idle.ps1") build --release --locked -p soleira
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
& cmd /c (Join-Path $PSScriptRoot "build-tap.cmd")
if ($LASTEXITCODE -ne 0) { throw "the piece that enters Explorer did not build" }

$dist = Join-Path $root "dist"
$stage = Join-Path $dist "stage"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item (Join-Path $env:CARGO_TARGET_DIR "release\Soleira.exe"), "build\tap\soleira_tap.dll", "LICENSE", "tools\install.ps1" $stage
# from the source folder the installer takes them from here
Copy-Item "build\tap\soleira_tap.dll" (Join-Path $env:CARGO_TARGET_DIR "release") -Force

$built = (Get-Item (Join-Path $stage "Soleira.exe")).VersionInfo.ProductVersion
if ($built -ne $version) { throw "Soleira.exe says $built and Cargo.toml says $version" }
foreach ($f in "Soleira.exe", "soleira_tap.dll") {
    $inside = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes((Join-Path $stage $f)))
    if ($inside.IndexOf($env:USERPROFILE, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$f carries the folder of who built it" }
}

$zip = Join-Path $dist "Soleira-$version-win-x64.zip"
Remove-Item -Force $zip -ErrorAction SilentlyContinue
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip
Remove-Item -Recurse -Force $stage

$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
[IO.File]::WriteAllText("$zip.sha256", "$hash  $(Split-Path -Leaf $zip)`n")
Write-Host "package: $zip"
Write-Host "sha256:  $hash"
