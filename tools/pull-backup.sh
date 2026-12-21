#!/bin/sh
# pull-backup.sh: copy the newest encrypted backup of an akhuzan-market server to this
# computer, check it, and only then drop older local copies.
#
#   sh tools/pull-backup.sh <ssh-host> <remote data dir> <local dir> [keep]
#
#   sh tools/pull-backup.sh market.example /var/lib/akhuzan-market ~/akhuzan-backups
#
# It lists <remote data dir>/backups over ssh, picks the newest akhuzan-market-*.bak,
# copies it and its .sha256 with scp into a temporary folder inside <local dir>, checks
# the SHA-256 there, moves both into <local dir>, and then removes the oldest local copies
# beyond [keep] (default 4: with weekly backups, a month of them). Anything that fails
# stops it with a non-zero exit, and nothing is deleted.
#
# The copies here are the ones to fall back on if the server itself is broken into, and
# whoever holds the server decides what this script is handed. So: a backup whose name is
# dated in the future is never taken (it would sit on top as "newest" for good), a file
# that does not begin as a backup does is not kept, and older copies leave only as newer
# ones arrive over the weeks. Keep [keep] above 1.
#
# ssh and scp run with BatchMode (an ssh key, no password prompt), so it can run unattended.
# The ssh account must be able to read <remote data dir>/backups (the service writes its
# backups readable by its own user only: connect as root, or as an account given read
# access to that folder). Run it from cron or a launchd job weekly, after the server's
# scheduled backup.
#
# What a backup does not hold: the two secrets. Both live only in the server's environment
# file (/etc/akhuzan-market/akhuzan-market.env), not in any backup. Keep a copy of both
# offline, apart from the backups:
#
#   AKHUZAN_MARKET_SECRET      every server key is derived from it, including the key the
#                              pre-sale messages are encrypted with. A restored database
#                              without it starts, but no stored message can be read again.
#   AKHUZAN_MARKET_BACKUP_KEY  the key the backups are encrypted with. Without it no backup
#                              can be opened at all: they are random bytes to anyone, you
#                              included.
set -eu

usage() {
  echo "usage: sh tools/pull-backup.sh <ssh-host> <remote data dir> <local dir> [keep]" >&2
  exit 2
}

[ $# -ge 3 ] && [ $# -le 4 ] || usage
HOST=$1
REMOTE=$2
LOCAL=$3
KEEP=${4:-4}

case $KEEP in
  '' | *[!0-9]*) echo "keep must be a whole number of at least 1" >&2; exit 2 ;;
esac
[ "$KEEP" -ge 1 ] || { echo "keep must be at least 1" >&2; exit 2; }
# The remote path is handed to the remote shell and to scp: keep it to plain characters.
case $REMOTE in
  /*) ;;
  *) echo "the remote data dir must be an absolute path" >&2; exit 2 ;;
esac
case $REMOTE in
  *[!A-Za-z0-9._/-]*) echo "the remote data dir may hold only letters, digits and . _ / -" >&2; exit 2 ;;
esac
case $HOST in
  -* | '') echo "bad ssh host" >&2; exit 2 ;;
esac

if command -v sha256sum >/dev/null 2>&1; then
  CHECK="sha256sum -c"
elif command -v shasum >/dev/null 2>&1; then
  CHECK="shasum -a 256 -c"
else
  echo "neither sha256sum nor shasum is installed" >&2
  exit 1
fi

mkdir -p "$LOCAL"
LOCAL=$(cd "$LOCAL" && pwd)

if ! LIST=$(ssh -o BatchMode=yes "$HOST" "ls -1 $REMOTE/backups"); then
  echo "could not list $HOST:$REMOTE/backups" >&2
  exit 1
fi
# Names are akhuzan-market-<UTC time>.bak. None dated later than a day from now is taken.
LIMIT=$(date -u -d '+1 day' +%Y%m%d-%H%M%S 2>/dev/null || date -u -v+1d +%Y%m%d-%H%M%S)
NAMES=$(printf '%s\n' "$LIST" | grep -E '^akhuzan-market-[0-9]{8}-[0-9]{6}\.bak$' | sort || true)
NEWEST=$(printf '%s\n' "$NAMES" | awk -v max="akhuzan-market-$LIMIT.bak" '$0 != "" && $0 <= max' | tail -n 1)
AHEAD=$(printf '%s\n' "$NAMES" | awk -v max="akhuzan-market-$LIMIT.bak" '$0 > max' | wc -l | tr -d ' ')
if [ "$AHEAD" -gt 0 ]; then
  echo "warning: $AHEAD backup(s) on the server are dated in the future and were not taken; look at the server" >&2
fi
if [ -z "$NEWEST" ]; then
  echo "no backup found in $HOST:$REMOTE/backups" >&2
  exit 1
fi

TMP=$(mktemp -d "$LOCAL/.pull.XXXXXX")
trap 'rm -rf "$TMP"' EXIT INT TERM

if [ -f "$LOCAL/$NEWEST" ] && [ -f "$LOCAL/$NEWEST.sha256" ] && (cd "$LOCAL" && $CHECK "$NEWEST.sha256" >/dev/null 2>&1); then
  echo "$NEWEST is here already and checks out"
else
  scp -q -o BatchMode=yes "$HOST:$REMOTE/backups/$NEWEST" "$HOST:$REMOTE/backups/$NEWEST.sha256" "$TMP/"
  if ! (cd "$TMP" && $CHECK "$NEWEST.sha256"); then
    echo "$NEWEST does not match its SHA-256: not kept, nothing deleted" >&2
    exit 1
  fi
  if [ "$(head -c 8 "$TMP/$NEWEST")" != "AKHZMBAK" ]; then
    echo "$NEWEST does not begin as a backup does: not kept, nothing deleted" >&2
    exit 1
  fi
  chmod 600 "$TMP/$NEWEST" "$TMP/$NEWEST.sha256"
  mv "$TMP/$NEWEST" "$LOCAL/$NEWEST"
  mv "$TMP/$NEWEST.sha256" "$LOCAL/$NEWEST.sha256"
  echo "pulled $NEWEST into $LOCAL"
fi

# Only now, with the newest copy in place and checked: the oldest beyond KEEP go.
COUNT=$(ls -1 "$LOCAL" | grep -cE '^akhuzan-market-[0-9]{8}-[0-9]{6}\.bak$' || true)
EXTRA=$((COUNT - KEEP))
if [ "$EXTRA" -gt 0 ]; then
  ls -1 "$LOCAL" | grep -E '^akhuzan-market-[0-9]{8}-[0-9]{6}\.bak$' | sort | head -n "$EXTRA" | while read -r OLD; do
    rm -f "$LOCAL/$OLD" "$LOCAL/$OLD.sha256"
    echo "removed the older copy $OLD"
  done
fi
