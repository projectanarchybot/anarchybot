#!/bin/bash
# Puts what was built on this runner on a server of one's own, as a person would, without Docker:
# refuses what it has to, installs, enters by HTTPS from outside, tries as a bot to reach what it
# must not, restarts, updates, fails an update and removes.
# `server-install-try.sh <image of the system> <the packed program> [tools]`, run by root. With
# `tools`, Claude Code and Codex are also put by their official installers, and a browser.
set -euo pipefail

. "$(dirname "$0")/server-machine.sh"
tools=${3:-}
state=/var/lib/anarchy-bot

on_failure() {
    inside journalctl --no-pager --lines 80 || true
    inside systemctl --no-pager status anarchy-bot anarchy-bot-guard || true
}
trap on_failure ERR

# A terminal is asked at, through `script`; python stands for what else listens on a machine, and
# D-Bus, which a server has, for what listens to root there.
machine 4g 'python3 curl ca-certificates bsdutils procps dbus'
# The kernel under the machine is the runner's, of Ubuntu: it is let do what one of Debian does,
# which the sandbox of a browser asks.
[[ -z $tools ]] || sysctl -qw kernel.apparmor_restrict_unprivileged_userns=0 || true
releases

# A certificate of the person, from an authority of this try.
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=try -keyout "$work/authority.key" \
    -out "$work/root.crt" 2>/dev/null
openssl req -newkey rsa:2048 -nodes -subj "/CN=$name" -keyout "$work/key.pem" -out "$work/asked.csr" 2>/dev/null
openssl x509 -req -in "$work/asked.csr" -CA "$work/root.crt" -CAkey "$work/authority.key" -days 2 \
    -set_serial 1 -extfile <(printf 'subjectAltName=DNS:%s\n' "$name") -out "$work/chain.pem" 2>/dev/null
inside mkdir /srv/certificate
docker cp "$work/chain.pem" machine:/srv/certificate/
docker cp "$work/key.pem" machine:/srv/certificate/
inside chmod 644 /srv/certificate/chain.pem /srv/certificate/key.pem

quiet=(--no-tools --no-browser)
[[ -z $tools ]] || quiet=()
given=(--domain "$name" --certificate /srv/certificate/chain.pem --certificate-key /srv/certificate/key.pem)
first=(--yes "${given[@]}" --from "/root/first/$packed" "${quiet[@]}")
bot() { inside anarchy-bot as-bots "$@"; }

docker run --rm --volume "$work/install-server.sh:/install.sh:ro" "$system" \
    sh /install.sh --server --yes >"$work/said" 2>&1 && false
cat "$work/said"
grep -q 'does not run systemd' "$work/said"
check 'says that a machine without systemd is not for it'

refused 'say --yes' inside sh /root/install-server.sh
printf 'n\n' | docker exec -i machine script -qec 'cat /root/install-server.sh | sh -s -- --server' /dev/null >"$work/said" ||
    true
cat "$work/said"
grep -q 'This will:' "$work/said"
grep -q 'nothing was changed' "$work/said"
inside test ! -e /opt/anarchy-bot
check 'piped, it asks at the terminal, and No changes nothing'

docker exec --detach machine python3 -m http.server 443
sleep 1
refused 'port 443, where HTTPS answers, is taken by python3' install_server "${first[@]}"
inside pkill -f 'http.server 443'
check 'says who holds the port of HTTPS'

inside mkdir -p "$state"
inside mount -t tmpfs -o size=60m tmpfs "$state"
refused 'the disk is full' install_server "${first[@]}"
inside umount "$state"
check 'says that the disk is full'

refused 'no way to reach github.com' inside env https_proxy=http://127.0.0.1:9 \
    sh /root/install-server.sh --yes "${given[@]}" --no-tools
check 'says that there is no internet'

# Stopped in the middle, with whatever it had started: running it again goes on. Stopped once it has
# chosen a port and written it down, with the rest still to put; what it said is shown if it had
# ended by itself before.
inside sh -c "setsid sh /root/install-server.sh ${first[*]} >/root/stopped 2>&1 & pid=\$!
    until grep -q '^PORT=' /etc/anarchy-bot/server.env 2>/dev/null || ! kill -0 \$pid; do sleep 0.1; done
    kill -KILL -\$pid || { cat /root/stopped; exit 1; }"

