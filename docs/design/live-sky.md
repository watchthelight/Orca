<!-- <wtl> project: orca | file: docs/design/live-sky.md | author: watchthelight </wtl> -->
# The live sky

Sunrise, the warm light behind the window, follows the real sun. Through the day it is bright and
warm; as the sun nears the horizon it turns hard orange and red; after sunset it falls through
violet and deep blue to near dark, and climbs back at dawn. It is Orca's own take on a sun-aware
wallpaper, in the colours Orca already uses.

## How the sun is found

`lib/sun.ts` works out the sun's elevation and azimuth from the moment and a place, using NOAA's
own solar equations (a United States government work, in the public domain; written out from the
formulas, not copied). It reads the instant in UTC and takes a longitude, so the device's time
zone never changes the answer. It is good to about a hundredth of a degree, far finer than the sky
needs.

The place is the listener's own latitude and longitude, asked for once with their yes and kept on
the computer. It is used only here, to place the sun, and is never sent anywhere. See the privacy
policy. Without a place the sky holds the daytime Sunrise it always had.

## How the colour is chosen

`lib/sky.ts` keeps a short list of anchor skies, each tied to a sun elevation on the same scale the
twilight bands use: 0 at the horizon, -6 civil, -12 nautical, -18 astronomical. For a given
elevation it finds the two anchors the sun falls between and mixes them in Oklab, so the ramp stays
even and never greys in the middle. The horizon anchor is the aggressive one: apricot over orange
over red into magenta. Below the civil band the foreground turns pale, as it does over bright
artwork, so text and controls stay legible.

The sky only shows when the window is in Sunrise. While a Pod plays and the artwork fills the
background, the artwork environment wins, as before.

## Updating

The carrier element's colour variables are registered so a change animates, and the sky is
recomputed on a slow timer and when the window wakes. There is nothing to animate frame by frame.

## Where it is turned on

In Settings, under Sky, and on a page of the intro ("Follow the sun"), since 1.8.3. Both have
the same button, "Use my location", and the same promise beside it: Windows gives Orca the
latitude and longitude once, when the button is pressed; they stay on this computer and are
never sent anywhere. Nothing is asked of Windows before the button is pressed, and the sky
stays off for whoever leaves the page without pressing it.

Somebody new sees the page with the rest of the intro, before the page about privacy. Somebody
who finished an earlier intro sees this page alone, once, on the first start of 1.8.3 or later
(`lib/intro.ts`, `lib/intro.test.ts`): the old intro could not have asked them. When Windows
gives no place, the page says so and points at Settings, which has a field for a place; the
intro page has none (`src/strings/strings.test.ts`).

Not tested: a real answer from Windows' location service. The test machine has none, so the
button was only seen to fail there and in the laboratory, with the line for it.
