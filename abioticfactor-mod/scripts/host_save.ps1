# Host an Abiotic Factor save as a LAN game via the running mod control plane.
# Usage: rig -p modforge task abioticfactor-host -- -Save latest -MaxPlayers 6
[CmdletBinding()]
param (
    [string]$Save = "latest",
    [int]$MaxPlayers = 6,
    [int]$Port = 31260
)

$ErrorActionPreference = "Stop"
$WorldsDir = Join-Path $env:LOCALAPPDATA "AbioticFactor\Saved\SaveGames\76561197960286790\Worlds"

function Invoke-ModOp([string]$Op, [hashtable]$OpArgs, [int]$TimeoutSec = 10) {
    $body = @{ op = $Op; args = $OpArgs } | ConvertTo-Json -Compress -Depth 4
    Invoke-RestMethod -Uri "http://127.0.0.1:$Port/debug" -Method Post -Body $body -ContentType "application/json" -TimeoutSec $TimeoutSec
}

if ($Save -eq "latest") {
    $latest = Get-ChildItem $WorldsDir -Directory | Sort-Object { (Get-Item (Join-Path $_.FullName "WorldSave_MetaData.sav")).LastWriteTime } -Descending | Select-Object -First 1
    if ($null -eq $latest) { throw "no world saves under $WorldsDir" }
    $Save = $latest.Name
}
if (-not (Test-Path (Join-Path $WorldsDir $Save))) { throw "world save '$Save' not found under $WorldsDir" }

$deadline = (Get-Date).AddSeconds(120)
while ((Get-Date) -lt $deadline) {
    try {
        if ((Invoke-ModOp "resolve_selector" @{ selector = "first_class:W_MainMenu_ContinueGame_C" }).ok -eq $true) { break }
    } catch {}
    Start-Sleep -Seconds 2
}

$null = Invoke-ModOp "host.splash" @{}
$deadline = (Get-Date).AddSeconds(120)
while ($true) {
    $r = Invoke-ModOp "host.saved_world" @{ save = $Save; max_players = $MaxPlayers }
    if ($r.ok -eq $true) { break }
    if ("$($r.error)" -notmatch "login|player controller" -or (Get-Date) -ge $deadline) {
        throw "host.saved_world failed: $($r | ConvertTo-Json -Compress)"
    }
    Start-Sleep -Seconds 3
}

$deadline = (Get-Date).AddSeconds(180)
while ((Get-Date) -lt $deadline) {
    try {
        if ((Invoke-ModOp "resolve_selector" @{ selector = "first_class:Abiotic_PlayerCharacter_C" }).ok -eq $true) {
            Write-Host "[host] '$Save' hosted on LAN; player character present"
            exit 0
        }
    } catch {}
    Start-Sleep -Seconds 3
}
throw "no player character after 180s"
