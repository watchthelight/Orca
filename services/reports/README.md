<!-- <wtl> project: orca | file: services/reports/README.md | author: watchthelight </wtl> -->
# Report service

`https://api.orca.watchthelight.org`, a Cloudflare Worker. It receives the three reports a
listener can choose to send from Orca, and nothing else
(docs/decisions/0012-reports-a-listener-sends.md):

| Path | Sent when | Kept |
| --- | --- | --- |
| `POST /v1/logs` | the listener presses Send in "Send logs" | R2 bucket `orca-reports`, 90 days, and an email to the owner |
| `POST /v1/crash` | the listener presses Send in the crash window | the same |
| `POST /v1/usage` | at most once a day, only after the listener switched usage counts on | D1 database `orca-usage`, 400 days |

It also hands out the night sky's finer maps (docs/design/milky-way.md), read-only, from the R2
bucket `orca-sky`: `GET /v1/sky/1/glow-8k.bin` and `GET /v1/sky/1/glow-16k.bin`. Only whole
files; nothing is written or kept for them.

What the service never keeps: IP addresses, headers, cookies, or any id for a computer or a
person. The address of a request is the key of the rate limit (ten reports a minute) and is
written nowhere. A report holds a reply address only when the listener typed one.

## Deploying

Putting this on the internet is the owner's decision each time. It needs the account token
`orca-reports` (Workers Scripts Edit, D1 Edit, Workers R2 Storage Edit, Account Settings Read,
and on the zone `watchthelight.org` Workers Routes Edit and Zone Read) in `CLOUDFLARE_API_TOKEN`,
and the account id in `CLOUDFLARE_ACCOUNT_ID`.

```sh
cd services/reports
pnpm dlx wrangler@4 r2 bucket create orca-reports
pnpm dlx wrangler@4 r2 bucket lifecycle add orca-reports keep-90-days --expire-days 90
pnpm dlx wrangler@4 r2 bucket create orca-sky
pnpm dlx wrangler@4 r2 object put orca-sky/glow-8k.bin --file <built>/glow-8k.bin --remote
pnpm dlx wrangler@4 r2 object put orca-sky/glow-16k.bin --file <built>/glow-16k.bin --remote
pnpm dlx wrangler@4 d1 create orca-usage        # put the id into wrangler.jsonc
pnpm dlx wrangler@4 d1 migrations apply orca-usage --remote
pnpm dlx wrangler@4 secret put NOTIFY_TO        # a destination address verified in Email Routing
pnpm dlx wrangler@4 deploy
```

## Trying it locally

```sh
pnpm dlx wrangler@4 d1 migrations apply orca-usage --local
pnpm dlx wrangler@4 dev
```

Locally the email is written to the console, and R2 and D1 live under `.wrangler/`.

## Short links

`PUT /v1/links/<64 hex>` keeps a sealed invitation (at most 512 bytes) for a day; `POST /v1/links/<64 hex>/take` hands it over once and deletes it in the same statement. The table is `links` in the `orca-usage` database (`migrations/0002_links.sql`); the hourly run deletes what is past its day. Neither route can read what it keeps: the id is a hash of the link's token and the bytes are sealed with a key made from it (docs/decisions/0006-invitations-without-a-server.md, "Short links").