# Who holds the usual port of the machine is left alone, and another is chosen and kept.
docker exec --detach machine python3 -m http.server --bind 127.0.0.1 4317
sleep 1
install_server "${first[@]}" | tee "$work/said"
grep -q 'HTTPS on' "$work/said"
inside grep -qx 'PORT=4319' /etc/anarchy-bot/server.env
check 'installed, after being stopped in the middle, on a port that nobody had'
enter
talks
check 'entered by HTTPS with no terminal left to do anything'

inside anarchy-bot | tee "$work/said"
grep -q "https://$name" "$work/said"
inside anarchy-bot status
check 'anarchy-bot says how it stands'
inside grep -qx 'ANARCHY_NO_ACCOUNTS=1' /etc/anarchy-bot/server.env
inside grep -qx 'ANARCHY_NO_REPORTS=1' /etc/anarchy-bot/server.env
check 'what was asked to stay off is kept for the server'
inside anarchy-bot setup --yes --no-tools --no-browser | tee "$work/said"
grep -q "https://$name/enter?once=" "$work/said"
talks
check 'setup puts right what is not and ends saying how to get in'

pid=$(inside systemctl show --property MainPID --value anarchy-bot)
[[ $(inside ps -o user= -p "$pid") == anarchy ]]
# What it starts gets its environment: a claude or a codex is named there by this, for a newer one.
inside sh -c "! tr '\0' '\n' </proc/$pid/environ | grep -q '^ANARCHY_PROGRAM='"
[[ $(bot id -un) == anarchy-bots ]]
bot sh -c "! ls $state/data/private && ! cat $state/data/private/anarchy.db >/dev/null && ! touch $state/data/files/x"
inside sh -c "mkdir $state/data/files/try && echo ok >$state/data/files/try/f && chown -R anarchy: $state/data/files/try"
bot sh -c "cat $state/data/files/try/f"
bot sh -c '! sudo -n true && ! touch /opt/anarchy-bot/x /etc/anarchy-bot/x'
check 'the bots are not the server, and do not reach what it keeps'

# As the server itself starts them: its user, its powers, its namespaces.
served() {
    inside nsenter --target "$pid" --mount --net -- setpriv --reuid anarchy --regid anarchy \
        --clear-groups --inh-caps -all,+setuid,+setgid --ambient-caps -all,+setuid,+setgid -- "$@"
}
served /opt/anarchy-bot/agent/run id -un | grep -x anarchy-bots
served /opt/anarchy-bot/agent/run cat /proc/self/status | grep 'Cap\(Prm\|Eff\|Amb\)\|NoNewPrivs' | tee "$work/said"
[[ $(grep -c 0000000000000000 "$work/said") == 3 ]]
grep -q 'NoNewPrivs:.*1' "$work/said"
check 'what the server starts has no powers'
inside test -S /run/dbus/system_bus_socket
refused 'No such file' inside nsenter --target "$pid" --mount -- ls /run/systemd/private
refused 'No such file' inside nsenter --target "$pid" --mount -- ls /run/dbus
# Nothing else of it either: at most `systemd`, where what resolves names stays, on a machine that
# keeps that there.
seen=$(inside nsenter --target "$pid" --mount -- ls /run)
echo "of /run the server sees: ${seen:-nothing}"
[[ -z $seen || $seen == systemd ]]
inside sh -c "test ! -e /run/systemd/resolve/resolv.conf ||
    nsenter --target $pid --mount -- test -e /run/systemd/resolve/resolv.conf"
check 'the server sees nothing that listens to root'

# The address where hosting companies answer about a machine, and one of a network near, made
# here: a space apart, at the end of a cable.
inside sh -c 'ip netns add cloud && ip link add near type veth peer name far && ip link set far netns cloud &&
    ip addr add 169.254.169.253/30 dev near && ip addr add 10.9.9.1/30 dev near && ip link set near up &&
    ip netns exec cloud ip addr add 169.254.169.254/30 dev far &&
    ip netns exec cloud ip addr add 10.9.9.2/30 dev far && ip netns exec cloud ip link set far up'
docker exec --detach machine ip netns exec cloud python3 -m http.server 80
docker exec --detach machine python3 -m http.server --bind 127.0.0.1 8099
docker exec --detach machine python3 -m http.server --bind 0.0.0.0 8100
sleep 2
for near in http://169.254.169.254 http://10.9.9.2 http://127.0.0.1:8099 "http://$address:8100" http://127.0.0.1:4317/; do
    inside curl --silent --show-error --max-time 5 --output /dev/null "$near"
