# scene-look.ps1 dark|light: photographs of every style with the desktop free, under a window and with Start open.
param($theme = 'dark')
. C:\soleira\out\soleira.ps1
. C:\soleira\out\stage.ps1
Remove-Item "$out\look-*.png" -ErrorAction SilentlyContinue
$light = $theme -eq 'light'; Theme ([int]$light); Open; Pause 3500
$f = Form 'document' $(if ($light) { @(250, 250, 251) } else { @(32, 33, 36) }); $f.WindowState = 'Minimized'
foreach ($s in 'transparent', 'frosted', 'color', 'floating-frosted', 'floating-glass', 'islands-frosted', 'islands-glass', 'dock-frosted', 'dock-glass') {
    Tells '--style', $s; Pause 2000; Shot "look-$theme-$s-1-free"
    $f.WindowState = 'Maximized'; Pause 1100; Shot "look-$theme-$s-2-window"; $f.WindowState = 'Minimized'
    Keys 0x5B; Pause 1500; Shot "look-$theme-$s-3-panel"; Keys 0x1B; Pause 500
}
$f.Close(); Quit
"falls: $(Falls)"
