#!/bin/bash
# A server with Docker: one installed as it was before there was any other way, then recognised,
# updated and removed by the installer of today, never changed by itself; and one installed with
# `--docker`. `docker-install-try.sh <image of the system> <the packed program>`, run by root.
set -euo pipefail

. "$(dirname "$0")/server-machine.sh"
# The installer as it was before.
before=e3345b567013e1712673071609d5fddbf28516a6

compose() {
    inside docker compose --env-file /etc/anarchy-bot/server.env \
        --file /opt/anarchy-bot/current/docker/compose.yaml "$@"
}

on_failure() {
    inside docker compose -p anarchy logs --tail 60 || true
    inside journalctl --no-pager --lines 60 || true
}
trap on_failure ERR

machine 1g ''
releases
git -c safe.directory="$PWD" fetch --quiet --depth 1 origin "$before"
git -c safe.directory="$PWD" show "$before:docker/install-server.sh" |
    sed "s|^keys=''\$|keys='$(sed -n "s/^keys='\(.*\)'\$/\1/p" "$work/install-server.sh")'|" >"$work/before.sh"
docker cp "$work/before.sh" machine:/root/

inside sh /root/before.sh --name "$name" --yes --from "/root/first/$packed" | tee "$work/said"
check 'installed as before'

# The authority of this test, which the front server makes as it starts.
for _ in $(seq 30); do
    compose exec -T https cat /data/caddy/pki/authorities/local/root.crt >"$work/root.crt" && break
    sleep 1
done
enter
talks
check "talked over HTTPS"

guarded() { inside iptables --check DOCKER-USER --in-interface anarchy0 ! --out-interface anarchy0 --destination 172.16.0.0/12 --jump REJECT; }
guarded
containers=$(inside docker ps --quiet --no-trunc)
install_server --yes --from "/root/first/$packed" | tee "$work/said"
grep -q 'already here' "$work/said"
[[ $containers == "$(inside docker ps --quiet --no-trunc)" ]]
check "run again, it changed nothing"

docker restart machine >/dev/null
booted
talks
guarded
check "back after the machine restarted"

install_server status | tee "$work/said"
grep -q 'The server is working.' "$work/said"

if install_server update --from "/root/strange/$packed" >"$work/said" 2>&1; then
    echo "sums signed by a stranger were taken" && false
fi
cat "$work/said"
grep -q 'not signed by who publishes' "$work/said"
talks
check "refused what a stranger signed"

install_server update --from "/root/second/$packed" | tee "$work/said"
grep -q '^Updated.' "$work/said"
talks
check updated

if install_server update --from "/root/broken/$packed" >"$work/said" 2>&1; then
    echo "a program that does not start was taken" && false
fi
cat "$work/said"
grep -q 'the previous one was restored' "$work/said"
talks
guarded
check "went back from one that does not start"

install_server uninstall --yes
inside docker volume inspect anarchy_data >/dev/null
[[ -z $(inside docker ps --quiet) ]]
inside test ! -e /opt/anarchy-bot
check "removed, keeping the data"
refused 'it is already installed here (docker)' install_server --server --yes
check "a server with Docker is never changed by itself"

install_server --name "$name" --yes --from "/root/first/$packed" >/dev/null
talks
check "installed again over the data"
install_server uninstall --delete-data --yes
[[ -z $(inside docker volume ls --quiet --filter name=anarchy_) ]]
check "removed with the data"

install_server --docker --domain "$name" --yes --from "/root/first/$packed" | tee "$work/said"
compose exec -T https cat /data/caddy/pki/authorities/local/root.crt >"$work/root.crt"
enter
talks
check "installed with --docker"

# --- By the button of the page -----------------------------------------------------------------

# The releases of this try are named beside the program of the image, and served in the container.
cat >"$work/over.yaml" <<'OVER'
services:
  team:
    volumes: ["/root/test-releases:/usr/local/bin/test-releases:ro"]
OVER
docker cp "$work/over.yaml" machine:/root/
docker cp "$work/unpacked/test-releases" machine:/root/
composing=(docker compose --env-file /etc/anarchy-bot/server.env
    --file /opt/anarchy-bot/current/docker/compose.yaml --file /root/over.yaml)
