# <wtl> project: orca | file: scripts/probes/tidal-playlist-probe.ps1 | author: watchthelight </wtl>
<#
Live check of a second way to make the TIDAL desktop app start one exact track: put the track into
a playlist of the listener through TIDAL's official API and open the playlist's link.

  $env:ORCA_TIDAL_CLIENT_ID = '<the app's client id>'
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/tidal-playlist-probe.ps1 `
      -First 488529272 -Second 488529247

What it does, in order:
  1. Opens TIDAL's sign-in page in the browser of whoever sits at the machine and asks for the
     scopes playlists.read and playlists.write (authorization code with PKCE, answer on
     127.0.0.1:43118, no client secret). The tokens stay in this process and are never printed
     or stored. Orca's own kept sign-in is not read and not changed.
  2. Creates one unlisted playlist in that account and puts track -First into it.
  3. Opens tidal://playlist/<id>?play=true and logs what the player publishes for -WatchSeconds.
  4. Takes the track out, puts -Second in, opens the link again and logs again. This is the
     question the route stands on: does the desktop app play the new content or the old?
  5. Pauses the player and deletes the playlist.

It makes TIDAL audible: set both players to 1 percent first (scripts/probes/app-audio.ps1). It does
not put back the track that played before. No other Orca sign-in may be waiting on port 43118.
#>
param(
    [Parameter(Mandatory = $true)][string]$First,
    [Parameter(Mandatory = $true)][string]$Second,
    [string]$Country = 'US',
    [double]$WatchSeconds = 8,
    [int]$SignInSeconds = 180,
    [int]$SettleMs = 0
)

$ErrorActionPreference = 'Stop'
$clientId = "$env:ORCA_TIDAL_CLIENT_ID".Trim()
if (-not $clientId) { throw 'set ORCA_TIDAL_CLIENT_ID first' }
$redirect = 'http://127.0.0.1:43118/callback'
$api = 'https://openapi.tidal.com/v2'
$media = 'application/vnd.api+json'

Add-Type -AssemblyName System.Net.Http
Add-Type -AssemblyName System.Web
Add-Type -AssemblyName System.Runtime.WindowsRuntime

function Base64Url([byte[]]$bytes) {
    [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')
}
function RandomText([int]$count) {
    $bytes = New-Object byte[] $count
    $rng = [Security.Cryptography.RandomNumberGenerator]::Create()
    $rng.GetBytes($bytes)
    $rng.Dispose()
    Base64Url $bytes
}

# --- the player, through the Windows media controls -------------------------------------------
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
        $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($op, [Type]$t) {
    $task = $asTaskGeneric.MakeGenericMethod($t).Invoke($null, @($op))
    $task.Wait(5000) | Out-Null
    $task.Result
}
[void][Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
$mgrType = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]
$mgr = Await ($mgrType::RequestAsync()) $mgrType
$session = $null
foreach ($s in $mgr.GetSessions()) { if ($s.SourceAppUserModelId -like '*TIDAL*') { $session = $s; break } }
if (-not $session) { 'no TIDAL session: start the TIDAL desktop app first'; exit 2 }
function Shown {
    $mp = Await ($session.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
    $title = if ($mp) { "$($mp.Title) / $($mp.Artist)" } else { '' }
    "$($session.GetPlaybackInfo().PlaybackStatus) | $title"
}
function Watch([string]$label, [string]$uri) {
    "[$label] before: $(Shown)"
    $sw = [Diagnostics.Stopwatch]::StartNew()
    Start-Process $uri
    $last = ''
    while ($sw.Elapsed.TotalSeconds -lt $WatchSeconds) {
        $now = Shown
        if ($now -ne $last) { "[$label] {0,6} ms  {1}" -f $sw.ElapsedMilliseconds, $now; $last = $now }
        Start-Sleep -Milliseconds 40
    }
}

# --- sign-in: authorization code with PKCE, answer on loopback ---------------------------------
$verifier = RandomText 48
$sha = [Security.Cryptography.SHA256]::Create()
$challenge = Base64Url ($sha.ComputeHash([Text.Encoding]::ASCII.GetBytes($verifier)))
$sha.Dispose()
$state = RandomText 16
$query = [System.Web.HttpUtility]::ParseQueryString('')
$query['response_type'] = 'code'
$query['client_id'] = $clientId
$query['redirect_uri'] = $redirect
$query['scope'] = 'playlists.read playlists.write'
$query['code_challenge_method'] = 'S256'
$query['code_challenge'] = $challenge
$query['state'] = $state

$listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 43118)
$listener.Start()
$code = $null
try {
    Start-Process ("https://login.tidal.com/authorize?" + $query.ToString())
    "waiting up to $SignInSeconds s for the answer from the browser"
    $deadline = (Get-Date).AddSeconds($SignInSeconds)
    while (-not $code -and (Get-Date) -lt $deadline) {
        if (-not $listener.Pending()) { Start-Sleep -Milliseconds 100; continue }
        $client = $listener.AcceptTcpClient()
        try {
            $stream = $client.GetStream()
            $stream.ReadTimeout = 3000
            $reader = New-Object IO.StreamReader($stream, [Text.Encoding]::ASCII)
            $line = $reader.ReadLine()
            $answer = 'Not the answer this check waits for.'
            if ($line -match '^GET (/callback\?\S*) HTTP/') {
                $got = [System.Web.HttpUtility]::ParseQueryString(([Uri]("http://127.0.0.1$($Matches[1])")).Query)
                if ($got['state'] -eq $state -and $got['code']) {
                    $code = $got['code']
                    $answer = 'Done. This tab can be closed.'
                }
                elseif ($got['error']) {
                    "the sign-in page answered: $($got['error']) $($got['error_description'])"
                    $answer = 'The sign-in was refused. This tab can be closed.'
                    $deadline = Get-Date
                }
            }
            $body = [Text.Encoding]::ASCII.GetBytes($answer)
            $head = "HTTP/1.1 200 OK`r`nContent-Type: text/plain`r`nContent-Length: $($body.Length)`r`nConnection: close`r`n`r`n"
            $headBytes = [Text.Encoding]::ASCII.GetBytes($head)
            $stream.Write($headBytes, 0, $headBytes.Length)
            $stream.Write($body, 0, $body.Length)
            $stream.Flush()
        }
        catch { }
        finally { $client.Close() }
    }
}
finally { $listener.Stop() }
if (-not $code) { 'no sign-in came back; nothing was created'; exit 3 }

$http = New-Object System.Net.Http.HttpClient
$http.Timeout = [TimeSpan]::FromSeconds(30)
$form = New-Object 'System.Collections.Generic.Dictionary[string,string]'
$form['grant_type'] = 'authorization_code'
$form['client_id'] = $clientId
$form['code'] = $code
$form['redirect_uri'] = $redirect
$form['code_verifier'] = $verifier
$reply = $http.PostAsync('https://auth.tidal.com/v1/oauth2/token', (New-Object System.Net.Http.FormUrlEncodedContent($form))).Result
$text = $reply.Content.ReadAsStringAsync().Result
if (-not $reply.IsSuccessStatusCode) {
    $why = try { ($text | ConvertFrom-Json).error_description } catch { '' }
    "token trade failed: $([int]$reply.StatusCode) $why"
    exit 4
}
$granted = $text | ConvertFrom-Json
$token = $granted.access_token
"signed in; scopes granted: $($granted.scope)"

# One call to the API. Returns the status and the parsed body. Never prints the token.
function Call([string]$method, [string]$path, $body) {
    $sep = if ($path.Contains('?')) { '&' } else { '?' }
    $request = New-Object System.Net.Http.HttpRequestMessage((New-Object System.Net.Http.HttpMethod($method)), "$api$path${sep}countryCode=$Country")
    $request.Headers.Authorization = New-Object System.Net.Http.Headers.AuthenticationHeaderValue('Bearer', $token)
    [void]$request.Headers.Accept.ParseAdd($media)
    if ($null -ne $body) {
        $json = $body | ConvertTo-Json -Depth 8 -Compress
        $request.Content = New-Object System.Net.Http.StringContent($json, [Text.Encoding]::UTF8)
        $request.Content.Headers.ContentType = [System.Net.Http.Headers.MediaTypeHeaderValue]::Parse($media)
    }
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $answer = $http.SendAsync($request).Result
    $raw = $answer.Content.ReadAsStringAsync().Result
    $parsed = $null
    if ($raw) { try { $parsed = $raw | ConvertFrom-Json } catch { } }
    $detail = ''
    if (-not $answer.IsSuccessStatusCode -and $parsed -and $parsed.errors) {
        $detail = ' ' + (($parsed.errors | ForEach-Object { "$($_.code) $($_.detail)" }) -join '; ')
    }
    "  $method $path -> $([int]$answer.StatusCode) in $($sw.ElapsedMilliseconds) ms$detail" | Write-Host
    [pscustomobject]@{ Status = [int]$answer.StatusCode; Body = $parsed }
}

$playlist = $null
try {
    $made = Call 'POST' '/playlists' @{ data = @{ type = 'playlists'; attributes = @{ name = 'Orca probe'; description = 'Made by a test of Orca. Safe to delete.'; accessType = 'UNLISTED' } } }
    if ($made.Status -ne 201 -or -not $made.Body.data.id) { 'the playlist was not created'; exit 5 }
    $playlist = $made.Body.data.id
    "playlist made, access type $($made.Body.data.attributes.accessType)"

    $added = Call 'POST' "/playlists/$playlist/relationships/items" @{ data = @(@{ id = $First; type = 'tracks' }) }
    $itemId = if ($added.Body.data) { @($added.Body.data)[0].meta.itemId } else { $null }
    if ($SettleMs -gt 0) { Start-Sleep -Milliseconds $SettleMs }
    Watch 'first' "tidal://playlist/$playlist`?play=true"

    if ($itemId) {
        [void](Call 'DELETE' "/playlists/$playlist/relationships/items" @{ data = @(@{ id = $First; type = 'tracks'; meta = @{ itemId = $itemId } }) })
    }
    else { '  no item id came back for the first track, so it stays in the playlist' }
    [void](Call 'POST' "/playlists/$playlist/relationships/items" @{ data = @(@{ id = $Second; type = 'tracks' }) })
    $listed = Call 'GET' "/playlists/$playlist/relationships/items" $null
    if ($listed.Body.data) { "  the API lists: " + ((@($listed.Body.data) | ForEach-Object { $_.id }) -join ', ') }
    if ($SettleMs -gt 0) { Start-Sleep -Milliseconds $SettleMs }
    Watch 'second' "tidal://playlist/$playlist`?play=true"
}
finally {
    try { [void](Await ($session.TryPauseAsync()) ([bool])) } catch { }
    if ($playlist) { [void](Call 'DELETE' "/playlists/$playlist" $null) }
    $http.Dispose()
    "end: $(Shown)"
}
