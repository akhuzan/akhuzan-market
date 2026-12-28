#!/bin/sh
# Install or upgrade the rehearsal site beside the live one: its own user, program, front
# end, secrets, data and port. It touches nothing of the live site.
#
#   sudo sh deploy/rehearsal/install.sh path/to/akhuzan-market [2|3|4]
#
# Up to four stand side by side, each a site of its own for a line of rehearsal that runs at
# the same time as the others: campaign (8770), campaign2 (8771), campaign3 (8772) and
# campaign4 (8773).
set -eu
BIN=${1:-} N=${2:-}
[ -n "$BIN" ] && [ -f "$BIN" ] || { echo "usage: sudo sh deploy/rehearsal/install.sh path/to/akhuzan-market [2|3|4]" >&2; exit 1; }
case "$N" in '') PORT=8770 ;; 2) PORT=8771 ;; 3) PORT=8772 ;; 4) PORT=8773 ;; *) echo "which one: nothing, 2, 3 or 4" >&2; exit 1 ;; esac
[ "$(id -u)" -eq 0 ] || { echo "run as root (sudo)" >&2; exit 1; }
HERE=$(cd "$(dirname "$0")" && pwd)
NAME=akhuzan-market-campaign$N
# The files are written for the first; the others are the same with their own names.
own() { sed -e "s/akhuzan-market-campaign/$NAME/g" -e "s/127\.0\.0\.1:8770/127.0.0.1:$PORT/" -e "s/127\.0\.0\.1:8780/127.0.0.1:$((PORT + 10))/" -e "s#//campaign\.#//campaign$N.#" "$1"; }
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
if ! grep -q '^AKHUZAN_CAMPAIGN_ADMIN=' /etc/$NAME/$NAME.env; then
  echo "AKHUZAN_CAMPAIGN_ADMIN=$(random_hex)" >> /etc/$NAME/$NAME.env
fi
if [ ! -f /etc/$NAME/config.toml ]; then
  own "$HERE/config.toml" > /etc/$NAME/config.toml.new
  chown root:$NAME /etc/$NAME/config.toml.new
  chmod 0640 /etc/$NAME/config.toml.new
  mv /etc/$NAME/config.toml.new /etc/$NAME/config.toml
fi
if ! grep -q '^admin_listen' /etc/$NAME/config.toml; then
  sed -i "s/^secret = \"env:AKHUZAN_CAMPAIGN_SECRET\"\$/&\nadmin_token = \"env:AKHUZAN_CAMPAIGN_ADMIN\"\nadmin_listen = \"127.0.0.1:$((PORT + 10))\"/" /etc/$NAME/config.toml
fi
install -m 0755 "$HERE/campaign-site" /usr/local/bin/campaign-site$N
own "$HERE/akhuzan-market-campaign.service" > /etc/systemd/system/$NAME.service
chmod 0644 /etc/systemd/system/$NAME.service
systemctl daemon-reload
systemctl enable $NAME >/dev/null 2>&1
systemctl restart $NAME
echo installed
