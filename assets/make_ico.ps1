Add-Type -AssemblyName System.Drawing

$srcPath = Join-Path $PSScriptRoot 'logo-512.png'
$outPath = Join-Path $PSScriptRoot 'app.ico'
$src = [System.Drawing.Image]::FromFile($srcPath)
$sizes = @(16, 32, 48, 64, 128, 256)

$images = @()
foreach ($s in $sizes) {
    $bmp = New-Object System.Drawing.Bitmap $s, $s
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.DrawImage($src, 0, 0, $s, $s)
    $rect = New-Object System.Drawing.Rectangle 0, 0, $s, $s
    $data = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly,
                          [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $pixels = New-Object byte[] ($data.Stride * $s)
    [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $pixels, 0, $pixels.Length)
    $bmp.UnlockBits($data)
    $g.Dispose()
    $bmp.Dispose()

    $maskRow = [int](([double]($s + 31) / 32.0)) * 4
    $dibSize = 40 + ($s * 4 * $s) + ($maskRow * $s)
    $dib = New-Object byte[] $dibSize
    [BitConverter]::GetBytes([uint32]40).CopyTo($dib, 0)
    [BitConverter]::GetBytes([int]$s).CopyTo($dib, 4)
    [BitConverter]::GetBytes([int]($s * 2)).CopyTo($dib, 8)
    [BitConverter]::GetBytes([uint16]1).CopyTo($dib, 12)
    [BitConverter]::GetBytes([uint16]32).CopyTo($dib, 14)
    [BitConverter]::GetBytes([uint32]0).CopyTo($dib, 16)
    [BitConverter]::GetBytes([uint32]($s * 4 * $s)).CopyTo($dib, 20)

    $dest = 40
    for ($y = $s - 1; $y -ge 0; $y--) {
        [Array]::Copy($pixels, $y * $data.Stride, $dib, $dest, $s * 4)
        $dest += $s * 4
    }
    # AND mask is zero for 32-bit alpha icons.
    $images += ,$dib
}
$src.Dispose()

$count = $sizes.Count
$headerLen = 6 + 16 * $count
$offset = $headerLen
foreach ($img in $images) { $offset += $img.Length }

$out = New-Object byte[] $offset
[BitConverter]::GetBytes([uint16]0).CopyTo($out, 0)
[BitConverter]::GetBytes([uint16]1).CopyTo($out, 2)
[BitConverter]::GetBytes([uint16]$count).CopyTo($out, 4)

$pos = $headerLen
for ($i = 0; $i -lt $count; $i++) {
    $e = 6 + 16 * $i
    $dim = if ($sizes[$i] -ge 256) { 0 } else { $sizes[$i] }
    $out[$e] = [byte]$dim
    $out[$e + 1] = [byte]$dim
    $out[$e + 2] = 0
    $out[$e + 3] = 0
    [BitConverter]::GetBytes([uint16]1).CopyTo($out, $e + 4)
    [BitConverter]::GetBytes([uint16]32).CopyTo($out, $e + 6)
    [BitConverter]::GetBytes([uint32]$images[$i].Length).CopyTo($out, $e + 8)
    [BitConverter]::GetBytes([uint32]$pos).CopyTo($out, $e + 12)
    [Array]::Copy($images[$i], 0, $out, $pos, $images[$i].Length)
    $pos += $images[$i].Length
}

[System.IO.File]::WriteAllBytes($outPath, $out)
Write-Output "wrote $outPath ($($out.Length) bytes)"
