Add-Type -AssemblyName System.Drawing
$S = 1024
$bmp = New-Object System.Drawing.Bitmap $S, $S
$script:g = [System.Drawing.Graphics]::FromImage($bmp)
$script:g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$script:g.Clear([System.Drawing.Color]::Transparent)

function RoundPath($x, $y, $w, $h, $r) {
  $p = New-Object System.Drawing.Drawing2D.GraphicsPath
  $d = $r * 2
  $p.AddArc($x, $y, $d, $d, 180, 90)
  $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
  $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
  $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
  $p.CloseFigure()
  return $p
}
function FillRound($color, $x, $y, $w, $h, $r) {
  $b = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml($color))
  $p = RoundPath $x $y $w $h $r
  $script:g.FillPath($b, $p)
  $p.Dispose(); $b.Dispose()
}
function FillCircle($color, $x, $y, $d) {
  $b = New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml($color))
  $script:g.FillEllipse($b, $x, $y, $d, $d)
  $b.Dispose()
}

# 深海军蓝底板
FillRound "#0B1020" 0 0 1024 1024 220
# 后层卡片
FillRound "#475069" 300 170 470 340 44
# 前层卡片
FillRound "#EAF0FA" 190 320 580 430 52
# 绿点 + 绿色状态条
FillCircle "#34D399" 292 424 72
FillRound "#34D399" 400 438 260 46 23
# 两行信息条
FillRound "#98A3BA" 292 556 380 38 19
FillRound "#B8C1D3" 292 636 300 38 19

$script:g.Dispose()
$out = Join-Path $PSScriptRoot "icon-source.png"
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
Write-Output $out
