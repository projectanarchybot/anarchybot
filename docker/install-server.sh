#!/bin/sh
# Puts anarchy-bot on a server of one's own, reached through HTTPS by a name of the internet or by
# the address of the server itself, on Debian 12 and 13 and Ubuntu 22.04, 24.04 and 26.04. Running
# it again fixes what is not right.
#
#   sh install-server.sh [install] [--name team.example.com|203.0.113.5] [--yes]
#   sh install-server.sh update
#   sh install-server.sh status | link
#   sh install-server.sh uninstall [--delete-data] [--yes]
#
# `ANARCHY_NO_MAP=1` before it keeps the server from ever saying that it exists, and
# `ANARCHY_NO_ACCOUNTS=1` out of the service of accounts. `ANARCHY_NO_REPORTS=1` keeps what people
# report of an answer from going any further than who takes care of the server.
# `--version 1.2.0` takes that version instead of the last, and `--from <archive>` one already here,
# with its `SHA256SUMS` and `SHA256SUMS.sig` beside it. Nothing is compiled on the server: the image
# is made from the program already packed, checked by its sum, and the sums by who signed them
# where the system has OpenSSL 3. This script itself is taken on trust of HTTPS the first time.
set -eu

[ "$(id -u)" = 0 ] || exec sudo --preserve-env=ANARCHY_NO_MAP,ANARCHY_NO_ACCOUNTS,ANARCHY_NO_REPORTS -- sh "$0" "$@"

releases=https://github.com/projectanarchybot/anarchybot/releases
# The public keys that sign the sums, written here by the packaging from release-keys.txt. With
# none, only the sum is checked.
keys=''
home=/opt/anarchy-bot
settings=/etc/anarchy-bot/server.env
unit=/etc/systemd/system/anarchy-bot-guard.service
backups=/data/private/backups

say() { printf '%s\n' "$*"; }
stop() {
    printf 'install-server: %s\n' "$*" >&2
    exit 1
}

command=install
case ${1:-} in
    install | update | status | link | uninstall)
        command=$1
        shift
        ;;
esac
name='' from='' version='' yes='' delete=''
while [ $# -gt 0 ]; do
    case $1 in
        --yes) yes=1 ;;
        --delete-data) delete=1 ;;
        --name | --from | --version)
            [ $# -gt 1 ] || stop "$1 needs a value"
            case $1 in
                --name) name=$2 ;;
                --from) from=$2 ;;
                --version) version=${2#v} ;;
            esac
            shift
            ;;
        *) stop "it does not know $1" ;;
    esac
    shift
done

installed() { [ -f "$home/current/sum" ]; }
in_numbers() { printf '%s' "$1" | grep -Eqx '([0-9]{1,3}\.){3}[0-9]{1,3}'; }
# The value of a line of the settings, or nothing, also before there are settings.
setting() { [ ! -f "$settings" ] || sed -n "s/^$1=//p" "$settings"; }
compose() {
    # With no name there is no server in front: the program answers by itself.
    over=
    ! in_numbers "$(setting ADDRESS)" || over=$home/current/docker/compose.address.yaml
    docker compose --env-file "$settings" --file "$home/current/docker/compose.yaml" \
        ${over:+--file "$over"} "$@"
}
# A command of the program over the data, with the server stopped or not.
program() {
    entry=$1
    shift
    compose run --rm --no-deps -T --user anarchy --entrypoint "$entry" team "$@"
}
start() { compose up --detach --no-build --wait --wait-timeout 180; }
has_docker() {
    command -v docker >/dev/null && docker compose version >/dev/null 2>&1 &&
        docker buildx version >/dev/null 2>&1
}

confirm() {
    [ -z "$yes" ] || return 0
    [ -t 0 ] || stop "say --yes to go on without being asked"
    printf 'Go on? [y/N] '
    read -r answer
    case $answer in
        y | Y | yes | s | S | sim) ;;
        *) stop "nothing was changed" ;;
    esac
}