composed() { inside "${composing[@]}" "$@"; }
serve() {
    composed exec --detach --user node team node -e "require('http').createServer((asked, said) => {
        try { said.end(require('fs').readFileSync('/projects/served' + asked.url)) }
        catch { said.statusCode = 404; said.end() }
    }).listen($releases_port, '127.0.0.1')"
    sleep 1
}
served_now() {
    composed exec -T --user node team rm -rf /projects/served
    tar -C "$work" -c served | docker exec -i machine "${composing[@]}" exec -T --user node team tar -x -C /projects
}
kept=/data/private/update/volume
# Whether the server that runs is the one at `$1`.
runs() { composed exec -T --user anarchy team sh -c 'cat /proc/[0-9]*/cmdline | tr "\0" "\n"' | grep -x "$1" >/dev/null; }
of_the_data() { runs "$kept/run/anarchy-bot" && talks; }
nothing_kept() {
    sleep 5
    composed exec -T --user anarchy team test ! -e "$kept/now"
    talks
}

composed up --detach --no-build --wait
until_so 60 talks
serve
echo third >"$work/unpacked/THIRD"
tar -xzf "$work/second/$packed" -C "$work/unpacked" ./anarchy-bot
release third "$work/unpacked"

publish 999.0.0 third stranger
served_now
press
nothing_kept
publish 0.0.1 third
served_now
press
nothing_kept
check "neither a release signed by a stranger nor a lower version is kept"

publish 999.0.0 third
served_now
press
until_so 120 of_the_data
composed exec -T --user anarchy team test -e "$kept/run/THIRD"
refused 'Permission denied' composed exec -T --user node team ls "$kept"
composed restart team
until_so 60 of_the_data
check "updated by the button, into the data, and chosen again at every start"

composed exec -T --user anarchy team sh -c "echo more >>$kept/now/package"
composed restart team
until_so 60 talks
runs "$kept/run/anarchy-bot" && false
check "one that was touched is not run: the program of the image is"

serve
press
until_so 120 of_the_data
# One that passes the try over a copy of the data, and then does not start a server.
printf '#!/bin/sh\n[ "$1" = try ]\n' >"$work/unpacked/anarchy-bot"
release falls "$work/unpacked"
publish 999.0.1 falls
served_now
until_so 30 press
# It is kept, falls twice and is given up, and the one before is run again.
given_up() { composed exec -T --user anarchy team test ! -e "$kept/now" && of_the_data; }
until_so 180 given_up
composed exec -T --user anarchy team test -e "$kept/run/THIRD"
check "went back by itself from one that does not start"

# Removed from the screen: in a container the server erases what it kept, and the program stays.
NODE_EXTRA_CA_CERTS="$work/root.crt" node .github/scripts/remove-from-screen.mjs "https://$name" "$cookie" \
    "$(compose logs --no-log-prefix team | sed -n 's/^or enter the code //p' | tail -n 1)" | tee "$work/said"
grep -qx 'the program stays' "$work/said"
for _ in $(seq 60); do
    [[ $(https --output /dev/null --write-out '%{http_code}' --header "cookie: $cookie" "https://$name/session") == 401 ]] && break
    sleep 1
done
[[ $(https --output /dev/null --write-out '%{http_code}' --header "cookie: $cookie" "https://$name/session") == 401 ]]
check "removed from the screen: who was in is in no more"
install_server uninstall --delete-data --yes

# With no name, at the address of the machine itself. The authority is not asked: it is a network
# of examples, and this is not its test.
direct=203.0.113.5
docker network create --subnet 203.0.113.0/24 examples >/dev/null
docker network connect --ip "$direct" examples machine
inside iptables --insert DOCKER-USER --in-interface anarchy0 --protocol tcp --dport 443 --jump REJECT
if install_server --docker --domain 172.30.0.10 --yes --from "/root/first/$packed" >"$work/said" 2>&1; then
    echo "an address of a private network was taken" && false
fi
install_server --docker --domain "$direct" --yes --from "/root/first/$packed" | tee "$work/said"
grep -q "https://$direct/enter?once=" "$work/said"
[[ $(curl --silent --output /dev/null --write-out '%{redirect_url}' "http://$direct/") == "https://$direct/" ]]
compose exec -T team anarchy-bot health | tee "$work/said"
grep -q 'certificate: none yet' "$work/said"
[[ $(inside docker ps --quiet | wc -l) == 1 ]]
check "at an address, the program answers by itself"
install_server uninstall --delete-data --yes
