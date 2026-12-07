# Verify the release archive and exercise its CLI with the bundled project.
param([string]$PackageDirectory = (Join-Path $PSScriptRoot '../dist'))
$ErrorActionPreference = 'Stop'

$archives = @(Get-ChildItem -LiteralPath $PackageDirectory -Filter 'Open-BIM-*-windows-x86_64.zip' -File)
if ($archives.Count -ne 1) { throw 'Expected exactly one Windows x86_64 ZIP' }
$archive = $archives[0]
$hash = (Get-FileHash -LiteralPath $archive.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
$checksum = (Get-Content -LiteralPath "$($archive.FullName).sha256" -Raw).TrimEnd()
if ($checksum -cne "$hash  $($archive.Name)") { throw 'Invalid Windows ZIP checksum' }

$testRoot = Join-Path ([IO.Path]::GetTempPath()) ('Open BIM проверка ' + [guid]::NewGuid().ToString('N'))
try {
    Expand-Archive -LiteralPath $archive.FullName -DestinationPath $testRoot
    $app = Join-Path $testRoot 'Open BIM'
    foreach ($file in @('Open BIM.exe', 'open-bim-release.exe', 'open-bim-synthetic.exe', 'BUILD.txt', 'examples/steel-release.obim')) {
        if (!(Test-Path -LiteralPath (Join-Path $app $file) -PathType Leaf)) {
            throw "Missing file in the Windows ZIP: $file"
        }
    }
    $output = Join-Path $testRoot 'Выпуск'
    & (Join-Path $app 'open-bim-release.exe') (Join-Path $app 'examples/steel-release.obim') $output --auto-assemblies
    if ($LASTEXITCODE -ne 0) { throw "Packaged release command failed: $LASTEXITCODE" }
    $parts = Get-Item -LiteralPath (Join-Path $output 'ведомость-деталей.csv')
    if ($parts.Length -eq 0) { throw 'Packaged release command produced an empty parts list' }
} finally {
    if (Test-Path -LiteralPath $testRoot) { Remove-Item -LiteralPath $testRoot -Recurse -Force }
}