check_system() {
    # shellcheck source=/dev/null
    . /etc/os-release
    case "$ID:$VERSION_ID" in
        debian:12 | debian:13 | ubuntu:22.04 | ubuntu:24.04 | ubuntu:26.04) ;;
        *) stop "this is for Debian 12 and 13 and Ubuntu 22.04, 24.04 and 26.04" ;;
    esac
    case $(uname -m) in
        x86_64) arch=x64 ;;
        aarch64) arch=arm64 ;;
        *) stop "there is no program for a $(uname -m) machine" ;;
    esac
    [ -d /run/systemd/system ] || stop "this machine does not run systemd"
}

ask_name() {
    [ -n "$name" ] || name=$(setting ADDRESS)
    if [ -z "$name" ]; then
        [ -t 0 ] || stop "say which name with --name"
        printf 'The name of this server on the internet (like team.example.com), or its address in \
numbers if it has none: '
        read -r name
    fi
    name=$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]')
    in_numbers "$name" || printf '%s' "$name" |
        grep -Eqx '([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]*[a-z]' ||
        stop "$name is not a name: write it like team.example.com or 203.0.113.5, with no https://"
}

# Refuses a name that leads elsewhere. A machine with no public address of its own is behind a
# router, where this cannot be told: the person is shown where the name leads.
check_name() {
    private='^(10\.|127\.|169\.254\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[01])\.|100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.)'
    ! { in_numbers "$name" && printf '%s' "$name" | grep -Eq "$private"; } ||
        stop "$name is an address of a network of yours, which nobody reaches from the internet: \
give the public one, which the hosting company shows"
    there=$(getent ahosts "$name" | awk '{ print $1 }' | sort -u | tr '\n' ' ') || there=
    [ -n "$there" ] || stop "$name leads nowhere yet. Where you bought the domain, point it to \
this server (record A), wait a few minutes and run this again"
    mine=$(ip -o addr show scope global | awk '{ print $4 }' | cut -d/ -f1)
    for address in $there; do
        ! printf '%s\n' "$mine" | grep -qxF "$address" || return 0
    done
    public=$(ip -o -4 addr show scope global | awk '{ print $4 }' | grep -Ev "$private") || public=
    [ -z "$public" ] ||
        stop "$name leads to $there and not to this server, which is at $(say "$public" | cut -d/ -f1 | tr '\n' ' ')"
    behind="This server is behind a router: $name leads to $there, which has to reach it."
}

check_ports() {
    ! command -v docker >/dev/null ||
        [ -z "$(docker ps --quiet --filter label=com.docker.compose.project=anarchy 2>/dev/null)" ] ||
        return 0
    for port in 80 443; do
        [ -z "$(ss -H -ltn "sport = :$port")" ] ||
            stop "something else already answers on port $port: see ss -ltnp 'sport = :$port'"
    done
}

docker_from_its_repository() {
    export DEBIAN_FRONTEND=noninteractive
    apt-get update --quiet
    apt-get install --yes --quiet ca-certificates curl
    install -m 0755 -d /etc/apt/keyrings
    curl -fsSL "https://download.docker.com/linux/$ID/gpg" -o /etc/apt/keyrings/docker.asc
    chmod a+r /etc/apt/keyrings/docker.asc
    say "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] \
https://download.docker.com/linux/$ID $VERSION_CODENAME stable" >/etc/apt/sources.list.d/docker.list
    apt-get update --quiet
    apt-get install --yes --quiet docker-ce docker-ce-cli containerd.io docker-buildx-plugin \
        docker-compose-plugin
}

# Whether the program's packer signed the sums in the folder $1 with one of the keys.
signed() {
    for key in $keys; do
        printf -- '-----BEGIN PUBLIC KEY-----\n%s\n-----END PUBLIC KEY-----\n' "$key" >"$1/key.pem"
        ! openssl pkeyutl -verify -pubin -inkey "$1/key.pem" -rawin -in "$1/SHA256SUMS" \
            -sigfile "$1/SHA256SUMS.sig" >/dev/null 2>&1 || return 0
    done
    return 1
}

# Whether signatures are checked here.
checks_signatures() {
    [ -n "$keys" ] && openssl version 2>/dev/null | grep -q '^OpenSSL [3-9]'
}

