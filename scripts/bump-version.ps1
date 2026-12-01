param(
    [Parameter(Mandatory)][string]$Bump,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

$cargoFile = 'server/Cargo.toml'
$androidFile = 'android/app/build.gradle.kts'

$cargo = Get-Content $cargoFile -Raw
if ($cargo -notmatch '(?m)^version = "(\d+)\.(\d+)\.(\d+)"') { throw "No version found in $cargoFile" }
$current = [int[]]($Matches[1], $Matches[2], $Matches[3])

$next = switch -Regex ($Bump) {
    '^major$' { @(($current[0] + 1), 0, 0) }
    '^minor$' { @($current[0], ($current[1] + 1), 0) }
    '^patch$' { @($current[0], $current[1], ($current[2] + 1)) }
    '^(\d+)\.(\d+)\.(\d+)$' { @([int]$Matches[1], [int]$Matches[2], [int]$Matches[3]) }
    default { throw "Use major, minor, patch or an explicit X.Y.Z, not '$Bump'" }
}
$version = $next -join '.'
$versionCode = $next[0] * 10000 + $next[1] * 100 + $next[2]
"$($current -join '.') -> $version (android versionCode $versionCode)"
if ($DryRun) { return }

if (git status --porcelain) { throw 'Working tree is not clean; commit or stash first.' }
if (git tag --list "v$version") { throw "Tag v$version already exists." }

$versionLine = [regex]::new('(?m)^version = "[^"]+"')
Set-Content $cargoFile -NoNewline -Value $versionLine.Replace($cargo, "version = `"$version`"", 1)

$android = Get-Content $androidFile -Raw
$android = $android -replace 'versionCode = \d+', "versionCode = $versionCode"
$android = $android -replace 'versionName = "[^"]+"', "versionName = `"$version`""
Set-Content $androidFile -NoNewline -Value $android

Push-Location server
cargo update --workspace --offline
if ($LASTEXITCODE -ne 0) { throw 'cargo could not refresh Cargo.lock' }
Pop-Location

git add $cargoFile $androidFile server/Cargo.lock
git commit -m "Release v$version"
git tag -a "v$version" -m "v$version"
"Tagged v$version. Run 'task publish' to push it and start the release build."
