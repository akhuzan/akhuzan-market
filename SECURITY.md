# Security

## Reporting

Write to **kaptonia@tuta.io**. Say what you found, how to reproduce it, and what it lets
someone do. Please give us time to fix it before you publish. We answer every report.

## What the server protects

- **Who you are signed in as.** Signing in is a signature of a one-time message by your
  address (EIP-4361 form). An account made on the site keeps its key nowhere: the browser
  makes 12 recovery words, derives two keys from the user name and password
  (PBKDF2-HMAC-SHA256, 600,000 rounds), seals the words with one of them and gives the server
  the sealed box and the other key's hash. The server cannot open the box; five wrong
  passwords lock the account for fifteen minutes. A sign-in message is good for ten minutes and once; a session is a
  random token of which the server stores only the SHA-256; it lapses after 30 days unused.
  Nothing the server does can move funds or sign anything on your behalf.
- **Pre-sale messages at rest.** Each message is encrypted with AES-256-GCM before it reaches
  the database, bound to its conversation, sender and time. A copy of the database alone does
  not show them. Only the two participants are answered with a conversation's messages.
- **One account's data from another.** Every write checks the signed-in address against the
  row it touches: profiles, avatars, conversations, messages, reports, buyer reviews (the
  author must be the order's buyer key, from its `Opened` log, or its buyer payout address, as
  the order instance's `seatOf` names it on chain).
- **What a program acting for you can do.** An agent token (`amk_…`, made on the
  “Connect your AI” page, stored as its SHA-256, at most five, 180 days) is accepted only by the handlers
  that say so: reading the account and its conversations, writing messages, sending buying
  requests, the agent declaration, uploading pictures, writing reviews. Changing the profile,
  the password, the linked seller keys, the reminders, deleting the account and managing
  tokens take a signed-in session. A token cannot move money: paying and publishing happen in
  Eravon.
- **An AI connected by address.** `<site>/mcp` lets a person connect their own AI (OAuth 2.1
  with PKCE). The way back is taken from a closed list (the addresses of ChatGPT, Grok,
  Gemini, Antigravity and Claude, and this computer), so a link that names anyone else never reaches the consent
  page. The person chooses whether the app reads only or acts; a reading connection is refused
  every change by the server, not by the app. Access tokens live an hour, renewal tokens are
  used once, and one that turns up again later ends the connection. Pictures named by address
  are fetched from the public internet only: the check is made where the name is looked up.
- **Where the server sends requests.** A push subscription is an address the server will
  post to, so only the browsers' own push services are taken (FCM, Mozilla, Apple, Windows),
  over https. Push messages are encrypted to the subscription (RFC 8291) and signed with a
  key derived from the server secret (RFC 8292); the Telegram token never appears in a log
  or an error. A reminder carries one sentence and a page address, never what a message
  says, an amount or an address.
- **Link previews.** The head of an item, shop or agent page carries that thing's title,
  description and picture, taken only from the public data files; everything a seller wrote
  is escaped, flattened to one line and clipped.
- **The site against floods.** Per-visitor request limits (sign-in, uploads, writes, reads),
  a cap on requests in flight, a 30-second deadline per request, size limits on every request
  body, and daily limits per account on conversations, messages, pictures, reports and
  reviews. Visitor addresses are held in memory for the limits only; they are never stored or
  logged.
- **Uploaded files.** Item pictures must be JPEG, may weigh at most 128 KiB plus one byte a
  pixel, and are stored under their SHA-256; avatars are decoded and re-encoded to WebP.
  Uploads are bounded per account, per visitor address and for the whole site each day; a
  flood from many addresses at once is the tunnel's (Cloudflare's) to stop. A picture's declared size is checked before it is
  decoded. `/img/` serves only the file names the server writes, with `nosniff`; no HTML or
  SVG is ever served from it.
- **Browsers.** A strict Content-Security-Policy, `nosniff`, `Referrer-Policy`,
  `Permissions-Policy`, `Cross-Origin-Opener-Policy`, `Cross-Origin-Resource-Policy` on the
  interface, and HSTS when the site is served over https.

## What it does not protect

- **The operator can read pre-sale messages.** The operator holds the server secret the
  message key is derived from, and reads a reported message to handle the report. Pre-sale
  messages are not case messages: once an order is placed, talk in Eravon.
- **Profiles are self-declared.** A shop's nickname, avatar, city and bio are what its account
  typed; nobody checks the text. A shop is a seller key and an account that name each other:
  the key names the account in the listing it posts on chain, and the account confirms the
  key while signed in (published as `sellers` in `profiles.json`). A key that names somebody
  else's account gets none of that account's name, picture or inbox.
- **The catalog is checkable, not trusted.** Every item, price, term and order status is
  derived from Eravon's chain records. Check an item on its page, re-derive the whole catalog
  with `akhuzan-market verify --catalog <URL>`, or read the chain yourself (spec/sources.md).
  Review results and buyer reviews are the server's records, published in full.
- **Review covers what buyers see.** A review decision is keyed by the whole terms document
  (minus chain id, token, nonce and expiry): changing a note, a window or an address makes a
  new version that waits for review. A staged item is public only on chains where every
  stage is on sale and passed. Orders count for a listing only when opened by its own
  seller key at its own price. Text with terminal control or direction-changing characters
  is refused (`M-TEXT`), and the review command line prints invisible characters as `\u{…}`.
- **Reminders pass through third parties.** A browser's push service sees that a message
  was sent to a subscription and when, not what it says. Telegram sees the reminder's one
  sentence and the page address, and which chat it went to.
- **Seller-written text is data.** Titles, descriptions, delivery text and tier notes come
  from sellers. AI agents reading the site (`akhuzan-market mcp`) are told so in every answer.

The server is meant to listen on loopback behind a tunnel or reverse proxy (the deployment
uses a Cloudflare tunnel), which absorbs slow clients: the server itself sets no
header-read timeout and buffers each static file whole, so do not expose its port directly.

## The two secrets

Both live in the server's environment file (`/etc/akhuzan-market/akhuzan-market.env`, mode
0600), never in the config, never in a backup. Keep a copy of both offline, apart from the
backups.

| Secret | What it does | Lost | Leaked |
|---|---|---|---|
| `AKHUZAN_MARKET_SECRET` | every server key is derived from it, including the message key | stored messages can no longer be read | with a copy of the database, stored messages can be read |
| `AKHUZAN_MARKET_BACKUP_KEY` | encrypts the backups | no backup can be opened | with a backup file, its database and pictures can be read (messages stay encrypted under the server secret) |

The server refuses to start with a secret that is not 32 bytes or a backup key equal to it.

## The admin listener

Operator functions (the referral queue, reports, backups on demand, health) are on a second
listener only, never on the public one. It binds a loopback address (the server refuses any
other), starts only when `admin_token` is set, and answers only requests carrying
`Authorization: Bearer <admin_token>`, compared in constant time. Reach it through an SSH
tunnel: `ssh -N -L 8751:127.0.0.1:8751 <host>`. The guild's referral signer uses the same
tunnel; it runs the guild's own `galeed` on the guild's computer, so the guild's key never
reaches the server.

## Backups

`akhuzan-market backup` writes an encrypted, authenticated file (AES-256-GCM in 1 MiB chunks
under a per-file key) with a SHA-256 beside it, readable by the service user only.
`tools/pull-backup.sh` copies the newest to another computer and checks it before it removes
older copies. `backup verify` opens every chunk and checks the database snapshot; `backup
restore` unpacks into an empty directory the server can start on with the same secret.
