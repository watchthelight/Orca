#!/usr/bin/env bash
# <wtl> project: orca | file: scripts/probes/client-id-known.sh | author: watchthelight </wtl>
# Asks Spotify's token endpoint whether it knows the client id in ORCA_SPOTIFY_CLIENT_ID, without
# signing anybody in. It trades a made-up code, which can only be refused, and reads the refusal:
# "invalid_grant" means the id is known and the code was not, "invalid_client" means the id is
# not known. A made-up id is asked too, for comparison. No secret is involved and the id is not
# printed.
#
# It says nothing about the redirect address or the app's user list. Those show only when a
# person signs in. TIDAL's token endpoint gives one answer for a right and a wrong id, so there
# is no such check for TIDAL.
set -u
: "${ORCA_SPOTIFY_CLIENT_ID:?set ORCA_SPOTIFY_CLIENT_ID first}"
ask() {
  curl -s --max-time 20 -X POST https://accounts.spotify.com/api/token \
    --data-urlencode grant_type=authorization_code \
    --data-urlencode code=not-a-code \
    --data-urlencode redirect_uri=http://127.0.0.1:43117/callback \
    --data-urlencode "client_id=$1" \
    --data-urlencode code_verifier=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
}
echo "the configured id: $(ask "$ORCA_SPOTIFY_CLIENT_ID")"
echo "a made-up id:      $(ask 00000000000000000000000000000000)"
