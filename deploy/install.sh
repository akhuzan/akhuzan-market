#!/bin/sh
# Install or upgrade akhuzan-market on a systemd Linux host (Debian, Ubuntu, Fedora ...).
#
#   sudo sh deploy/install.sh path/to/akhuzan-market
#
# Run from a checkout of the repository: the front end is copied from its web/ folder.
# First install: creates the akhuzan-market user, /etc/akhuzan-market (config and env
# file with a fresh server secret and a fresh backup key), /var/lib/akhuzan-market (data,
# backups in its backups/ folder) and /usr/local/share/akhuzan-market/web (front end),
# installs the binary and the systemd unit, and starts the service. Upgrade: replaces the
# binary and the front end and restarts; an env file without a backup key gets one. Existing
# config is never overwritten.
#
# The two secrets in the env file are in no backup: copy both somewhere safe and offline.
# The admin listener (referral queue, reports, backups on demand) starts once
# AKHUZAN_MARKET_ADMIN_TOKEN is set in the env file and admin_token = "env:AKHUZAN_MARKET_ADMIN_TOKEN"
# in the config; it listens on 127.0.0.1:8751 only and is reached with
#   ssh -N -L 8751:127.0.0.1:8751 <this host>
set -eu

BIN=${1:-}
if [ -z "$BIN" ] || [ ! -f "$BIN" ]; then
  echo "usage: sudo sh deploy/install.sh path/to/akhuzan-market" >&2
  exit 1
fi
if [ "$(id -u)" -ne 0 ]; then
  echo "run as root (sudo)" >&2
  exit 1
fi
HERE=$(cd "$(dirname "$0")" && pwd)
WEB="$HERE/../web"
if [ ! -f "$WEB/index.html" ]; then
  echo "no front end at $WEB" >&2
  exit 1
fi

if ! id akhuzan-market >/dev/null 2>&1; then
  useradd --system --home-dir /var/lib/akhuzan-market --shell /usr/sbin/nologin akhuzan-market
fi
install -d -m 0750 -o root -g akhuzan-market /etc/akhuzan-market
install -d -m 0700 -o akhuzan-market -g akhuzan-market /var/lib/akhuzan-market
install -d -m 0700 -o akhuzan-market -g akhuzan-market /var/lib/akhuzan-market/backups

install -m 0755 "$BIN" /usr/local/bin/akhuzan-market.new
mv /usr/local/bin/akhuzan-market.new /usr/local/bin/akhuzan-market
# The operator's commands, run with the service's config, secrets and user.
install -m 0755 "$HERE/akhuzan-market-admin" /usr/local/bin/akhuzan-market-admin

# The front end is replaced whole, so files removed upstream do not linger.
install -d -m 0755 /usr/local/share/akhuzan-market
rm -rf /usr/local/share/akhuzan-market/web.new
cp -R "$WEB" /usr/local/share/akhuzan-market/web.new
chown -R root:root /usr/local/share/akhuzan-market/web.new
chmod -R u=rwX,go=rX /usr/local/share/akhuzan-market/web.new
rm -rf /usr/local/share/akhuzan-market/web.old
if [ -d /usr/local/share/akhuzan-market/web ]; then
  mv /usr/local/share/akhuzan-market/web /usr/local/share/akhuzan-market/web.old
fi
mv /usr/local/share/akhuzan-market/web.new /usr/local/share/akhuzan-market/web
rm -rf /usr/local/share/akhuzan-market/web.old

if [ ! -f /etc/akhuzan-market/config.toml ]; then
  install -m 0640 -o root -g akhuzan-market "$HERE/../config.example.toml" /etc/akhuzan-market/config.toml
  echo "wrote /etc/akhuzan-market/config.toml: review it (site_origin above all)"
fi
ENV=/etc/akhuzan-market/akhuzan-market.env
random_hex() {
  od -An -N32 -tx1 /dev/urandom | tr -d ' \n'
}
if [ ! -f "$ENV" ]; then
  install -m 0600 -o root -g root "$HERE/akhuzan-market.env.example" "$ENV"
  # A fresh random secret, so the service starts; keep a copy of it offline.
  echo "AKHUZAN_MARKET_SECRET=$(random_hex)" >> "$ENV"
  echo "wrote $ENV with a new secret: back it up"
fi
if ! grep -q '^AKHUZAN_MARKET_BACKUP_KEY=' "$ENV"; then
  # A separate key for the encrypted backups; without it no backup can be opened.
  echo "AKHUZAN_MARKET_BACKUP_KEY=$(random_hex)" >> "$ENV"
  echo "added a new backup key to $ENV: back it up, apart from the backups"
fi
chmod 0600 "$ENV"

install -m 0644 "$HERE/akhuzan-market.service" /etc/systemd/system/akhuzan-market.service
systemctl daemon-reload
/usr/local/bin/akhuzan-market --config /etc/akhuzan-market/config.toml version
if systemctl is-active --quiet akhuzan-market; then
  systemctl restart akhuzan-market
  echo "upgraded and restarted"
else
  systemctl enable --now akhuzan-market
  echo "started; follow with: journalctl -u akhuzan-market -f"
fi
