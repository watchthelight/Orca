<!-- <wtl> project: orca | file: docs/decisions/0014-friends-presence-and-listed-pods.md | author: watchthelight </wtl> -->
# 0014: Friends, online status and listed Pods

Status: accepted, for 1.5.0. On the owner's word of 2026-12-13:

> "in 1.5.0, plan to add an option to show whether you're online or not to your Orca friends,
> add a friendship system, add friendship statistics and listening hours together, add a way to
> "like" the songs via Orca that carries into their respective platforms. The auto updater should
> prompt the user "Updating will end the current pod. Are you sure?". When you click Join a Pod,
> it should show who already is hosting a pod, so you can request to join. Users opt in to this
> though."

and his answers of the same day: friends are made in a shared Pod or with a friend code; a
listed Pod can be seen by anyone using Orca; the report service keeps a name, a color and a
picture.

## Who someone is

Orca has no accounts and keeps it that way. Each copy makes an Orca id the first time it needs
one: an Ed25519 key pair, the private half in the Windows Credential Manager (entry `Orca`, user
`orca-identity`), never leaving the computer. The public half, 64 hex characters, is the id.
"Forget my Orca id" in Settings deletes it, everything the service holds about it and the
counts of time together.

In a Pod each side tells the others its id in its profile (`Profile::orca_id`, optional, so
1.4 copies ignore it). That is how a friend request is offered in a Pod and how time together
is counted.

## The service

Everything that needs a server goes to the report service, `api.orca.watchthelight.org`. A
request about a person carries `Authorization: Orca <id>.<unix seconds>.<signature>`, the
signature over `orca/1 api`, the method, the path, the time and the SHA-256 of the body, each on
its own line. The service turns down a time more than five minutes off and a bad signature. No
password, cookie or token exists.

What the service keeps, per id, and only from a copy that turned the feature on:

| What | When | How long |
|---|---|---|
| name, avatar color, picture (WebP, 64 KB at most) | the person uses friends, online status or a listed Pod | until they forget their id, or a year after their last visit |
| online until (now plus 150 s) | "Show friends when I am online" is on and Orca runs | it lapses by itself |
| friend codes | the person asks for one | a day |
| friend requests and friendships | the people make them | until one side ends them |
| a listed Pod: its invitation, the number of people, the host's service | "List my Pod under Join a Pod" is on and a Pod is open | it lapses 150 s after the last renewal, and goes when the Pod ends |

Statistics (hours and Pods together, tracks played together, first and last time) are counted
by each copy for itself and stay on the computer. The service never learns what anyone listens
to.

## Friends

- A friend code is eight letters, good for a day; whoever has it can ask to be friends.
- In a Pod, the menu of a person who has an Orca id offers "Add friend".
- A request waits until the other side accepts or declines. Either side can end a friendship.
- Friends see each other's name, color and picture, whether the other is online (only when the
  other turned it on), and whether the other is hosting a Pod.

## Listed Pods

A host who turns on "List my Pod under Join a Pod" puts the Pod on a list that anyone using Orca
can see: the host's name, color and picture, the host's service and how many seats are taken.
While listed, every join asks the host first, also with the link, so nobody gets in without the
host's yes. Someone who asks to join gets the invitation from the service and dials the host as
with any link; the host sees the usual question with the four digits.

## Likes

A heart beside the artist of the playing track likes it on the person's own service
through its web API (`crates/catalog/src/library.rs`), on their press only. It needs the library
scopes of the sign-in. From 1.5.0 both sign-ins ask for them: Spotify takes any of its scopes, and the
owner checked on 2026-12-13 that TIDAL's dashboard allows `collection.read`, `collection.write`,
`playlists.read` and `playlists.write` for Orca. A sign-in kept from before has to be made again.

## Updates during a Pod

Installing an update ends the Pod. Orca asks first: "Updating will end the current Pod. Are you
sure?"

## What is not done

- No list of strangers who are online: online status goes to friends only.
- No messages between people beyond friend requests and join requests.
- Nothing about what is played is sent to the service.

## Host approval update (2026-12-20)

The [Pod admission change](../../TODO.md#pod-admission) replaces the
earlier approval rules. Each host starts with approval on. The host can
turn it off for new joins by code or link, including a listed Pod's link.
See [invitations](../architecture/invitations.md).
