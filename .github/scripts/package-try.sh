#!/bin/sh
# Installs a package of the system on a clean machine, twice, over an older one, opens it, removes
# it keeping the data and, where the system has a way to ask for it, deletes that too.
# `package-try.sh <image> <deb|rpm> <folder with the package> <folder with an older one> <x64|arm64>`,
# run with Docker. Inside the container it runs itself.
set -eu

if [ "${1:-}" != inside ]; then
    # To read which program each process runs.
    docker run --rm --cap-add SYS_PTRACE --volume "$(realpath "$0"):/try.sh:ro" --volume "$(realpath "$3"):/new:ro" \
        --volume "$(realpath "$4"):/old:ro" "$1" sh /try.sh inside "$2" "$5"
    exit
fi

kind=$2
new=/new/anarchy-bot-linux-$3.$kind
old=/old/anarchy-bot-linux-$3.$kind
data=/home/someone/.local/share/anarchy-bot
check() { echo "ok: $1"; }
# A test never talks to the real service of accounts, nor to who makes anarchy.
as_person() {
    runuser -u someone -- env HOME=/home/someone ANARCHY_NO_ACCOUNTS=1 ANARCHY_NO_REPORTS=1 \
        ANARCHY_NO_MAP=1 "$@"
}
running() {
    for process in /proc/[0-9]*; do
        case $(readlink "$process/exe" 2>/dev/null) in
            /usr/lib/anarchy-bot/anarchy-bot*) return 0 ;;
        esac
    done
    return 1
}
if [ "$kind" = deb ]; then
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    put() { apt-get install -qq --yes --no-install-recommends --allow-downgrades "$@" >/dev/null; }
    again() { put --reinstall "$1"; }
    take() { apt-get remove -qq --yes anarchy-bot >/dev/null; }
    listed() { dpkg-query -W -f='${Version}' anarchy-bot; }
else
    put() { dnf install -q -y --setopt=install_weak_deps=False "$@" >/dev/null; }
    again() { dnf reinstall -q -y "$1" >/dev/null; }
    take() { dnf remove -q -y anarchy-bot >/dev/null; }
    listed() { rpm -q --qf '%{VERSION}' anarchy-bot; }
fi
useradd --create-home someone

started=$(date +%s)
put "$old"
echo "installed, with what it needs, in $(($(date +%s) - started)) s"
before=$(listed)
check "installed version $before on a clean machine"
test -f /usr/share/applications/anarchy-bot.desktop
test -f /usr/share/icons/hicolor/scalable/apps/anarchy-bot.svg
check 'with its icon and name in the menu'
as_person anarchy-bot start
as_person anarchy-bot health
test -f "$data/anarchy.db"
check 'it starts with no window and is well'
if as_person anarchy-bot update >/tmp/said 2>&1; then false; fi
grep -q 'package of the system' /tmp/said
check 'its own commands say that the system changes it'
echo mine >"$data/kept"
# What the program leaves to start with the computer, which this machine cannot do itself.
unit=/home/someone/.config/systemd/user/anarchy-bot.service
as_person mkdir -p "$(dirname "$unit")"
echo 'ExecStart="/usr/lib/anarchy-bot/anarchy-bot" "start"' | as_person tee "$unit" >/dev/null

put "$new"
test "$(listed)" != "$before"
running
test -f "$unit"
check 'installed over an older one, which goes on running'
again "$new"
test "$(cat "$data/kept")" = mine
check 'installed twice, keeping the data'

take
test ! -e /usr/lib/anarchy-bot/anarchy-bot
test ! -e /usr/bin/anarchy-bot
test ! -e "$unit"
sleep 2
if running; then false; fi
test "$(cat "$data/kept")" = mine
check 'removed: nothing runs or starts again, and the data stays'

put "$new"
as_person anarchy-bot start
as_person anarchy-bot health
check 'installed again over what was kept'
if [ "$kind" = deb ]; then
    apt-get purge -qq --yes anarchy-bot >/dev/null
    test ! -e "$data"
    check 'purged, the data is gone'
else
    take
    test "$(cat "$data/kept")" = mine
    check 'removed again, and the data is still there'
fi
