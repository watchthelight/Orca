<!-- <wtl> project: orca | file: docs/decisions/0031-liminal-in-chrome.md | author: watchthelight </wtl> -->
# 0031. Use an existing Chrome sign-in for Liminal

On 2026-12-19 the owner asked to use the Liminal sign-in in the
listener's regular Google Chrome profile. This extends decision 0027
for Liminal only. Keep the separate window as the default.

Offer this choice in Profile on Windows with Google Chrome 144 or later.
Read the executable version first. Only on a press read Chrome's
DevToolsActivePort and request its
[approval](https://developer.chrome.com/blog/chrome-devtools-mcp-debug-your-browser-session).
Use one loopback connection for that choice. Do not retry a refused
connection in the background or save the choice across launches.

The owner also asked for a launch without changing Chrome settings.
When regular Chrome advertises no endpoint, launch the verified Chrome
executable with a separate, persistent liminal-chrome data directory
and a browser-selected loopback port. Chrome
[ignores debugging switches on the default data directory](https://developer.chrome.com/blog/remote-debugging-port).
The listener signs in once there. Never copy the regular browser
profile. A declined connection ends the attempt.

Open one new tab for Liminal. Attach only to that tab. Use the reader
from 0027 on the site's own top-level page. Never list the listener's
tabs, look at browser credentials or page storage, or close, restart
or minimize Chrome. Drop the connection on sign-out or disconnect.
Changing sources requires separate consent to share a name and picture.
