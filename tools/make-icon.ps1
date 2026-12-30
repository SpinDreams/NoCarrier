# Draws the program's icon: a white pixel N on a rounded blue box, made as the icons of
# Reframe's other programs are. Writes src-tauri\icons, which tauri.conf.json names.
Add-Type -AssemblyName System.Drawing
$N = '##..##', '###.##', '###.##', '######', '##.###', '##.###', '##..##'
$size = 512; $corner = 232; $cell = $size / 12; $left = 3 * $cell; $top = 2.5 * $cell
$picture = New-Object System.Drawing.Bitmap $size, $size
$pen = [System.Drawing.Graphics]::FromImage($picture)
$pen.SmoothingMode = 'AntiAlias'
$box = New-Object System.Drawing.Drawing2D.GraphicsPath
foreach ($at in @(0, 0, 180), @(($size - $corner), 0, 270), @(($size - $corner), ($size - $corner), 0), @(0, ($size - $corner), 90)) { $box.AddArc($at[0], $at[1], $corner, $corner, $at[2], 90) }
$box.CloseFigure()
$pen.FillPath((New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#2B62A8'))), $box)
$pen.SmoothingMode = 'None'
for ($y = 0; $y -lt $N.Count; $y++) {
  for ($x = 0; $x -lt 6; $x++) {
    if ($N[$y][$x] -ne '#') { continue }
    $from = [math]::Round($left + $x * $cell), [math]::Round($top + $y * $cell)
    $pen.FillRectangle([System.Drawing.Brushes]::White, $from[0], $from[1], [math]::Round($left + ($x + 1) * $cell) - $from[0], [math]::Round($top + ($y + 1) * $cell) - $from[1])
  }
}
$made = Join-Path $env:TEMP 'nocarrier-icon'
New-Item -ItemType Directory -Force $made | Out-Null
$source = Join-Path $made 'source.png'
$picture.Save($source, [System.Drawing.Imaging.ImageFormat]::Png)
$pen.Dispose(); $picture.Dispose()
cargo tauri icon $source --output $made
$icons = Join-Path $PSScriptRoot '..\src-tauri\icons'
New-Item -ItemType Directory -Force $icons | Out-Null
foreach ($name in '32x32.png', '128x128.png', '128x128@2x.png', 'icon.icns', 'icon.ico') { Copy-Item (Join-Path $made $name) $icons }
Remove-Item -Recurse -Force $made