done
for near in http://169.254.169.254 http://10.9.9.2 http://127.0.0.1:8099 "http://$address:8100" http://127.0.0.1:4317/; do
    if bot curl --silent --max-time 5 --output /dev/null "$near"; then
        echo "a bot reached $near" && false
    fi
done
check 'the bots reach nothing near, nor what else listens on the machine'
bot curl --silent --show-error --max-time 5 --output /dev/null http://127.0.0.1:4319/health
bot sh -c 'python3 -m http.server --bind 127.0.0.1 8101 >/dev/null 2>&1 & sleep 1
    curl --silent --show-error --max-time 5 --output /dev/null http://127.0.0.1:8101; got=$?; kill $!; exit $got'
bot curl --silent --show-error --max-time 30 --output /dev/null https://github.com
check 'they reach the internet, the server and what they run themselves'

if [[ -n $tools ]]; then
    bot claude --version
    bot codex --version
    check 'Claude Code and Codex, by their official installers, for the bots'
    # Left in the foreground of the terminal, or it is stopped as soon as it touches it.
    inside script -qec 'timeout --foreground 40 anarchy-bot account claude' /dev/null >"$work/said" 2>&1 || true
    cat "$work/said"
    grep -q 'https://' "$work/said"
    grep -q '▀\|▄' "$work/said"
    check 'an account is entered by a link and a drawing for the camera'
    inside test -L /opt/anarchy-bot/agent/chromium
    served timeout 60 /opt/anarchy-bot/agent/chromium --headless=new --disable-dev-shm-usage \
        --user-data-dir="$state/bots/browser/try" --dump-dom about:blank | grep -q '<body>'
    check 'the bots have a browser, in its own sandbox'
fi

docker restart machine >/dev/null
booted
talks
inside systemctl is-active --quiet anarchy-bot-guard
inside nft list table inet anarchy_bot >/dev/null
check 'back after the machine restarted, still closed to what is near'

# Only the server itself: systemd may refuse to end what it started, in a container.
inside sh -c 'kill -KILL "$(systemctl show --property MainPID --value anarchy-bot)"'
sleep 4
talks
check 'back after the server fell'

refused 'not signed by who publishes' install_server update --from "/root/strange/$packed"
talks
check 'refused what a stranger signed'

install_server update --from "/root/second/$packed" | tee "$work/said"
grep -q '^Updated.' "$work/said"
talks
check updated

refused 'the previous one was restored' install_server update --from "/root/broken/$packed"
talks
check 'went back from one that does not start'

# --- By the button of the page -----------------------------------------------------------------

program=/opt/anarchy-bot/current
asks=$state/data/private/update
# What is served from here on; the server and who changes the program both ask for it.
served_now() {
    inside rm -rf /srv/releases
    docker cp "$work/served" machine:/srv/releases
}
# Who changes the program has ended, and removed what asked for it.
rested() {
    [[ $(inside systemctl show --property ActiveState --value anarchy-bot-update.service) =~ ^(inactive|failed)$ ]]
}
# As a server taken over could: whatever it likes, where it may write.
forge() {
    until_so 120 rested
    inside systemctl reset-failed anarchy-bot-update.service 2>/dev/null || true
    inside rm -f /opt/anarchy-bot/updates/result
    inside setpriv --reuid anarchy --regid anarchy --clear-groups sh -c "mkdir -p $asks && cd $asks && $1"
}
says() { [[ $(inside cat /opt/anarchy-bot/updates/result 2>/dev/null) == "$1" ]]; }
# What it answered is written before it ends, and a request made meanwhile would not be heard.
answered() {
    until_so 240 says "$1" && until_so 60 rested && return 0
    inside cat /opt/anarchy-bot/updates/result || true
    inside journalctl --unit anarchy-bot-update --no-pager --lines 40 || true
    return 1
}
unchanged() {
    inside test ! -e "$program/THIRD"
    inside test ! -e "$asks/wanted"
    talks
}

inside systemctl is-active --quiet anarchy-bot-update.path
docker exec --detach machine python3 -m http.server --bind 127.0.0.1 "$releases_port" --directory /srv/releases
echo third >"$work/unpacked/THIRD"
tar -xzf "$work/second/$packed" -C "$work/unpacked" ./anarchy-bot
release third "$work/unpacked"