# Puts the program, checked and unpacked, in $home/new.
fetch() {
    rm -rf "$home/new"
    mkdir -p "$home/new"
    packed=$(mktemp -d)
    if [ -n "$from" ]; then
        file=$(basename "$from")
        cp "$from" "$(dirname "$from")/SHA256SUMS" "$packed/"
        ! checks_signatures || cp "$(dirname "$from")/SHA256SUMS.sig" "$packed/" ||
            stop "there is no SHA256SUMS.sig beside $from: nothing was changed"
    else
        command -v curl >/dev/null ||
            { apt-get update --quiet && apt-get install --yes --quiet curl ca-certificates; }
        url=$releases/latest/download
        [ -z "$version" ] || url=$releases/download/v$version
        file=anarchy-bot-linux-$arch.tar.gz
        signature=
        ! checks_signatures || signature=SHA256SUMS.sig
        for each in "$file" SHA256SUMS $signature; do
            curl -fsSL --proto '=https' --tlsv1.2 -o "$packed/$each" "$url/$each" ||
                stop "could not get $url/$each"
        done
    fi
    ! checks_signatures || signed "$packed" ||
        stop "the sums are not signed by who publishes anarchy-bot: nothing was changed"
    (cd "$packed" && awk -v file="$file" '$2 == file || $2 == "*" file' SHA256SUMS |
        sha256sum --check --strict --quiet) ||
        stop "the sum of $file is not the one published: nothing was changed"
    tar -xzf "$packed/$file" -C "$home/new"
    sha256sum "$packed/$file" | cut -d' ' -f1 >"$home/new/sum"
    rm -rf "$packed"
}

# The image of the program in a folder, under a tag.
build() {
    docker build --quiet --build-context "program=$1" --tag "$2" "$1" >/dev/null ||
        stop "could not make the image of $1"
}

# Sets a line of the settings, keeping the others.
put() {
    grep -qxF "$1=$2" "$settings" 2>/dev/null && return
    mkdir -p "$(dirname "$settings")"
    {
        grep -v "^$1=" "$settings" 2>/dev/null || :
        say "$1=$2"
    } >"$settings.new"
    mv "$settings.new" "$settings"
}

guard() {
    wanted="[Unit]
Description=Keeps the bots of anarchy-bot away from what is near this machine
Before=docker.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=$home/current/docker/guard-network

[Install]
WantedBy=multi-user.target"
    if [ "$(cat "$unit" 2>/dev/null)" != "$wanted" ]; then
        say "$wanted" >"$unit"
        systemctl daemon-reload
    fi
    systemctl enable --quiet anarchy-bot-guard.service
    # Running it again changes nothing that is in place.
    systemctl restart anarchy-bot-guard.service
}

link() {
    url=$(compose exec -T --user anarchy team anarchy-bot link --data /data/private \
        --address "https://$(setting ADDRESS)")
    say "Open this on your computer or phone. It enters once, within two minutes:"
    say "  $url"
    say "For another one: sh install-server.sh link"
}

install_it() {
    check_system
    ask_name
    check_name
    check_ports
    if ! installed || [ "$(setting ADDRESS)" != "$name" ] || ! has_docker; then
        say "This will:"
        has_docker || say "  - install Docker from its official repository"
        installed || say "  - get anarchy-bot, check its sum and keep it in $home"
        say "  - answer at https://$name on ports 80 and 443, with a certificate from Let's \
Encrypt, whose terms of use you accept with this"
        say "  - keep what the bots run away from this machine and its networks"
        [ -z "${behind:-}" ] || say "$behind"
        confirm
    fi
    if ! has_docker; then
        ! command -v docker >/dev/null || stop "the Docker here lacks compose or buildx: add \
docker-compose-plugin and docker-buildx-plugin (on Ubuntu's own, docker-compose-v2 and docker-buildx)"
        docker_from_its_repository
    fi
    systemctl enable --quiet --now docker
    if ! installed; then
        fresh=1
        fetch
        rm -rf "$home/current"
        mv "$home/new" "$home/current"
    fi
    docker image inspect anarchy-bot >/dev/null 2>&1 || build "$home/current" anarchy-bot
    was=$(setting ADDRESS)
    # What answers at a name and at an address is not the same, and both take the same ports.
    [ -z "$was" ] || [ "$was" = "$name" ] || compose down
    put ADDRESS "$name"
    cpus=$(nproc)
    [ "$cpus" -lt 2 ] || cpus=2
    grep -q '^CPUS=' "$settings" || put CPUS "$cpus"
    put SIGN_IN_WITH "sudo docker compose -p anarchy exec --user node team"
    [ -z "${ANARCHY_NO_MAP:-}" ] || put ANARCHY_NO_MAP "$ANARCHY_NO_MAP"
    [ -z "${ANARCHY_NO_ACCOUNTS:-}" ] || put ANARCHY_NO_ACCOUNTS "$ANARCHY_NO_ACCOUNTS"
    [ -z "${ANARCHY_NO_REPORTS:-}" ] || put ANARCHY_NO_REPORTS "$ANARCHY_NO_REPORTS"
    guard
    start || stop "it did not get well: see docker compose -p anarchy logs"
    link
    # Says where to sign in to reach it from anywhere, once the program has accounts.
    compose exec -T --user anarchy team anarchy-bot setup --data /data/private ||
        say "It was not joined to an account: run sh install-server.sh again"
    # What this server says by itself, and how to stop it, told once.
    [ -z "${fresh:-}" ] ||
        compose exec -T --user anarchy team anarchy-bot map --data /data/private
}

