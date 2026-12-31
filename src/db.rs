//! SQLite storage. One writer connection, a small pool of readers, WAL mode.
//!
//! The schema grows by appending to `MIGRATIONS`; `PRAGMA user_version` records how many
//! have run. Never edit a migration that has shipped: add a new one.

use anyhow::{anyhow, Context, Result};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};
use tokio::sync::Semaphore;

/// Schema steps, applied in order, each in its own transaction.
pub const MIGRATIONS: &[&str] = &[
    r#"
CREATE TABLE accounts (
  address    TEXT    PRIMARY KEY,
  nickname   TEXT    NOT NULL DEFAULT '',
  bio        TEXT    NOT NULL DEFAULT '',
  city       TEXT    NOT NULL DEFAULT '',
  avatar     TEXT,
  created_at INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE auth_nonces (
  nonce      TEXT    PRIMARY KEY,
  address    TEXT    NOT NULL,
  message    TEXT    NOT NULL,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX auth_nonces_expiry ON auth_nonces (expires_at);

CREATE TABLE sessions (
  token_hash BLOB    PRIMARY KEY,
  address    TEXT    NOT NULL,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX sessions_expiry ON sessions (expires_at);

CREATE TABLE images (
  sha        TEXT    PRIMARY KEY,
  account    TEXT    NOT NULL,
  w          INTEGER NOT NULL,
  h          INTEGER NOT NULL,
  bytes      INTEGER NOT NULL,
  created_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX images_account ON images (account, created_at);

-- Filled by the chain indexer: one row per market item.
CREATE TABLE items (
  id        TEXT    PRIMARY KEY,
  seller    TEXT    NOT NULL,
  account   TEXT,
  title     TEXT    NOT NULL DEFAULT '',
  image_sha TEXT,
  on_sale   INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

CREATE TABLE conversations (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  item       TEXT    NOT NULL,
  buyer      TEXT    NOT NULL,
  seller     TEXT    NOT NULL,
  created_at INTEGER NOT NULL,
  last_at    INTEGER NOT NULL,
  UNIQUE (item, buyer)
);
CREATE INDEX conversations_buyer ON conversations (buyer, created_at);
CREATE INDEX conversations_seller ON conversations (seller);

CREATE TABLE messages (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  conversation INTEGER NOT NULL REFERENCES conversations (id),
  sender       TEXT    NOT NULL,
  created_at   INTEGER NOT NULL,
  nonce        BLOB    NOT NULL,
  body         BLOB    NOT NULL,
  read_at      INTEGER
);
CREATE INDEX messages_conversation ON messages (conversation, id);
CREATE INDEX messages_sender ON messages (sender, created_at);

CREATE TABLE reports (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  reporter   TEXT    NOT NULL,
  kind       TEXT    NOT NULL,
  target     TEXT    NOT NULL,
  reason     TEXT    NOT NULL,
  note       TEXT    NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL
);
"#,
    r#"
-- The chain side. Raw logs are kept as read; everything public is derived from them.
-- Rows of each chain are keyed by (block, log_index) so a rewind deletes and re-reads.
CREATE TABLE chain_heads (
  chain      INTEGER PRIMARY KEY,
  indexed    INTEGER NOT NULL,
  time       INTEGER NOT NULL,
  latest     INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE block_times (
  chain INTEGER NOT NULL,
  block INTEGER NOT NULL,
  time  INTEGER NOT NULL,
  PRIMARY KEY (chain, block)
) WITHOUT ROWID;

-- The board's Posted logs.
CREATE TABLE postings (
  chain     INTEGER NOT NULL,
  block     INTEGER NOT NULL,
  log_index INTEGER NOT NULL,
  tx        TEXT    NOT NULL,
  poster    TEXT    NOT NULL,
  key       TEXT    NOT NULL,
  hash      TEXT    NOT NULL,
  document  BLOB    NOT NULL,
  time      INTEGER NOT NULL,
  PRIMARY KEY (chain, block, log_index)
) WITHOUT ROWID;
CREATE INDEX postings_poster ON postings (poster);

-- The logic's Revoked logs.
CREATE TABLE revocations (
  chain      INTEGER NOT NULL,
  block      INTEGER NOT NULL,
  log_index  INTEGER NOT NULL,
  seller     TEXT    NOT NULL,
  terms_hash TEXT    NOT NULL,
  PRIMARY KEY (chain, block, log_index)
) WITHOUT ROWID;

-- Every Opened log on the chain, whoever emitted it; the instance is checked before use.
CREATE TABLE opened (
  chain      INTEGER NOT NULL,
  block      INTEGER NOT NULL,
  log_index  INTEGER NOT NULL,
  tx         TEXT    NOT NULL,
  instance   TEXT    NOT NULL,
  case_id    TEXT    NOT NULL,
  seller     TEXT    NOT NULL,
  buyer      TEXT    NOT NULL,
  judge      TEXT    NOT NULL,
  amount     TEXT    NOT NULL,
  terms_hash TEXT    NOT NULL,
  time       INTEGER NOT NULL,
  PRIMARY KEY (chain, block, log_index)
) WITHOUT ROWID;
CREATE INDEX opened_terms ON opened (chain, terms_hash);

-- The history of market order instances.
CREATE TABLE instance_logs (
  chain     INTEGER NOT NULL,
  block     INTEGER NOT NULL,
  log_index INTEGER NOT NULL,
  tx        TEXT    NOT NULL,
  instance  TEXT    NOT NULL,
  topic0    TEXT    NOT NULL,
  data      TEXT    NOT NULL,
  time      INTEGER NOT NULL,
  PRIMARY KEY (chain, block, log_index)
) WITHOUT ROWID;
CREATE INDEX instance_logs_instance ON instance_logs (chain, instance);

-- Instances the indexer follows: whether their runtime code is the standard's (NULL until
-- read) and whether their logs have been read from their opening on.
CREATE TABLE instances (
  chain   INTEGER NOT NULL,
  address TEXT    NOT NULL,
  code_ok INTEGER,
  tracked INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (chain, address)
) WITHOUT ROWID;

-- Deadlines read from an open instance's views; `sig` names the history they were read at.
CREATE TABLE order_views (
  chain      INTEGER NOT NULL,
  address    TEXT    NOT NULL,
  sig        TEXT    NOT NULL,
  deliver_by INTEGER,
  confirm_by INTEGER,
  read_at    INTEGER NOT NULL,
  PRIMARY KEY (chain, address)
) WITHOUT ROWID;

-- Moderation decisions by review key (spec §六): pending, pass or reject. Machine-detected
-- faults are derived from the postings and never stored.
CREATE TABLE reviews (
  key     TEXT    PRIMARY KEY,
  seller  TEXT    NOT NULL,
  item    TEXT    NOT NULL,
  status  TEXT    NOT NULL,
  codes   TEXT    NOT NULL DEFAULT '',
  note    TEXT    NOT NULL DEFAULT '',
  at      INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX reviews_status ON reviews (status);
"#,
    r#"
-- Buyer reviews (spec §七): one per order. A row the operator removed stays, marked, so the
-- order keeps counting as reviewed and cannot be reviewed again.
CREATE TABLE buyer_reviews (
  chain      INTEGER NOT NULL,
  instance   TEXT    NOT NULL,
  item       TEXT    NOT NULL,
  author     TEXT    NOT NULL,
  text       TEXT    NOT NULL,
  amount     TEXT    NOT NULL,
  at         INTEGER NOT NULL,
  removed_at INTEGER,
  PRIMARY KEY (chain, instance)
) WITHOUT ROWID;
CREATE INDEX buyer_reviews_author ON buyer_reviews (author, at);

-- The buyer key and buyer payout address of an order instance, read once from seatOf:
-- they are frozen at opening and never change.
CREATE TABLE order_parties (
  chain        INTEGER NOT NULL,
  instance     TEXT    NOT NULL,
  buyer_key    TEXT    NOT NULL,
  buyer_payout TEXT    NOT NULL,
  PRIMARY KEY (chain, instance)
) WITHOUT ROWID;

-- Client notes the guild's referral signer sends (spec §十二): one per seller key and
-- declaration.
CREATE TABLE referral_notes (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  chain       INTEGER NOT NULL,
  declaration TEXT    NOT NULL,
  bps         INTEGER NOT NULL,
  client      TEXT    NOT NULL,
  item        TEXT    NOT NULL,
  referrer    TEXT    NOT NULL,
  status      TEXT    NOT NULL DEFAULT 'queued',
  tx          TEXT,
  error       TEXT,
  created_at  INTEGER NOT NULL,
  done_at     INTEGER,
  UNIQUE (client, declaration)
);
CREATE INDEX referral_notes_status ON referral_notes (status);

-- Reports are worked: open until the operator closes them.
ALTER TABLE reports ADD COLUMN status TEXT NOT NULL DEFAULT 'open';
ALTER TABLE reports ADD COLUMN closed_at INTEGER;
CREATE INDEX reports_status ON reports (status, id);
CREATE INDEX reports_reporter ON reports (reporter, created_at);

-- Bounds on what one address can pile up.
CREATE INDEX auth_nonces_address ON auth_nonces (address, expires_at);
CREATE INDEX sessions_address ON sessions (address, created_at);
"#,
    r#"
-- The seller keys an account says are its own. A shop is an account and a seller key that
-- name each other: the key names the account on chain, the account names the key here.
CREATE TABLE account_sellers (
  account    TEXT    NOT NULL,
  seller     TEXT    NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (account, seller)
) WITHOUT ROWID;
CREATE INDEX account_sellers_seller ON account_sellers (seller);
"#,
    r#"
-- One account, two faces. nickname, avatar, bio and city are the shop's, public. The name
-- an account shows a shop it writes to as a buyer is this one, seen by that shop alone.
ALTER TABLE accounts ADD COLUMN buyer_nickname TEXT NOT NULL DEFAULT '';
"#,
    r#"
-- An account's declaration that it buys on buyers' behalf, the operator's decision on what
-- it says (by the key of its content), and the addresses the market has stopped serving.
CREATE TABLE agents (
  account    TEXT    PRIMARY KEY,
  platforms  TEXT    NOT NULL,
  rule       TEXT    NOT NULL,
  proofs     TEXT    NOT NULL,
  key        TEXT    NOT NULL,
  updated_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE agent_reviews (
  key     TEXT    PRIMARY KEY,
  account TEXT    NOT NULL,
  status  TEXT    NOT NULL,
  codes   TEXT    NOT NULL DEFAULT '',
  note    TEXT    NOT NULL DEFAULT '',
  at      INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE stops (
  address    TEXT    PRIMARY KEY,
  chain      INTEGER,
  order_addr TEXT,
  note       TEXT    NOT NULL DEFAULT '',
  at         INTEGER NOT NULL
) WITHOUT ROWID;
"#,
    r#"
-- A user name and password for an account whose key the browser made from recovery words
-- (spec §5.1). The server keeps the words' entropy sealed by a key it never sees, and the
-- hash of a second key the browser derives from the password to ask for the sealed box.
CREATE TABLE vaults (
  username     TEXT    PRIMARY KEY,
  address      TEXT    NOT NULL UNIQUE,
  auth_hash    BLOB    NOT NULL,
  nonce        BLOB    NOT NULL,
  sealed       BLOB    NOT NULL,
  fails        INTEGER NOT NULL DEFAULT 0,
  locked_until INTEGER NOT NULL DEFAULT 0,
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL
) WITHOUT ROWID;
"#,
    // 8: where a buying agent sends abroad (spec §5.4), as JSON; empty for at home only.
    r#"
ALTER TABLE agents ADD COLUMN ship TEXT NOT NULL DEFAULT '';
"#,
    // 9: whether a buying agent takes orders delivered at home (spec §5.4); 0 for abroad only.
    r#"
ALTER TABLE agents ADD COLUMN home INTEGER NOT NULL DEFAULT 1;
"#,
    // 10: the pictures of a buyer review (spec §七), sha256 of each, space-separated.
    r#"
ALTER TABLE buyer_reviews ADD COLUMN images TEXT NOT NULL DEFAULT '';
"#,
    // 11: the picture an account goes by as a buyer: shown to the shops it writes to.
    r#"
ALTER TABLE accounts ADD COLUMN buyer_avatar TEXT;
"#,
    // 12: reminders (spec §5.6). A note is an event to tell an account about, keyed so it is
    // told once; a push subscription is a browser the account subscribed; a Telegram link is
    // the chat it linked to the bot, made with a one-time code.
    r#"
CREATE TABLE notes (
  key     TEXT    PRIMARY KEY,
  account TEXT    NOT NULL,
  kind    TEXT    NOT NULL,
  link    TEXT    NOT NULL,
  at      INTEGER NOT NULL,
  sent_at INTEGER
) WITHOUT ROWID;
CREATE INDEX notes_unsent ON notes (at) WHERE sent_at IS NULL;

CREATE TABLE push_subs (
  endpoint   TEXT    PRIMARY KEY,
  account    TEXT    NOT NULL,
  p256dh     BLOB    NOT NULL,
  auth       BLOB    NOT NULL,
  lang       TEXT    NOT NULL,
  created_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX push_subs_account ON push_subs (account);

CREATE TABLE telegram_links (
  account    TEXT    PRIMARY KEY,
  chat       INTEGER NOT NULL UNIQUE,
  lang       TEXT    NOT NULL,
  created_at INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE telegram_codes (
  code       TEXT    PRIMARY KEY,
  account    TEXT    NOT NULL,
  lang       TEXT    NOT NULL,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;
"#,
    // 13: agent tokens (spec §5.7): bearer tokens an account makes for a program that acts
    // for it. Only the SHA-256 is kept.
    r#"
CREATE TABLE agent_tokens (
  token_hash BLOB    PRIMARY KEY,
  account    TEXT    NOT NULL,
  label      TEXT    NOT NULL,
  created_at INTEGER NOT NULL,
  used_at    INTEGER,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX agent_tokens_account ON agent_tokens (account);
"#,
    // 14: stock (spec §5.8): the pieces a seller says are left of an item, and how many
    // orders the item had opened when they said so. What is left now is that number less
    // the orders opened since.
    r#"
CREATE TABLE stock (
  item    TEXT    PRIMARY KEY,
  seller  TEXT    NOT NULL,
  pieces  INTEGER NOT NULL,
  opened  INTEGER NOT NULL,
  set_by  TEXT    NOT NULL,
  set_at  INTEGER NOT NULL
) WITHOUT ROWID;
"#,
    // 15: the most one order's goods may cost with a buying agent (spec §5.4), in whole yuan; 0 for none.
    r#"
ALTER TABLE agents ADD COLUMN cap INTEGER NOT NULL DEFAULT 0;
"#,
    // 16: buyer keys an account chose to name as its own, to be notified of their orders
    // (spec §5.6). Nothing else reads them; unnamed, the server cannot tell whose they are.
    r#"
CREATE TABLE account_buyers (
  account    TEXT    NOT NULL,
  buyer      TEXT    NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (account, buyer)
) WITHOUT ROWID;
CREATE INDEX account_buyers_buyer ON account_buyers (buyer);
"#,
    // 17: an account's records (what it looked at, saved and follows; spec §5.13), one sealed
    // row an account. Ranking reads them; they go when the account does.
    r#"
CREATE TABLE records (
  account    TEXT    PRIMARY KEY,
  nonce      BLOB    NOT NULL,
  body       BLOB    NOT NULL,
  updated_at INTEGER NOT NULL
) WITHOUT ROWID;
"#,
    // 18: referrers who registered themselves, and the share declarations the guild posted
    // on chain for them (spec §十二). A referrer with no declaration is an application.
    r#"
CREATE TABLE referrers (
  address    TEXT    PRIMARY KEY,
  account    TEXT    UNIQUE,
  name       TEXT    NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE referrer_declarations (
  id          TEXT    PRIMARY KEY,
  address     TEXT    NOT NULL,
  chain       INTEGER NOT NULL,
  bps         INTEGER NOT NULL,
  client_days INTEGER NOT NULL,
  from_at     TEXT    NOT NULL,
  until_at    TEXT    NOT NULL,
  created_at  INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX referrer_declarations_address ON referrer_declarations (address);
"#,
    // 19: promotion (spec §十二). A registration made on the site is a promoter (`promo`): not
    // listed in the catalog. An account keeps the promoter whose link it arrived by, in the
    // clear: the queue reads it for every listing it passes. A note queued for a promoter is
    // marked, so that a seller key is promoted once.
    r#"
ALTER TABLE referrers ADD COLUMN promo INTEGER NOT NULL DEFAULT 0;
ALTER TABLE accounts ADD COLUMN referred_by TEXT NOT NULL DEFAULT '';
ALTER TABLE referral_notes ADD COLUMN promo INTEGER NOT NULL DEFAULT 0;
CREATE INDEX referral_notes_client ON referral_notes (client);
"#,
    // 20: the transaction a share declaration was posted in, for the promoter's own page to
    // link to (spec §十二). Empty when the operator did not give it.
    r#"
ALTER TABLE referrer_declarations ADD COLUMN tx TEXT NOT NULL DEFAULT '';
"#,
    // 21: Eravon addresses an account proved its own by a signature made in Eravon, and the
    // links it was asked with (spec §七). Private: a review names the address, not the account.
    r#"
CREATE TABLE proven_addresses (
  address TEXT    PRIMARY KEY,
  account TEXT    NOT NULL,
  at      INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX proven_addresses_account ON proven_addresses (account);
CREATE TABLE proof_requests (
  nonce      TEXT    PRIMARY KEY,
  account    TEXT    NOT NULL,
  address    TEXT    NOT NULL,
  expires_at INTEGER NOT NULL,
  done       INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX proof_requests_account ON proof_requests (account, expires_at);
CREATE INDEX proof_requests_expiry ON proof_requests (expires_at);
"#,
    // 22: sign-in links Eravon was asked with (spec §5.1). `challenge` is the SHA-256 of a secret
    // that stays in the browser that asked; only that browser can finish the sign-in. `back`,
    // here and on the proof links, is the return address as sent: the signature covers it.
    r#"
CREATE TABLE eravon_logins (
  nonce      TEXT    PRIMARY KEY,
  challenge  BLOB    NOT NULL,
  back       TEXT    NOT NULL,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX eravon_logins_expiry ON eravon_logins (expires_at);
ALTER TABLE proof_requests ADD COLUMN back TEXT NOT NULL DEFAULT '';
"#,
    // 23: a user name and password as a second way into an account that signs in with Eravon or a
    // wallet (spec §5.1). `vaults.account` is that account; the vault's own address is then a key
    // the browser made for nothing but this. Empty: the vault's key is the account itself.
    // `made`: the account's address is a key this site's page made, so no address of its
    // holder's to be paid at. `no_password`: the holder was asked for a password and passed.
    r#"
ALTER TABLE vaults ADD COLUMN account TEXT NOT NULL DEFAULT '';
CREATE UNIQUE INDEX vaults_account ON vaults (account) WHERE account <> '';
ALTER TABLE accounts ADD COLUMN made INTEGER NOT NULL DEFAULT 0;
ALTER TABLE accounts ADD COLUMN no_password INTEGER NOT NULL DEFAULT 0;
UPDATE accounts SET made = 1 WHERE address IN (SELECT address FROM vaults);
"#,
    // 24: buying agents' service figures, private screenshots, the progress of quote orders and
    // the parcels they are packed into (spec §5.4, §5.5, §5.13). A step's link, number and note
    // are sealed like messages; a screenshot's bytes under its own id. A buyer and an agent have
    // one conversation, with every request between them in it; `requests` names each by its number
    // and the message that carries it.
    r#"
CREATE TABLE requests (
  number       TEXT    PRIMARY KEY,
  conversation INTEGER NOT NULL,
  message      INTEGER NOT NULL,
  buyer        TEXT    NOT NULL,
  agent        TEXT    NOT NULL,
  created_at   INTEGER NOT NULL,
  declined_at  INTEGER
) WITHOUT ROWID;
CREATE INDEX requests_conversation ON requests (conversation, message);
CREATE INDEX requests_buyer ON requests (buyer, created_at);
CREATE INDEX requests_agent ON requests (agent, created_at);
CREATE TABLE agent_terms (
  account    TEXT    PRIMARY KEY,
  body       TEXT    NOT NULL,
  updated_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE shots (
  id         TEXT    PRIMARY KEY,
  account    TEXT    NOT NULL,
  w          INTEGER NOT NULL,
  h          INTEGER NOT NULL,
  bytes      INTEGER NOT NULL,
  nonce      BLOB    NOT NULL,
  body       BLOB    NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX shots_account ON shots (account, created_at);
CREATE INDEX shots_created ON shots (created_at);
CREATE TABLE shot_links (
  shot         TEXT    NOT NULL,
  conversation INTEGER NOT NULL,
  PRIMARY KEY (shot, conversation)
) WITHOUT ROWID;
CREATE TABLE order_steps (
  chain        INTEGER NOT NULL,
  address      TEXT    NOT NULL,
  step         TEXT    NOT NULL,
  conversation INTEGER NOT NULL,
  sender       TEXT    NOT NULL,
  at           INTEGER NOT NULL,
  sealed_at    INTEGER NOT NULL,
  weight       INTEGER,
  nonce        BLOB    NOT NULL,
  body         BLOB    NOT NULL,
  PRIMARY KEY (chain, address, step)
) WITHOUT ROWID;
CREATE TABLE parcels (
  number       TEXT    PRIMARY KEY,
  request      TEXT    NOT NULL,
  buyer        TEXT    NOT NULL,
  agent        TEXT    NOT NULL,
  country      TEXT    NOT NULL,
  by_buyer     INTEGER NOT NULL,
  created_at   INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX parcels_buyer ON parcels (buyer);
CREATE INDEX parcels_agent ON parcels (agent);
CREATE TABLE parcel_orders (
  chain   INTEGER NOT NULL,
  address TEXT    NOT NULL,
  parcel  TEXT    NOT NULL,
  PRIMARY KEY (chain, address)
) WITHOUT ROWID;
CREATE INDEX parcel_orders_parcel ON parcel_orders (parcel);
"#,
    // 25: the terms a shop writes once for all its goods (spec §5.8).
    r#"
CREATE TABLE shop_terms (
  account    TEXT    PRIMARY KEY,
  body       TEXT    NOT NULL,
  updated_at INTEGER NOT NULL
) WITHOUT ROWID;
-- What the catalog last said of an item, for telling a lower price or goods back in stock
-- from what was there before (spec §5.6).
CREATE TABLE item_watch (
  item  TEXT    PRIMARY KEY,
  price TEXT    NOT NULL,
  out   INTEGER NOT NULL
) WITHOUT ROWID;
-- The kinds of reminder an account turned off.
CREATE TABLE notes_off (
  account TEXT NOT NULL,
  kind    TEXT NOT NULL,
  PRIMARY KEY (account, kind)
) WITHOUT ROWID;
"#,
    r#"
-- Receipts of paid orders whose cases are not open (spec 5.8), sealed: what the shop's Eravon
-- needs to open them. A row goes once its case opens or its money is taken back.
CREATE TABLE receipts (
  chain      INTEGER NOT NULL,
  address    TEXT    NOT NULL,
  terms_hash TEXT    NOT NULL,
  seller     TEXT    NOT NULL,
  account    TEXT    NOT NULL,
  open_by    INTEGER NOT NULL,
  at         INTEGER NOT NULL,
  sealed_at  INTEGER NOT NULL,
  nonce      BLOB    NOT NULL,
  body       BLOB    NOT NULL,
  PRIMARY KEY (chain, address)
) WITHOUT ROWID;
CREATE INDEX receipts_account ON receipts (account);
"#,
    // 27: a review decision no longer depends on the fee quote a guild has on each chain (spec
    // §六): the decisions move to the new keys (`rekey_reviews`).
    "",
    r#"
-- Buyers waiting for an agent that sends to a place (spec 5.4). A row goes once its account
-- has been told that one does, or takes the wish back.
CREATE TABLE place_wants (
  account TEXT    NOT NULL,
  country TEXT    NOT NULL,
  at      INTEGER NOT NULL,
  PRIMARY KEY (account, country)
) WITHOUT ROWID;
CREATE INDEX place_wants_country ON place_wants (country);
"#,
    r#"
-- The market's Android app (spec 5.6.1): each device by the SHA-256 of its own key, and the
-- reminders waiting for it to come and ask.
CREATE TABLE app_devices (
  device     BLOB    PRIMARY KEY,
  account    TEXT    NOT NULL,
  lang       TEXT    NOT NULL,
  created_at INTEGER NOT NULL,
  seen_at    INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX app_devices_account ON app_devices (account);
CREATE TABLE app_notes (
  id     INTEGER PRIMARY KEY AUTOINCREMENT,
  device BLOB    NOT NULL,
  kind   TEXT    NOT NULL,
  link   TEXT    NOT NULL,
  at     INTEGER NOT NULL
);
CREATE INDEX app_notes_device ON app_notes (device, id);
"#,
    r#"
-- Every seller key an account has ever named, kept when it is unlinked: a shop that changes its
-- key keeps its orders and disputes (spec 十). Filled by whatever links a key.
CREATE TABLE account_keys (
  account TEXT NOT NULL,
  seller  TEXT NOT NULL,
  PRIMARY KEY (account, seller)
) WITHOUT ROWID;
INSERT OR IGNORE INTO account_keys (account, seller) SELECT account, seller FROM account_sellers;
CREATE TRIGGER account_keys_keep AFTER INSERT ON account_sellers BEGIN
  INSERT OR IGNORE INTO account_keys (account, seller) VALUES (NEW.account, NEW.seller);
END;
"#,
    r#"
-- The address an account chose for reminders by mail (sealed), once its code came back.
CREATE TABLE emails (
  account    TEXT    PRIMARY KEY,
  nonce      BLOB    NOT NULL,
  body       BLOB    NOT NULL,
  lang       TEXT    NOT NULL,
  off        BLOB    NOT NULL UNIQUE,
  created_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE email_codes (
  account    TEXT    PRIMARY KEY,
  nonce      BLOB    NOT NULL,
  body       BLOB    NOT NULL,
  code       BLOB    NOT NULL,
  lang       TEXT    NOT NULL,
  tries      INTEGER NOT NULL,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;
-- One row a letter, for a day: the limits count them. `tag` stands for an address asked to prove.
CREATE TABLE mail_log (
  at      INTEGER NOT NULL,
  account TEXT    NOT NULL,
  what    TEXT    NOT NULL,
  tag     TEXT    NOT NULL
);
CREATE INDEX mail_log_at ON mail_log (at);
CREATE INDEX mail_log_account ON mail_log (account, at);
"#,
    r#"
-- What the operator sets from the site itself.
CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
) WITHOUT ROWID;
-- The AI's answers by day (UTC), and the tokens they took. Nothing of what was asked.
CREATE TABLE ai_days (
  day    INTEGER PRIMARY KEY,
  asked  INTEGER NOT NULL,
  input  INTEGER NOT NULL,
  output INTEGER NOT NULL
);
"#,
    r#"
-- Goods texts of private quotes, sealed: the chain holds only their SHA-256 (`sha`).
CREATE TABLE originals (
  sha    TEXT    PRIMARY KEY,
  number TEXT    NOT NULL,
  buyer  TEXT    NOT NULL,
  agent  TEXT    NOT NULL,
  nonce  BLOB    NOT NULL,
  body   BLOB    NOT NULL,
  at     INTEGER NOT NULL
) WITHOUT ROWID;
-- Orders whose buyer asked for the judgment to be published as its hash only.
CREATE TABLE digest_asks (
  chain    INTEGER NOT NULL,
  instance TEXT    NOT NULL,
  at       INTEGER NOT NULL,
  PRIMARY KEY (chain, instance)
) WITHOUT ROWID;
"#,
    r#"
-- Letters to the support address and the help desk's answers (spec §5.3.1), sealed. `who` and
-- `topic` are keyed tags of the address and the subject; `mid` of a letter's own id.
CREATE TABLE mail_talks (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  who     TEXT    NOT NULL,
  topic   TEXT    NOT NULL,
  nonce   BLOB    NOT NULL,
  body    BLOB    NOT NULL,
  last_at INTEGER NOT NULL,
  waiting INTEGER NOT NULL
);
CREATE INDEX mail_talks_who ON mail_talks (who, topic);
CREATE INDEX mail_talks_last ON mail_talks (last_at);
CREATE TABLE mail_letters (
  id    INTEGER PRIMARY KEY AUTOINCREMENT,
  talk  INTEGER NOT NULL REFERENCES mail_talks (id),
  out   INTEGER NOT NULL,
  mid   TEXT    UNIQUE,
  nonce BLOB    NOT NULL,
  body  BLOB    NOT NULL,
  at    INTEGER NOT NULL
);
CREATE INDEX mail_letters_talk ON mail_letters (talk, id);
-- What visitors asked the AI and its answers (spec §5.3.2), sealed. `key` is a tag of a number
-- the visitor's browser made up; `how` is how an answer ended, NULL for a question.
CREATE TABLE ai_chats (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  key     TEXT    NOT NULL UNIQUE,
  lang    TEXT    NOT NULL,
  last_at INTEGER NOT NULL
);
CREATE INDEX ai_chats_last ON ai_chats (last_at);
CREATE TABLE ai_turns (
  id    INTEGER PRIMARY KEY AUTOINCREMENT,
  chat  INTEGER NOT NULL REFERENCES ai_chats (id),
  how   TEXT,
  nonce BLOB    NOT NULL,
  body  BLOB    NOT NULL,
  at    INTEGER NOT NULL
);
CREATE INDEX ai_turns_chat ON ai_turns (chat, id);
"#,
    r#"
-- What the Telegram bot keeps of a chat (spec §5.6.2). `chat` is its number, sealed so that the
-- same number seals the same (`telegram::seal_chat`), as in telegram_links from here on. `wait`
-- is what the next words are taken for, `body` the link or words that is about, sealed.
CREATE TABLE telegram_chats (
  chat    TEXT    PRIMARY KEY,
  lang    TEXT    NOT NULL,
  agreed  INTEGER NOT NULL,
  ai      INTEGER NOT NULL,
  wait    TEXT    NOT NULL,
  nonce   BLOB,
  body    BLOB,
  seen_at INTEGER NOT NULL
) WITHOUT ROWID;
-- Notices are switched by five kinds now. Whoever had switched all of the saved-and-followed
-- ones off keeps them off; the rest come on again.
INSERT OR IGNORE INTO notes_off (account, kind)
  SELECT account, 'watch' FROM notes_off WHERE kind IN ('shop-new', 'price-drop', 'restock') GROUP BY account HAVING COUNT(*) = 3;
INSERT OR IGNORE INTO notes_off (account, kind) SELECT account, 'due' FROM notes_off WHERE kind = 'expiring';
DELETE FROM notes_off WHERE kind IN ('shop-new', 'price-drop', 'restock', 'expiring');
"#,
    r#"
-- Returns and partial refunds between the two sides of an order (spec §5.14), each time as it
-- was reached. `part`: nothing goes back; `offer_own`: the share standing is the buyer's own. `body`
-- is what they wrote, sealed like the order's steps; `conversation` is 0 for catalog goods.
CREATE TABLE returns (
  id           INTEGER PRIMARY KEY,
  chain        INTEGER NOT NULL,
  address      TEXT    NOT NULL,
  conversation INTEGER NOT NULL,
  buyer        TEXT    NOT NULL,
  seller       TEXT    NOT NULL,
  reason       TEXT    NOT NULL,
  platform     INTEGER NOT NULL,
  asked_at     INTEGER NOT NULL,
  declined_at  INTEGER,
  given_at     INTEGER,
  sent_at      INTEGER,
  got_at       INTEGER,
  part         INTEGER NOT NULL,
  offer_bps    INTEGER,
  offered_at   INTEGER,
  offer_own    INTEGER NOT NULL DEFAULT 0,
  agreed_bps   INTEGER,
  agreed_at    INTEGER,
  ended_at     INTEGER,
  sender       TEXT    NOT NULL,
  sealed_at    INTEGER NOT NULL,
  nonce        BLOB    NOT NULL,
  body         BLOB    NOT NULL
);
CREATE INDEX returns_order ON returns (chain, address, id);
CREATE INDEX returns_open ON returns (ended_at, declined_at);
"#,
    // 37: AI apps connected by address (spec §5.7). `connections` is one app one account let in:
    // `acts` false reads only. `connection_renewals` holds the SHA-256 of the tokens it renews with,
    // one after the other; `taken_at` is when one was used. `keeps`: its maker asks for one that stays.
    // Its access tokens are agent tokens that
    // name it. `connect_asks` is a request waiting for the account's
    // word, then the code given for it. `packages` is a product package made for an account, sealed,
    // for as long as its link lives; `picture_links` lets a phone or a program hand pictures in.
    r#"
CREATE TABLE connections (
  id         TEXT    PRIMARY KEY,
  account    TEXT    NOT NULL,
  client     TEXT    NOT NULL,
  name       TEXT    NOT NULL,
  acts       INTEGER NOT NULL,
  keeps      INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  used_at    INTEGER,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX connections_account ON connections (account);
CREATE TABLE connection_renewals (
  hash       BLOB    PRIMARY KEY,
  connection TEXT    NOT NULL,
  taken_at   INTEGER
) WITHOUT ROWID;
CREATE INDEX connection_renewals_of ON connection_renewals (connection);
ALTER TABLE agent_tokens ADD COLUMN connection TEXT NOT NULL DEFAULT '';
CREATE TABLE connect_clients (
  id         TEXT    PRIMARY KEY,
  name       TEXT    NOT NULL,
  redirects  TEXT    NOT NULL,
  created_at INTEGER NOT NULL,
  used_at    INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE connect_asks (
  id         TEXT    PRIMARY KEY,
  client     TEXT    NOT NULL,
  name       TEXT    NOT NULL,
  redirect   TEXT    NOT NULL,
  state      TEXT    NOT NULL,
  challenge  TEXT    NOT NULL,
  expires_at INTEGER NOT NULL,
  code       BLOB,
  account    TEXT,
  acts       INTEGER
) WITHOUT ROWID;
CREATE TABLE packages (
  id         BLOB    PRIMARY KEY,
  account    TEXT    NOT NULL,
  nonce      BLOB    NOT NULL,
  body       BLOB    NOT NULL,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE picture_links (
  id         BLOB    PRIMARY KEY,
  account    TEXT    NOT NULL,
  shas       TEXT    NOT NULL,
  expires_at INTEGER NOT NULL
) WITHOUT ROWID;
"#,
    r#"
-- Orders that ended without a case: `Refunded` logs of cause 2 (the time to open ran out, or the
-- listing was taken down) and 4 (the buyer took the order back). The log names nobody; whose
-- order it was and for what is in the transaction (`receipts::carried`). state 0 not read yet, 1
-- an order under a listing of the market, 2 not one.
CREATE TABLE unopened (
  chain      INTEGER NOT NULL,
  block      INTEGER NOT NULL,
  log_index  INTEGER NOT NULL,
  tx         TEXT    NOT NULL,
  instance   TEXT    NOT NULL,
  cause      INTEGER NOT NULL,
  time       INTEGER NOT NULL,
  state      INTEGER NOT NULL DEFAULT 0,
  tries      INTEGER NOT NULL DEFAULT 0,
  case_id    TEXT,
  terms_hash TEXT,
  buyer      TEXT,
  paid       INTEGER,
  PRIMARY KEY (chain, block, log_index)
) WITHOUT ROWID;
"#,
    r#"
-- A seller key that was changed in Eravon: the key that took over signed for it here. The old key
-- stays in the shop's record and opens nothing any more (`keys`).
CREATE TABLE key_lineage (
  old     TEXT    PRIMARY KEY,
  new     TEXT    NOT NULL,
  account TEXT    NOT NULL,
  at      INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX key_lineage_account ON key_lineage (account);
ALTER TABLE proof_requests ADD COLUMN replaces TEXT;
"#,
    r#"
-- What was posted on the board under a case's id is looked up by the order.
CREATE INDEX opened_instance ON opened (chain, instance);
CREATE INDEX postings_key ON postings (chain, key);
"#,
    r#"
-- An account's sets of listing terms (`templates`), one of them the one new listings begin with.
CREATE TABLE term_templates (
  account    TEXT    NOT NULL,
  id         TEXT    NOT NULL,
  name       TEXT    NOT NULL,
  body       TEXT    NOT NULL,
  chosen     INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (account, id)
) WITHOUT ROWID;
"#,
    r#"
-- What buyers ask for in public (spec §5.15), the decision on what each says (by the key of its
-- words, links and pictures), and the price each shop has standing on it: `number` is that of the
-- card in their conversation, `images` the pictures on it.
CREATE TABLE wants (
  id         TEXT    PRIMARY KEY,
  account    TEXT    NOT NULL,
  key        TEXT    NOT NULL,
  body       TEXT    NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  closed     TEXT    NOT NULL DEFAULT '',
  picked     TEXT    NOT NULL DEFAULT ''
) WITHOUT ROWID;
CREATE INDEX wants_account ON wants (account, created_at);
CREATE INDEX wants_open ON wants (closed, expires_at);
CREATE INDEX wants_key ON wants (key);
CREATE TABLE want_reviews (
  key    TEXT    PRIMARY KEY,
  status TEXT    NOT NULL,
  codes  TEXT    NOT NULL DEFAULT '',
  note   TEXT    NOT NULL DEFAULT '',
  at     INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE want_bids (
  want         TEXT    NOT NULL,
  shop         TEXT    NOT NULL,
  number       TEXT    NOT NULL UNIQUE,
  conversation INTEGER NOT NULL,
  item         TEXT    NOT NULL DEFAULT '',
  images       TEXT    NOT NULL DEFAULT '',
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL,
  until        INTEGER NOT NULL,
  times        INTEGER NOT NULL,
  withdrawn_at INTEGER,
  PRIMARY KEY (want, shop)
) WITHOUT ROWID;
CREATE INDEX want_bids_shop ON want_bids (shop, updated_at);
"#,
    // 43: how a report ended, and declarations the operator took off the record: the chain, which
    // the market reads them from, still carries them.
    r#"
ALTER TABLE reports ADD COLUMN outcome TEXT NOT NULL DEFAULT '';
CREATE TABLE shares_off (id TEXT PRIMARY KEY) WITHOUT ROWID;
"#,
    // 44: a promoter's link goes by a short code, not by its address; an account that is being set
    // up as a shop says as what (`opening`: sell, agent, or empty); and when the recovery words of
    // an account made with a password were written down (before this, making one began with that).
    r#"
ALTER TABLE referrers ADD COLUMN code TEXT;
UPDATE referrers SET code = lower(hex(randomblob(4)));
CREATE UNIQUE INDEX referrers_code ON referrers (code);
ALTER TABLE accounts ADD COLUMN opening TEXT NOT NULL DEFAULT '';
ALTER TABLE vaults ADD COLUMN words_at INTEGER;
UPDATE vaults SET words_at = created_at;
"#,
    // 45: the guild's program (tools/referral-signer), which puts promoters' shares on chain:
    // when it last asked what is due, and the declarations it could not make.
    r#"
CREATE TABLE share_program (one INTEGER PRIMARY KEY CHECK (one = 1), seen_at INTEGER NOT NULL);
CREATE TABLE share_failures (
  promoter TEXT    PRIMARY KEY,
  error    TEXT    NOT NULL,
  at       INTEGER NOT NULL
) WITHOUT ROWID;
"#,
    r#"
-- A receipt may be handed in before its money (spec 5.8): `paid_at` is when the price was found
-- there, NULL until then; `looked_at` when it was last looked for. `buyer` is a keyed hash of the
-- buyer's key, for the buyer to be given its own receipts back.
ALTER TABLE receipts ADD COLUMN paid_at INTEGER;
ALTER TABLE receipts ADD COLUMN looked_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE receipts ADD COLUMN buyer BLOB NOT NULL DEFAULT x'';
UPDATE receipts SET paid_at = at;
CREATE INDEX receipts_buyer ON receipts (buyer, chain, address);
"#,
];

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// UTC ISO 8601 with a `Z`, second precision: the time format of every JSON field.
pub fn iso(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", secs / 3600, secs / 60 % 60, secs % 60)
}

/// The inverse of `iso`: `YYYY-MM-DDTHH:MM:SSZ` to Unix seconds.
pub fn parse_iso(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let t = s.get(r)?;
        t.bytes().all(|c| c.is_ascii_digit()).then(|| t.parse().ok()).flatten()
    };
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    let yy = if m <= 2 { y - 1 } else { y };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let out = days * 86_400 + hh * 3600 + mm * 60 + ss;
    (iso(out) == s).then_some(out)
}

pub struct Store {
    writer: Mutex<Connection>,
    readers: Mutex<Vec<Connection>>,
    reader_slots: Semaphore,
}

fn tune(c: &Connection) -> Result<()> {
    c.busy_timeout(std::time::Duration::from_secs(30))?;
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "synchronous", "NORMAL")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    c.pragma_update(None, "temp_store", "MEMORY")?;
    Ok(())
}

/// Run every migration newer than the database's `user_version`.
pub fn migrate(c: &mut Connection) -> Result<()> {
    let done: usize = c.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? as usize;
    if done > MIGRATIONS.len() {
        return Err(anyhow!(
            "the database is at schema {done}, newer than this program knows ({}); run the newer version",
            MIGRATIONS.len()
        ));
    }
    for (i, step) in MIGRATIONS.iter().enumerate().skip(done) {
        let tx = c.transaction()?;
        tx.execute_batch(step).with_context(|| format!("migration {}", i + 1))?;
        if i + 1 == 27 {
            rekey_reviews(&tx).context("migration 27")?;
        }
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
        tracing::info!(step = i + 1, "database migrated");
    }
    follow_contracts(c)
}

/// The market follows one generation of Eravon's contracts. Where this database was read under
/// another, what it holds of the chains goes, and the indexer starts at the first blocks of the
/// contracts this program names. What people wrote on the site is not touched.
fn follow_contracts(c: &mut Connection) -> Result<()> {
    use crate::consts::{BOARD, LOGIC};
    let now = format!("{BOARD} {LOGIC}");
    let tx = c.transaction()?;
    let was: Option<String> = tx
        .query_row("SELECT value FROM settings WHERE key = 'contracts'", [], |r| r.get(0))
        .optional()?;
    if was.as_deref() != Some(now.as_str()) {
        for t in [
            "postings",
            "revocations",
            "opened",
            "instance_logs",
            "instances",
            "block_times",
            "unopened",
            "chain_heads",
        ] {
            tx.execute(&format!("DELETE FROM {t}"), [])?;
        }
        tx.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('contracts', ?)", [&now])?;
        tracing::info!(contracts = %now, "the chains are read from the start of these contracts");
    }
    tx.commit()?;
    Ok(())
}

/// Copies each decision to the key its listing has now. Two decisions that meet at one key:
/// the later one stands, as it did when both were about the same content.
fn rekey_reviews(c: &Connection) -> Result<()> {
    use crate::listing;
    let mut st = c.prepare("SELECT chain, document FROM postings")?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let (chain, doc) = (r.get::<_, i64>(0)? as u64, r.get::<_, Vec<u8>>(1)?);
        let Some(t) = serde_json::from_slice::<serde_json::Value>(&doc)
            .ok()
            .and_then(|d| listing::terms_block(d["terms"]["inline_md"].as_str()?).ok())
        else {
            continue;
        };
        let Some(item) = t.get("goods_md").and_then(|g| listing::market_block(g.as_str()?).ok()).map(|b| b.item) else {
            continue;
        };
        let old = listing::review_key(&item, &listing::digest_with_quotes(&t, chain));
        let new = listing::review_key(&item, &listing::content_digest(&t, chain));
        c.execute(
            "INSERT INTO reviews (key, seller, item, status, codes, note, at)
             SELECT ?2, seller, item, status, codes, note, at FROM reviews WHERE key = ?1
             ON CONFLICT(key) DO UPDATE SET status = excluded.status, codes = excluded.codes, note = excluded.note, at = excluded.at
             WHERE excluded.at > reviews.at",
            [&old, &new],
        )?;
    }
    Ok(())
}

/// One migrated read-write connection, for command-line tools that run beside the server.
pub fn open_one(path: &Path) -> Result<Connection> {
    let mut c = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
    tune(&c)?;
    migrate(&mut c)?;
    Ok(c)
}

impl Store {
    pub fn open(path: &Path, readers: usize) -> Result<Arc<Store>> {
        let mut w = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
        tune(&w)?;
        migrate(&mut w)?;
        let mut rs = Vec::with_capacity(readers);
        for _ in 0..readers {
            let r = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
            r.busy_timeout(std::time::Duration::from_secs(30))?;
            rs.push(r);
        }
        Ok(Arc::new(Store {
            writer: Mutex::new(w),
            readers: Mutex::new(rs),
            reader_slots: Semaphore::new(readers),
        }))
    }

    /// Run `f` on the writer connection on a blocking thread. Being the only writer, a
    /// closure that counts and then inserts is atomic with respect to other writes.
    pub async fn write<T, E>(self: &Arc<Self>, f: impl FnOnce(&mut Connection) -> Result<T, E> + Send + 'static) -> Result<T, E>
    where
        T: Send + 'static,
        E: From<anyhow::Error> + Send + 'static,
    {
        let me = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut c = me.writer.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut c)
        })
        .await
        .map_err(|e| E::from(anyhow!("database task: {e}")))?
    }

    /// Run `f` on a reader connection on a blocking thread.
    pub async fn read<T, E>(self: &Arc<Self>, f: impl FnOnce(&Connection) -> Result<T, E> + Send + 'static) -> Result<T, E>
    where
        T: Send + 'static,
        E: From<anyhow::Error> + Send + 'static,
    {
        let _permit = self.reader_slots.acquire().await.map_err(|e| E::from(anyhow!("database readers: {e}")))?;
        let me = self.clone();
        tokio::task::spawn_blocking(move || {
            let c = me
                .readers
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .pop()
                .ok_or_else(|| E::from(anyhow!("no free database reader")))?;
            let out = f(&c);
            me.readers.lock().unwrap_or_else(|e| e.into_inner()).push(c);
            out
        })
        .await
        .map_err(|e| E::from(anyhow!("database task: {e}")))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_dates() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_797_120_000), "2026-12-13T00:00:00Z");
        assert_eq!(iso(1_797_465_600 + 8 * 3600 + 61), "2026-12-17T08:01:01Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
        for t in [0, 951_782_400, 1_797_465_600 + 8 * 3600 + 61, 4_102_444_800] {
            assert_eq!(parse_iso(&iso(t)), Some(t));
        }
        assert_eq!(parse_iso("2026-02-30T00:00:00Z"), None);
        assert_eq!(parse_iso("2026-12-17 08:00:00Z"), None);
        assert_eq!(parse_iso("2026-12-17T08:00:00"), None);
    }

    #[test]
    fn new_contracts_start_the_reading_over() {
        let mut c = Connection::open_in_memory().unwrap();
        migrate(&mut c).unwrap();
        let count = |c: &Connection, t: &str| -> i64 { c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0)).unwrap() };
        let fill = |c: &Connection| {
            c.execute_batch(
                "INSERT INTO chain_heads (chain, indexed, time, latest, updated_at) VALUES (1, 9, 9, 9, 9);
                 INSERT INTO revocations (chain, block, log_index, seller, terms_hash) VALUES (1, 9, 0, 's', 't');
                 INSERT INTO instances (chain, address, tracked) VALUES (1, 'i', 1);
                 INSERT INTO settings (key, value) VALUES ('ai', 'off');",
            )
            .unwrap()
        };
        fill(&c);
        migrate(&mut c).unwrap();
        assert_eq!(
            (count(&c, "chain_heads"), count(&c, "revocations"), count(&c, "instances")),
            (1, 1, 1),
            "the same contracts: kept"
        );
        c.execute("UPDATE settings SET value = 'earlier ones' WHERE key = 'contracts'", []).unwrap();
        migrate(&mut c).unwrap();
        assert_eq!(
            (count(&c, "chain_heads"), count(&c, "revocations"), count(&c, "instances")),
            (0, 0, 0),
            "other contracts: read afresh"
        );
        assert_eq!(count(&c, "settings"), 2, "what the site itself keeps stays");
        // A database from before this was recorded holds the earlier contracts' reading.
        c.execute("DELETE FROM settings", []).unwrap();
        fill(&c);
        migrate(&mut c).unwrap();
        assert_eq!(count(&c, "chain_heads"), 0);
    }

    #[test]
    fn migrations_run_once() {
        let mut c = Connection::open_in_memory().unwrap();
        migrate(&mut c).unwrap();
        migrate(&mut c).unwrap();
        let v: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
        assert_eq!(v as usize, MIGRATIONS.len());
        c.pragma_update(None, "user_version", 99).unwrap();
        assert!(migrate(&mut c).is_err());
    }

    /// Schema 27: the decision an item got on one chain covers it on another, whose guild has
    /// another fee quote; where both had one, the later stands.
    #[test]
    fn decisions_move_to_the_keys_without_quotes() {
        use crate::listing::{content_digest, digest_with_quotes, review_key};
        let mut c = Connection::open_in_memory().unwrap();
        for step in &MIGRATIONS[..26] {
            c.execute_batch(step).unwrap();
        }
        c.pragma_update(None, "user_version", 26).unwrap();
        let mut keys = Vec::new();
        for (chain, quote, status, at) in [(1u64, "0x01", "reject", 5), (10, "0x02", "pass", 9)] {
            let t = serde_json::json!({"chainId": chain, "amount": "1", "goods_md": "杯\n\n```akhuzan.market/1\nitem cup00001\ncategory home/tableware\n```",
                "guilds": [{"pointer": format!("galeed:guild:{chain}:0xabc"), "quoteHash": quote}]});
            let doc = serde_json::json!({"terms": {"inline_md": format!("```eravon.terms/1\n{t}\n```")}}).to_string();
            c.execute(
                "INSERT INTO postings (chain, block, log_index, tx, poster, key, hash, document, time) VALUES (?, 1, 0, '', '', '', '', ?, 0)",
                rusqlite::params![chain as i64, doc.as_bytes()],
            )
            .unwrap();
            let t = t.as_object().unwrap();
            c.execute(
                "INSERT INTO reviews (key, seller, item, status, at) VALUES (?, 's', 'cup00001', ?, ?)",
                rusqlite::params![review_key("cup00001", &digest_with_quotes(t, chain)), status, at],
            )
            .unwrap();
            keys.push(review_key("cup00001", &content_digest(t, chain)));
        }
        assert_eq!(keys[0], keys[1], "one item, one key");
        migrate(&mut c).unwrap();
        let got: (String, i64) = c
            .query_row("SELECT status, at FROM reviews WHERE key = ?", [&keys[0]], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(got, ("pass".into(), 9));
    }
}
