param([Parameter(Mandatory)][string]$Version)

$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$lucide = Join-Path $here 'lucide'
$work = Join-Path ([IO.Path]::GetTempPath()) "lucide-static-$Version"
New-Item -ItemType Directory -Force $work | Out-Null

$base = "https://unpkg.com/lucide-static@$Version"
foreach ($file in 'sprite.svg', 'tags.json', 'LICENSE') {
    Invoke-WebRequest "$base/$file" -OutFile (Join-Path $work $file)
}

$oldNames = [regex]::Matches((Get-Content (Join-Path $lucide 'sprite.svg') -Raw), '<symbol id="([^"]+)"') | ForEach-Object { $_.Groups[1].Value }
$newNames = [regex]::Matches((Get-Content (Join-Path $work 'sprite.svg') -Raw), '<symbol id="([^"]+)"') | ForEach-Object { $_.Groups[1].Value }

Copy-Item (Join-Path $work 'sprite.svg') $lucide -Force
Copy-Item (Join-Path $work 'LICENSE') $lucide -Force
(Get-Content (Join-Path $work 'tags.json') -Raw | ConvertFrom-Json | ConvertTo-Json -Compress -Depth 5) | Set-Content (Join-Path $lucide 'tags.json') -NoNewline
Set-Content (Join-Path $lucide 'VERSION') $Version

$configs = Get-ChildItem (Join-Path $here '..\..\..') -Filter *.toml -Recurse -File | Where-Object { $_.FullName -notmatch '\target\' }
$missing = foreach ($config in $configs) {
    foreach ($match in [regex]::Matches((Get-Content $config.FullName -Raw), 'icon\s*=\s*"([^"]+)"')) {
        $name = $match.Groups[1].Value
        if ($name -notin $newNames) { "$($config.Name): $name" }
    }
}
$removed = $oldNames | Where-Object { $_ -notin $newNames }
Write-Host "Updated Lucide to $Version ($($newNames.Count) icons, $(@($removed).Count) names removed)."
if ($missing) {
    Write-Warning "Config icons that no longer exist:`n$($missing -join "`n")"
}
