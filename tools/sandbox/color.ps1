# color.ps1 dark|light: the bar in the colors of five wallpapers, and the glass with a light ink of them. The photographs
# look-*.png are for tools/contrast.py.
param($theme = 'dark')
. C:\soleira\out\soleira.ps1
. C:\soleira\out\stage.ps1
Remove-Item "$out\look-*.png" -ErrorAction SilentlyContinue
Theme ([int]($theme -eq 'light')); Paper 'neon'; Fresh; Shot 'original'
Tells '--style', 'color'; Open; Pause 3500
foreach ($p in 'light', 'dark', 'gray', 'color', 'neon') {
    $n = @(Diary | Select-String 'colors of the wallpaper').Count
    Paper $p; Pause 5500
    Say "$p was read" (@(Diary | Select-String 'colors of the wallpaper').Count -gt $n) "$(Diary | Select-String 'colors of the wallpaper' | Select-Object -Last 1)"
    Shot "look-$theme-$p"
    Tells '--style', 'islands-glass'; Tells '--set', 'color=wallpaper'; Pause 2600; Shot "look-$theme-$p-ink"
    Tells '--style', 'color'; Pause 900
}
Quit; Rest; Original 'colored-back'
"slow turns: $(@(Diary | Select-String 'a slow turn').Count)"
"falls: $(Falls)"
