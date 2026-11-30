param(
    [Parameter(Mandatory = $true)]
    [string]$ServerDir
)

$ErrorActionPreference = "Stop"
$Repo = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$Hmod = Join-Path $Repo "dist\backpacks_lite.hmod"
$Mods = Join-Path $ServerDir "horizon-mods"

if (-not (Test-Path $Hmod)) {
    throw "falta $Hmod. Compile com cargo-horizon-mod no checkout do Horizon f1bb66f."
}
New-Item -ItemType Directory -Force -Path $Mods | Out-Null
Copy-Item $Hmod (Join-Path $Mods "backpacks_lite.hmod") -Force

$Lista = Join-Path $ServerDir "horizon-mods.txt"
$Linha = "mod.backpacks_lite:true"
if (Test-Path $Lista) {
    $texto = Get-Content $Lista -Raw
    if ($texto -notmatch "mod\.backpacks_lite:") {
        Add-Content $Lista $Linha
    }
} else {
    Set-Content $Lista $Linha
}

Write-Host "hmod copiado para $Mods"