# Back to the one before, with the data as it was if the new one changed its form.
go_back() {
    compose logs --tail 30 team || :
    new=$(program anarchy-bot schema) || new=unknown
    compose stop team
    docker tag anarchy-bot:previous anarchy-bot
    rm -rf "$home/current"
    mv "$home/previous" "$home/current"
    old=$(program anarchy-bot schema) || old=
    if [ "$new" != "$old" ]; then
        compose run --rm --no-deps -T team restore "$backup"
    fi
    guard
    start || stop "the one before did not get well either: see docker compose -p anarchy logs"
    stop "the new one did not get well: the one before is back"
}

update() {
    check_system
    installed || stop "it is not installed yet: run sh install-server.sh"
    fetch
    if cmp -s "$home/new/sum" "$home/current/sum"; then
        rm -rf "$home/new"
        say "Already up to date."
        return
    fi
    build "$home/new" anarchy-bot:next
    compose stop team
    if ! { program anarchy-bot backup --data /data/private --files /data/files &&
        backup=$(program sh -c "ls -t $backups/anarchy-*.db | head -n 1") && [ -n "$backup" ]; }; then
        start || :
        stop "the backup failed, so nothing was changed"
    fi
    say "Backup: $backup"
    docker tag anarchy-bot anarchy-bot:previous
    docker tag anarchy-bot:next anarchy-bot
    rm -rf "$home/previous"
    mv "$home/current" "$home/previous"
    mv "$home/new" "$home/current"
    guard
    start || go_back
    say "Updated."
}

status() {
    installed || stop "it is not installed"
    name=$(setting ADDRESS)
    say "https://$name, from the archive $(cut -c1-12 "$home/current/sum")"
    compose ps
    if compose exec -T team anarchy-bot health; then
        say "The server is well."
    else
        say "The server is not well: see docker compose -p anarchy logs team"
    fi
    if command -v curl >/dev/null &&
        curl -fsS --max-time 10 --output /dev/null --connect-to "$name:443:127.0.0.1:443" \
            "https://$name/health"; then
        say "HTTPS answers."
    else
        say "HTTPS does not answer: see docker compose -p anarchy logs"
    fi
    if systemctl is-active --quiet anarchy-bot-guard.service; then
        say "The bots are kept away from what is near."
    else
        say "The bots are NOT kept away from what is near: run sh install-server.sh"
    fi
}

uninstall() {
    if [ -n "$delete" ]; then
        say "This removes anarchy-bot and EVERYTHING it kept: conversations, files and backups."
    else
        say "This removes anarchy-bot and keeps its data for a new installation."
    fi
    confirm
    if installed; then
        compose down ${delete:+--volumes}
    fi
    docker image rm anarchy-bot anarchy-bot:previous anarchy-bot:next >/dev/null 2>&1 || :
    systemctl disable --now --quiet anarchy-bot-guard.service 2>/dev/null || :
    rm -f "$unit"
    systemctl daemon-reload
    rm -rf "$home"
    [ -z "$delete" ] || rm -rf "$(dirname "$settings")"
    say "Removed."
}

case $command in
    install) install_it ;;
    update) update ;;
    status) status ;;
    link)
        installed || stop "it is not installed"
        link
        ;;
    uninstall) uninstall ;;
esac
