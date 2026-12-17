# Makes sidebar.bmp, the image on the left of the installer's first and last
# pages (NSIS wants a 164 x 314 bitmap). It draws the branch of icon.svg on
# its dark tile, so it changes with it: `pwsh crates/ramal/icons/sidebar.ps1`.
Add-Type -AssemblyName System.Drawing

$width = 164
$height = 314
$bmp = New-Object System.Drawing.Bitmap $width, $height, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit

$tile = [System.Drawing.ColorTranslator]::FromHtml('#16181d')
$blue = [System.Drawing.ColorTranslator]::FromHtml('#0085d9')
$pink = [System.Drawing.ColorTranslator]::FromHtml('#d9008f')
$g.Clear($tile)

# icon.svg works in 1024 units around (512, 512); here it is scaled down and
# centred in the upper half.
$s = 0.17
function P([double]$x, [double]$y) {
    New-Object System.Drawing.PointF ([float](82 + ($x - 512) * $s)), ([float](120 + ($y - 512) * $s))
}

function New-Pen($colour, $units) {
    $pen = New-Object System.Drawing.Pen $colour, ([float]($units * $s))
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen
}

# The branch: M360 730 C360 560 664 600 664 430 V300.
$branch = New-Pen $pink 80
$g.DrawBezier($branch, (P 360 730), (P 360 560), (P 664 600), (P 664 430))
$g.DrawLine($branch, (P 664 430), (P 664 300))
# The main line: M360 220 V804.
$g.DrawLine((New-Pen $blue 80), (P 360 220), (P 360 804))

# The two commits: tile-coloured dots with a coloured ring.
$fill = New-Object System.Drawing.SolidBrush $tile
foreach ($dot in @(@(360, 730, $blue), @(664, 300, $pink))) {
    $r = 84 * $s
    $c = P $dot[0] $dot[1]
    $box = New-Object System.Drawing.RectangleF ($c.X - $r), ($c.Y - $r), (2 * $r), (2 * $r)
    $g.FillEllipse($fill, $box)
    $g.DrawEllipse((New-Object System.Drawing.Pen $dot[2], ([float](56 * $s))), $box)
}

$font = New-Object System.Drawing.Font 'Segoe UI Semibold', 20, ([System.Drawing.GraphicsUnit]::Pixel)
$format = New-Object System.Drawing.StringFormat
$format.Alignment = [System.Drawing.StringAlignment]::Center
$text = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::White)
$g.DrawString('Ramal', $font, $text, (New-Object System.Drawing.RectangleF 0, 210, $width, 30), $format)

$g.Dispose()
$out = Join-Path $PSScriptRoot 'sidebar.bmp'
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Bmp)
$bmp.Dispose()
