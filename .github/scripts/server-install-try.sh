#!/bin/bash
# Puts what was built on this runner on a server of one's own, as a person would: a machine of
# Debian or Ubuntu with systemd and 1 GB of memory, which is a container here. Then enters by HTTPS
# from outside it, restarts it, updates, fails an update and removes.
# `server-install-try.sh <image of the system> <the packed program>`, run by root.
set -euo pipefail

system=$1 archive=$2
name=team.localhost
address=172.30.0.10
work=$(mktemp -d)

check() { echo "ok: $1"; }
# In the machine.
inside() { docker exec machine "$@"; }
# A test never talks to the real service of accounts.
install_server() { inside env ANARCHY_NO_ACCOUNTS=1 sh /root/install-server.sh "$@"; }
compose() {
    inside docker compose --env-file /etc/anarchy-bot/server.env \
        --file /opt/anarchy-bot/current/docker/compose.yaml "$@"
}

on_failure() {
    inside docker compose -p anarchy logs --tail 60 || true
    inside journalctl --no-pager --lines 60 || true
}
trap on_failure ERR

printf 'FROM %s\nRUN apt-get update && apt-get install -y --no-install-recommends systemd systemd-sysv iproute2 openssl\nCMD ["/sbin/init"]\n' "$system" |
    docker build --quiet --tag machine -
docker network create --subnet 172.30.0.0/24 outside >/dev/null
# Docker inside keeps its images on volumes: it cannot stack its filesystem on the one of a container.
docker run --detach --name machine --hostname server --privileged --cgroupns private \
    --tmpfs /run --tmpfs /run/lock --volume machine-docker:/var/lib/docker \
    --volume machine-containerd:/var/lib/containerd --memory 1g --memory-swap 1g \
    --network outside --ip "$address" --add-host "$name:$address" machine >/dev/null

booted() {
    for _ in $(seq 120); do
        case $(inside systemctl is-system-running 2>/dev/null || true) in
            running | degraded) return 0 ;;
        esac
        sleep 1
    done
    return 1
}
booted
# This runner is the computer of the person, which knows the name.
echo "$address $name" >>/etc/hosts

# The keys of this test, made and used with the tool of the owner, and written into the installer as
# the packaging writes ours.
key=$(sh release/sign.sh keys "$work/key")
sh release/sign.sh keys "$work/stranger" >/dev/null
sed "s|^keys=''\$|keys='$key'|" docker/install-server.sh >"$work/install-server.sh"
grep -qxF "keys='$key'" "$work/install-server.sh"

# Four releases: the one built, another of it, one that does not start and one signed by a stranger.
release() {
    mkdir -p "$work/$1"
    tar --create --gzip --file "$work/$1/$(basename "$archive")" --directory "$2" .
    (cd "$work/$1" && sha256sum ./*.tar.gz | sed 's| \./| |' >SHA256SUMS)
    sh release/sign.sh sign "$work/${3:-key}" "$work/$1/SHA256SUMS"
    docker cp "$work/$1" "machine:/root/$1"
}
mkdir "$work/unpacked"
tar -xzf "$archive" -C "$work/unpacked"
release first "$work/unpacked"
echo again >"$work/unpacked/AGAIN"
release second "$work/unpacked"
release strange "$work/unpacked" stranger
printf '#!/bin/sh\nexit 1\n' >"$work/unpacked/anarchy-bot"
release broken "$work/unpacked"
docker cp "$work/install-server.sh" machine:/root/
packed=$(basename "$archive")

install_server --name "$name" --yes --from "/root/first/$packed" | tee "$work/said"
check installed

# The authority of this test, which the front server makes as it starts.
for _ in $(seq 30); do
    compose exec -T https cat /data/caddy/pki/authorities/local/root.crt >"$work/root.crt" && break
    sleep 1
done
# Said again to curl, which takes a name of `.localhost` for this computer, whatever its hosts say.
https() {
    curl --silent --show-error --cacert "$work/root.crt" --resolve "$name:443:$address" \
        --retry 30 --retry-all-errors --retry-delay 1 "$@"
}
link=$(grep -o "https://$name/enter?once=[0-9a-f]*" "$work/said")
cookie=$(https --fail --output /dev/null --dump-header - "$link" | tr -d '\r' |
    sed -n 's/^set-cookie: \([^;]*\).*/\1/Ip')
[[ -n $cookie ]]
check "entered by HTTPS"

# Still in, over HTTPS and the live channel.
talks() {
    https --fail --output /dev/null --header "cookie: $cookie" "https://$name/session"
    NODE_EXTRA_CA_CERTS="$work/root.crt" timeout 30 node -e '
        const socket = new WebSocket(`wss://${process.argv[1]}/live`, {
            headers: { cookie: process.argv[2], origin: `https://${process.argv[1]}` },
        });
        socket.onopen = () => socket.send(JSON.stringify({ type: "start", open: [] }));
        socket.onmessage = ({ data }) => JSON.parse(data).type === "welcome" && process.exit(0);
        socket.onerror = socket.onclose = () => process.exit(1);
    ' "$name" "$cookie"
}
talks
check "talked over HTTPS"

guarded() { inside iptables --check DOCKER-USER --in-interface anarchy0 ! --out-interface anarchy0 --destination 172.16.0.0/12 --jump REJECT; }
guarded
containers=$(inside docker ps --quiet --no-trunc)
install_server --yes --from "/root/first/$packed"
[[ $containers == "$(inside docker ps --quiet --no-trunc)" ]]
check "run again, it changed nothing"

docker restart machine >/dev/null
booted
talks
guarded
check "back after the machine restarted"

install_server status | tee "$work/said"
grep -q 'The server is well.' "$work/said"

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
grep -q 'the one before is back' "$work/said"
talks
guarded
check "went back from one that does not start"

install_server uninstall --yes
inside docker volume inspect anarchy_data >/dev/null
[[ -z $(inside docker ps --quiet) ]]
inside test ! -e /opt/anarchy-bot
check "removed, keeping the data"

install_server --name "$name" --yes --from "/root/first/$packed" >/dev/null
talks
check "installed again over the data"
install_server uninstall --delete-data --yes
[[ -z $(inside docker volume ls --quiet --filter name=anarchy_) ]]
check "removed with the data"

# With no name, at the address of the machine itself. The authority is not asked: it is a network
# of examples, and this is not its test.
direct=203.0.113.5
docker network create --subnet 203.0.113.0/24 examples >/dev/null
docker network connect --ip "$direct" examples machine
inside iptables --insert DOCKER-USER --in-interface anarchy0 --protocol tcp --dport 443 --jump REJECT
if install_server --name 172.30.0.10 --yes --from "/root/first/$packed" >"$work/said" 2>&1; then
    echo "an address of a private network was taken" && false
fi
install_server --name "$direct" --yes --from "/root/first/$packed" | tee "$work/said"
grep -q "https://$direct/enter?once=" "$work/said"
[[ $(curl --silent --output /dev/null --write-out '%{redirect_url}' "http://$direct/") == "https://$direct/" ]]
compose exec -T team anarchy-bot health | tee "$work/said"
grep -q 'certificate: none yet' "$work/said"
[[ $(inside docker ps --quiet | wc -l) == 1 ]]
check "at an address, the program answers by itself"
install_server uninstall --delete-data --yes