publish 999.0.0 third stranger
served_now
forge 'echo "version=999.0.0 address=http://127.0.0.1:1 path=/etc" >wanted'
answered 'failed checksum'
unchanged
press
sleep 5
unchanged
check 'a release signed by a stranger is taken neither by the button nor by a forged request'

publish 0.0.1 third
served_now
forge 'echo version=0.0.1 >wanted'
answered current
unchanged
sum=$(inside sha256sum /etc/shadow)
forge 'ln -s /etc/shadow wanted && mkdir wanted-test'
answered current
unchanged
[[ $sum == "$(inside sha256sum /etc/shadow)" ]]
inside test ! -e "$asks/wanted-test"
check 'never a lower version, and what is put in place of the request is only removed'

publish 999.0.0 third
served_now
until_so 120 rested
inside rm -f /opt/anarchy-bot/updates/result
inside systemctl reset-failed anarchy-bot-update.service 2>/dev/null || true
press
answered done
inside test -e "$program/THIRD"
until_so 60 talks
pid=$(inside systemctl show --property MainPID --value anarchy-bot)
refused 'Read-only\|Permission denied' served touch /opt/anarchy-bot/updates/x
refused 'Read-only\|Permission denied' served touch "$program/x"
check 'updated by the button, by a server that may not write its program'

publish 999.0.1 broken
served_now
until_so 120 rested
inside rm -f /opt/anarchy-bot/updates/result
until_so 30 press
answered back
inside test -e "$program/THIRD"
until_so 60 talks
check 'went back by itself from one that does not start, asked by the button'

# Turned off in the middle of a change: the new one half there, or the one before moved away.
inside cp -a "$program" /opt/anarchy-bot/previous
inside sh -c "rm $program/anarchy-bot && printf '#!/bin/sh\nexit 1\n' >$program/anarchy-bot &&
    chmod 755 $program/anarchy-bot && touch /opt/anarchy-bot/updates/unproven"
inside rm /opt/anarchy-bot/updates/result
inside systemctl start anarchy-bot-update.service
answered back
until_so 60 talks
inside mv "$program" /opt/anarchy-bot/previous
inside systemctl start anarchy-bot-update.service
inside test -e "$program/THIRD"
check 'a change cut in the middle is put right'

# The rule the "Allow" button writes, which is to go with the program.
rule=/etc/polkit-1/rules.d/49-anarchy-bot-awake.rules
inside mkdir -p /etc/polkit-1/rules.d
inside touch "$rule"
inside anarchy-bot uninstall --yes
inside test ! -e "$rule"
inside test ! -e /opt/anarchy-bot
inside test ! -e /usr/local/bin/anarchy-bot
inside test ! -e /etc/systemd/system/anarchy-bot-update.path
inside test -f "$state/data/private/anarchy.db"
inside sh -c '! nft list table inet anarchy_bot'
check 'removed, keeping the data'

install_server --yes "${given[@]}" --from "/root/first/$packed" "${quiet[@]}" >/dev/null
talks
check 'installed again over the data'

# Removed from the screen: the server erases what it kept, and the system takes the program, the
# services and the users away, with nothing typed.
leave_proof "$state/data/private" inside setpriv --reuid anarchy --regid anarchy --clear-groups
NODE_EXTRA_CA_CERTS="$work/root.crt" node .github/scripts/remove-from-screen.mjs "https://$name" "$cookie" "$proof" |
    tee "$work/said"
grep -qx 'the program goes too' "$work/said"
for _ in $(seq 60); do inside sh -c "test -e '$state' || getent passwd anarchy-bots >/dev/null" || break; sleep 1; done
inside test ! -e "$state"
inside test ! -e /etc/anarchy-bot
inside test ! -e /opt/anarchy-bot
inside test ! -e /usr/local/bin/anarchy-bot
for unit in anarchy-bot.service anarchy-bot-guard.service anarchy-bot-update.path anarchy-bot-update.service; do
    inside test ! -e "/etc/systemd/system/$unit"
done
inside sh -c '! getent passwd anarchy && ! getent passwd anarchy-bots'
inside sh -c '! nft list table inet anarchy_bot'
check 'removed from the screen: nothing of it is left'
