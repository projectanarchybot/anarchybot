#!/bin/bash
# Puts what was built on this runner on a computer, as a person would: in their folder, with no
# password. Then enters, updates, fails an update and removes.
# `computer-install-try.sh <the packed program>`, run by a user who is not root, with the services
# of systemd of their own.
set -euo pipefail

archive=$1
work=$(mktemp -d)
packed=$(basename "$archive")
own=$HOME/.local/lib/anarchy-bot
data=$HOME/.local/share/anarchy-bot
program=$HOME/.local/bin/anarchy-bot

# A test never talks to the real service of accounts, nor to who makes anarchy.
export ANARCHY_NO_ACCOUNTS=1 ANARCHY_NO_REPORTS=1 ANARCHY_NO_MAP=1
check() { echo "ok: $1"; }
on_failure() {
    cat "$data/server.log" || true
}
trap on_failure ERR

mkdir "$work/unpacked"
tar -xzf "$archive" -C "$work/unpacked"
key=$(sh release/sign.sh keys "$work/key")
sed -i "s|^keys='.*'\$|keys='$key'|" "$work/unpacked/linux/install.sh"
cp "$work/unpacked/linux/install.sh" "$work/install.sh"
release() {
    mkdir "$work/$1"
    tar --create --gzip --file "$work/$1/$packed" --directory "$work/unpacked" .
    (cd "$work/$1" && sha256sum ./*.tar.gz | sed 's| \./| |' >SHA256SUMS)
    sh release/sign.sh sign "$work/key" "$work/$1/SHA256SUMS"
}
release first
echo again >"$work/unpacked/AGAIN"
release second
printf '#!/bin/sh\nexit 1\n' >"$work/unpacked/anarchy-bot"
release broken

install() { sh "$work/install.sh" --computer --yes --no-tools --from "$work/first/$packed"; }
install | tee "$work/said"
grep -q 'Icon in the menu' "$work/said"
link=$(grep -o 'http://127.0.0.1:[0-9]*/enter?once=[0-9a-f]*' "$work/said")
[[ $(curl --silent --output /dev/null --write-out '%{http_code}' "$link") == 303 ]]
"$program" health
"$program" | tee "$work/said"
grep -q '127.0.0.1' "$work/said"
test -f "$HOME/.local/share/applications/anarchy-bot.desktop"
test -f "$HOME/.local/share/icons/hicolor/scalable/apps/anarchy-bot.svg"
systemctl --user is-enabled --quiet anarchy-bot.service
check 'installed with no password, in the menu, starting with the computer'

"$program" setup --yes --no-tools | tee "$work/said"
grep -q 'enter?once=' "$work/said"
"$program" health
check 'setup puts right what is not and ends saying how to get in'

"$program" update --from "$work/second/$packed" | tee "$work/said"
grep -q '^Updated.' "$work/said"
"$program" health
test -f "$own/current/AGAIN"
check 'updated by its own command'

if "$program" update --from "$work/broken/$packed" >"$work/said" 2>&1; then
    echo "a program that does not start was taken" && false
fi
cat "$work/said"
grep -q 'the previous one was restored' "$work/said"
"$program" health
check 'went back from one that does not start'

"$program" uninstall --yes
test ! -e "$own"
test ! -e "$program"
test -f "$data/anarchy.db"
if systemctl --user is-enabled --quiet anarchy-bot.service 2>/dev/null; then false; fi
if curl --silent --max-time 3 http://127.0.0.1:4317/; then false; fi
check 'removed, keeping the data'

install >/dev/null
"$program" health
"$program" uninstall --delete-data --yes
test ! -e "$data"
check 'installed again and removed with the data'

# Removed from the screen: what it kept is erased, and its installer takes the program away.
install | tee "$work/said"
link=$(grep -o 'http://127.0.0.1:[0-9]*/enter?once=[0-9a-f]*' "$work/said")
cookie=$(curl --silent --output /dev/null --dump-header - "$link" | tr -d '\r' |
    sed -n 's/^set-cookie: \([^;]*\).*/\1/Ip')
node .github/scripts/remove-from-screen.mjs "${link%/enter*}" "$cookie" | tee "$work/said"
grep -qx 'the program goes too' "$work/said"
for _ in $(seq 60); do [[ -e $own || -e $data ]] || break; sleep 1; done
cat "$HOME/.local/share/anarchy-bot-removal.log" || true
test ! -e "$own"
test ! -e "$program"
test ! -e "$data"
if systemctl --user is-enabled --quiet anarchy-bot.service 2>/dev/null; then false; fi
check 'removed from the screen, with the program'
