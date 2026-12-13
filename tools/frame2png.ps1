# Turns the picture of the screen of the game into a picture.
#
# The guest writes the picture in frame.raw: a width, a height and then
# the colours, three bytes each. This makes a PNG of it, so the picture
# of the game can be shown without anything else of the screen.

param(
    [string]$Frame = "$env:APPDATA	he-settlers-3-recomprame.raw",
    [string]$Out = "docs/game.png"
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Frame)) { throw "the picture of the game is not there: $Frame" }
$bytes = [System.IO.File]::ReadAllBytes($Frame)
if ($bytes.Length -lt 8) { throw "the picture of the game is empty" }
$width = [int][BitConverter]::ToUInt32($bytes, 0)
$height = [int][BitConverter]::ToUInt32($bytes, 4)
if ($bytes.Length -lt 8 + $width * $height * 3) { throw "the picture of the game is cut" }

Add-Type -AssemblyName System.Drawing
$bitmap = New-Object System.Drawing.Bitmap($width, $height)
$rect = New-Object System.Drawing.Rectangle(0, 0, $width, $height)
$data = $bitmap.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::WriteOnly, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
try {
    $line = New-Object byte[] ($width * 3)
    for ($y = 0; $y -lt $height; $y++) {
        for ($x = 0; $x -lt $width; $x++) {
            $at = 8 + ($y * $width + $x) * 3
            $line[$x * 3] = $bytes[$at + 2]
            $line[$x * 3 + 1] = $bytes[$at + 1]
            $line[$x * 3 + 2] = $bytes[$at]
        }
        $offset = $y * $data.Stride
        $at = [IntPtr]::new([int64]$data.Scan0.ToInt64() + $offset)
        [System.Runtime.InteropServices.Marshal]::Copy($line, 0, $at, $width * 3)
    }
}
finally {
    $bitmap.UnlockBits($data)
}
$folder = Split-Path -Parent $Out
if ($folder -and -not (Test-Path $folder)) { New-Item -ItemType Directory -Path $folder | Out-Null }
$bitmap.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bitmap.Dispose()
Write-Output "the picture of the game is here: $Out ($width x $height)"
