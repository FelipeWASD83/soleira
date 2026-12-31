# Dresses the bar of the Sandbox with the styles asked for and photographs each one over its wallpaper and over the known
# backgrounds: look.ps1 frosted color:color=#4b1525 islands-glass wall=light,text theme=dark
$out = 'C:\soleira\out'; $here = 'C:\proof'
New-Item -ItemType Directory -Force $here | Out-Null
& "$here\Soleira.exe" --quit 2>$null; Start-Sleep 1
Get-Process Soleira -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Milliseconds 500
Copy-Item "$out\Soleira.exe", "$out\soleira-proof.exe" $here -Force
Copy-Item "$out\soleira_tap.dll" $here -Force -ErrorAction SilentlyContinue   # locked while the Explorer has it
$env:SOLEIRA_LOG = "$out\diary.txt"; Remove-Item $env:SOLEIRA_LOG -ErrorAction SilentlyContinue
$p = Start-Process "$here\Soleira.exe" "--closed" -PassThru
Start-Sleep 4
$theme = @($args | Where-Object { $_ -like 'theme=*' } | ForEach-Object { $_.Substring(6) })[0]
if ($theme) {
    Add-Type -Namespace N -Name U -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);'
    $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
    Set-ItemProperty $k SystemUsesLightTheme ([int]($theme -eq 'light')); Set-ItemProperty $k AppsUseLightTheme ([int]($theme -eq 'light'))
    $r = [IntPtr]::Zero; [void][N.U]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, 'ImmersiveColorSet', 2, 2000, [ref]$r)
    Start-Sleep 2
}
$walls = @($args | Where-Object { $_ -like "wall=*" } | ForEach-Object { $_.Substring(5) -split "," })
foreach ($s in $args | Where-Object { $_ -notlike "wall=*" -and $_ -notlike "theme=*" }) {
    $name, $set = $s -split ':', 2
    $a = @('--style', $name); if ($set) { $a += '--set', $set }
    Start-Process "$here\Soleira.exe" -ArgumentList $a -Wait
    Start-Sleep 1
    & "$here\soleira-proof.exe" shot "$out\look-$($name)$(if ($set) { '-set' }).png" way=gdi tall=140
    foreach ($w in $walls) {
        $v = Start-Process "$here\soleira-proof.exe" -ArgumentList 'wall', $w, 'seconds=2' -PassThru -WindowStyle Hidden
        Start-Sleep -Milliseconds 1200
        & "$here\soleira-proof.exe" shot "$out\look-$name-$w.png" way=gdi tall=140
        $v.WaitForExit()
    }
}
$q = Get-Process Soleira -ErrorAction SilentlyContinue
$q | ForEach-Object { "$($_.Id) cpu $([math]::Round($_.CPU, 2)) s, private $([int]($_.PrivateMemorySize64 / 1MB)) MB, working $([int]($_.WorkingSet64 / 1MB)) MB" }
Get-Content $env:SOLEIRA_LOG -Encoding utf8
