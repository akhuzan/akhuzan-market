#!/bin/sh
# Install or upgrade the rehearsal site beside the live one: its own user, program, front
# end, secrets, data and port (8770). It touches nothing of the live site.
#
#   sudo sh deploy/rehearsal/install.sh path/to/akhuzan-market
set -eu
BIN=${1:-}
[ -n "$BIN" ] && [ -f "$BIN" ] || { echo "usage: sudo sh deploy/rehearsal/install.sh path/to/akhuzan-market" >&2; exit 1; }
[ "$(id -u)" -eq 0 ] || { echo "run as root (sudo)" >&2; exit 1; }
HERE=$(cd "$(dirname "$0")" && pwd)
NAME=akhuzan-market-campaign
id $NAME >/dev/null 2>&1 || useradd --system --home-dir /var/lib/$NAME --shell /usr/sbin/nologin $NAME
install -d -m 0750 -o root -g $NAME /etc/$NAME
install -d -m 0700 -o $NAME -g $NAME /var/lib/$NAME
install -d -m 0755 /usr/local/share/$NAME
install -m 0755 "$BIN" /usr/local/share/$NAME/akhuzan-market.new
mv /usr/local/share/$NAME/akhuzan-market.new /usr/local/share/$NAME/akhuzan-market
rm -rf /usr/local/share/$NAME/web.new
cp -R "$HERE/../../web" /usr/local/share/$NAME/web.new
chown -R root:root /usr/local/share/$NAME/web.new
chmod -R u=rwX,go=rX /usr/local/share/$NAME/web.new
rm -rf /usr/local/share/$NAME/web
mv /usr/local/share/$NAME/web.new /usr/local/share/$NAME/web
random_hex() { od -An -N32 -tx1 /dev/urandom | tr -d ' \n'; }
if [ ! -f /etc/$NAME/$NAME.env ]; then
  umask 077
  { echo "AKHUZAN_CAMPAIGN_SECRET=$(random_hex)"; echo "AKHUZAN_CAMPAIGN_TOKEN=$(random_hex)"; } > /etc/$NAME/$NAME.env
fi
[ -f /etc/$NAME/config.toml ] || install -m 0640 -o root -g $NAME "$HERE/config.toml" /etc/$NAME/config.toml
install -m 0755 "$HERE/campaign-site" /usr/local/bin/campaign-site
install -m 0644 "$HERE/$NAME.service" /etc/systemd/system/$NAME.service
systemctl daemon-reload
systemctl enable $NAME >/dev/null 2>&1
systemctl restart $NAME
echo installed
