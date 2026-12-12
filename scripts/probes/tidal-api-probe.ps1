# <wtl> project: orca | file: scripts/probes/tidal-api-probe.ps1 | author: watchthelight </wtl>
<#
Live check of the TIDAL catalog API with a third-party developer app.

  pwsh -NoProfile -File scripts/probes/tidal-api-probe.ps1 [-Query "subwoofer lullaby c418"] [-Country US]

What it does: asks for a client-credentials token, searches for a track, reads the first hits with
their ISRCs, then looks each ISRC back up through GET /tracks?filter[isrc]=. Nothing is written
anywhere and no user account is touched; client credentials only see the public catalog.

Credentials come from a DPAPI-protected file that only this Windows user can decrypt:
  %LOCALAPPDATA%\orca-dev\tidal-app.clixml   (properties: client_id, client_secret as SecureString)
The token and the secret are never printed.
#>
param(
    [string]$Query = 'subwoofer lullaby c418',
    [string]$Country = 'US',
    [int]$Take = 5
)

$ErrorActionPreference = 'Stop'
$credPath = Join-Path $env:LOCALAPPDATA 'orca-dev\tidal-app.clixml'
if (-not (Test-Path $credPath)) { throw "no credentials at $credPath" }
$cred = Import-Clixml $credPath
$secret = [System.Net.NetworkCredential]::new('', $cred.client_secret).Password
$basic = [Convert]::ToBase64String([Text.Encoding]::ASCII.GetBytes("$($cred.client_id):$secret"))

$api = 'https://openapi.tidal.com/v2'
$sw = [Diagnostics.Stopwatch]::StartNew()
$tok = Invoke-RestMethod -Method Post -Uri 'https://auth.tidal.com/v1/oauth2/token' `
    -Headers @{ Authorization = "Basic $basic" } -Body @{ grant_type = 'client_credentials' }
"token: type=$($tok.token_type) expires_in=$($tok.expires_in)s scope='$($tok.scope)' in $($sw.ElapsedMilliseconds) ms"
$headers = @{ Authorization = "Bearer $($tok.access_token)"; Accept = 'application/vnd.api+json' }

function Get-Api([string]$PathAndQuery) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $resp = Invoke-WebRequest -Uri "$api$PathAndQuery" -Headers $headers -SkipHttpErrorCheck
    $rate = @($resp.Headers.GetEnumerator() | Where-Object { $_.Key -match 'rate|retry' } |
        ForEach-Object { "$($_.Key)=$($_.Value -join ',')" }) -join ' '
    "  GET $PathAndQuery -> $($resp.StatusCode) in $($sw.ElapsedMilliseconds) ms $rate" | Write-Host
    # The vnd.api+json media type comes back as bytes, not as a string.
    $text = if ($resp.Content -is [byte[]]) { [Text.Encoding]::UTF8.GetString($resp.Content) } else { [string]$resp.Content }
    if ($resp.StatusCode -ne 200) { $text.Substring(0, [Math]::Min(400, $text.Length)) | Write-Host; return $null }
    $text | ConvertFrom-Json -Depth 30
}

function Format-Track($t, $included) {
    $a = $t.attributes
    $artistIds = @($t.relationships.artists.data | ForEach-Object { $_.id })
    $albumIds = @($t.relationships.albums.data | ForEach-Object { $_.id })
    $artists = @($included | Where-Object { $_.type -eq 'artists' -and $artistIds -contains $_.id } | ForEach-Object { $_.attributes.name }) -join ', '
    $albums = @($included | Where-Object { $_.type -eq 'albums' -and $albumIds -contains $_.id } | ForEach-Object { $_.attributes.title }) -join ' | '
    "    id=$($t.id) isrc=$($a.isrc) dur=$($a.duration) explicit=$($a.explicit) title='$($a.title)' version='$($a.version)' artists='$artists' albums='$albums' tags=$($a.mediaTags -join '+')"
}

"search: '$Query' ($Country)"
$q = [uri]::EscapeDataString($Query)
$s = Get-Api "/searchResults?filter%5Bquery%5D=$q&countryCode=$Country&include=tracks"
$hits = @()
if ($s) {
    # Relevance order lives in the relationship linkage. The included array is not in that order.
    $ranked = @(@($s.data)[0].relationships.tracks.data | ForEach-Object { $_.id })
    $hits = @($ranked | Select-Object -First $Take)
    "  track hits returned: $($ranked.Count) (included array holds $(@($s.included | Where-Object { $_.type -eq 'tracks' }).Count))"
}
if ($hits.Count -gt 0) {
    $ids = $hits -join ','
    "top $($hits.Count) by relevance (with artists and albums):"
    $t = Get-Api "/tracks?filter%5Bid%5D=$ids&countryCode=$Country&include=artists,albums"
    if ($t) { foreach ($id in $hits) { $x = @($t.data | Where-Object { $_.id -eq $id })[0]; if ($x) { Format-Track $x $t.included } } }

    $isrc = @($t.data | ForEach-Object { $_.attributes.isrc } | Where-Object { $_ } | Select-Object -Unique)
    if ($isrc.Count -gt 0) {
        "single ISRC lookup ($($isrc[0])):"
        $one = Get-Api "/tracks?filter%5Bisrc%5D=$($isrc[0])&countryCode=$Country&include=artists,albums"
        if ($one) { "  recordings carrying this ISRC: $($one.data.Count)"; foreach ($x in $one.data) { Format-Track $x $one.included } }
        if ($isrc.Count -gt 1) {
            "batched ISRC lookup ($($isrc.Count) codes):"
            $many = Get-Api "/tracks?filter%5Bisrc%5D=$($isrc -join ',')&countryCode=$Country"
            if ($many) { "  tracks returned: $($many.data.Count)" }
        }
    }
    "artwork for the first hit's album:"
    $alb = @($t.data[0].relationships.albums.data)[0].id
    if ($alb) {
        $ar = Get-Api "/albums/$alb`?countryCode=$Country&include=coverArt"
        if ($ar) {
            $art = @($ar.included | Where-Object { $_.type -eq 'artworks' })[0]
            if ($art) {
                $sizes = @($art.attributes.files | ForEach-Object { "$($_.meta.width)x$($_.meta.height)" }) -join ' '
                "    artwork id=$($art.id) mediaType=$($art.attributes.mediaType) sizes: $sizes"
                "    host: $(([uri]$art.attributes.files[0].href).Host)"
            } else { "    no artwork resource included" }
        }
    }
}
