#!/bin/sh
# Puts anarchy-bot on this machine: in the folder of a person who sits at it, or on a server of
# their own, reached through HTTPS. It says what it will do and waits for Enter; running it again
# fixes what is not right and goes on where it stopped.
#
#   curl -fsSL https://github.com/projectanarchybot/anarchybot/releases/latest/download/install.sh | sh
#
#   sh install.sh [install] [--computer|--server|--docker] [--domain team.example.com] [--yes]
#   sh install.sh update | status
#   sh install.sh auto        what a server installed here is changed or removed by, from its buttons
#   sh install.sh uninstall [--delete-data] [--yes]
#
# `--join <word>` puts the new server in the account of the app that wrote the line, with nothing
# to type after.
#
# `--domain` is only for whoever has one: a server answers at its own address without it, and
# `--certificate <file> --certificate-key <file>` are its own certificate. `--no-tools` and
# `--no-browser` leave the bots without Claude Code and Codex, or without a browser.
# `ANARCHY_NO_MAP=1` before it keeps a server from ever saying that it exists, and
# `ANARCHY_NO_ACCOUNTS=1` out of the service of accounts. `ANARCHY_NO_REPORTS=1` keeps what people
# report of an answer from going any further than who takes care of the server.
# `--version 1.2.0` takes that version instead of the last, and `--from <archive>` one already here,
# with its `SHA256SUMS` and `SHA256SUMS.sig` beside it. Nothing is compiled: the program already
# packed is checked by its sum, and the sums by who signed them where there is OpenSSL 3. This
# script itself is taken on trust of HTTPS the first time.
#
# `install-server.sh` is this same file: by that name it installs a server.
#
# The functions of one kind of installation are called by its name, which shellcheck cannot follow.
# shellcheck disable=SC2317,SC2329
set -eu

releases=https://github.com/projectanarchybot/anarchybot/releases
# The public keys that sign the sums, written here by the packaging from release-keys.txt. With
# none, only the sum is checked.
keys=''
# The key that signs what Claude Code publishes of its versions.
claude_key=31DDDE24DDFAB679F42D7BD2BAA929FF1A7ECACE

home=/opt/anarchy-bot
etc=/etc/anarchy-bot
settings=$etc/server.env
state=/var/lib/anarchy-bot
data=$state/data
bots=$state/bots
units=/etc/systemd/system
# Where the system answers the server that asked for a newer program, which it only reads.
answers=$home/updates
own=${HOME:-/nonexistent}/.local/lib/anarchy-bot
networks='^(0\.|10\.|127\.|169\.254\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[01])\.|100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.|198\.1[89]\.|f[cd])'

case ${LC_ALL:-${LC_MESSAGES:-${LANG:-}}} in
    pt*) lang=pt ;;
    *) lang=en ;;
esac
# `t <english> <portuguese>`: the one of the language of this machine.
t() { if [ "$lang" = pt ]; then printf '%s' "$2"; else printf '%s' "$1"; fi; }
say() { printf '%s\n' "$*"; }
item() { say "  - $*"; }
painted() {
    colour=$1
    shift
    if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
        printf '\033[%sm%s\033[0m\n' "$colour" "$*"
    else
        say "$*"
    fi
}
done_well() { painted 32 "$@"; }
step() { done_well "✓ $(t "$1" "$2")"; }
warn() { painted 33 "$@" >&2; }
stop() {
    painted 31 "anarchy-bot: $*" >&2
    exit 1
}

setting() { [ ! -f "$settings" ] || sed -n "s/^$1=//p" "$settings"; }
# Sets a line of the settings, keeping the others.
put() {
    grep -qxF "$1=$2" "$settings" 2>/dev/null && return
    mkdir -p "$etc"
    {
        grep -v "^$1=" "$settings" 2>/dev/null || :
        say "$1=$2"
    } >"$settings.new"
    chmod 644 "$settings.new"
    mv "$settings.new" "$settings"
}
# What was asked to stay off, kept among the settings of a server.
keep_off() {
    for asked in ANARCHY_NO_MAP ANARCHY_NO_ACCOUNTS ANARCHY_NO_REPORTS; do
        value=$(printenv "$asked") || value=
        [ -z "$value" ] || put "$asked" "$value"
    done
}
in_numbers() {
    case $1 in
        *:*) return 0 ;;
    esac
    printf '%s' "$1" | grep -Eqx '([0-9]{1,3}\.){3}[0-9]{1,3}'
}

# Whether there is someone to ask: never the pipe this may have come by.
has_terminal() { (: </dev/tty) 2>/dev/null; }
answer_to() {
    printf '%s ' "$1" >/dev/tty
    read -r answer </dev/tty || answer=n
}
confirm() {
    [ -z "$yes" ] || return 0
    has_terminal || stop "$(t 'say --yes to go on without being asked' 'diga --yes para continuar sem perguntas')"
    answer_to "$(t 'Enter goes on, n stops:' 'Enter continua, n para:')"
    case $answer in
        '' | y | Y | s | S) ;;
        *) stop "$(t 'nothing was changed' 'nada foi alterado')" ;;
    esac
}

has_screen() {
    if [ -z "${SSH_CONNECTION:-}" ] && [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
        return 0
    fi
    for session in /usr/share/xsessions/*.desktop /usr/share/wayland-sessions/*.desktop; do
        [ ! -e "$session" ] || return 0
    done
    return 1
}
has_docker() {
    command -v docker >/dev/null && docker compose version >/dev/null 2>&1 &&
        docker buildx version >/dev/null 2>&1
}

# What is installed here: `server`, `docker`, `computer` or nothing. A server with Docker removed
# keeping its data is still one with Docker, which is where its data is.
existing() {
    if [ "$(setting KIND)" = server ]; then
        say server
    elif [ -f "$home/current/sum" ] || [ -n "$(setting ADDRESS)" ]; then
        say docker
    elif [ -f "$own/current/install.env" ]; then
        say computer
    fi
}
installed() { [ -f "$home/current/sum" ] || [ -f "$own/current/sum" ]; }

# --- What is checked before anything changes ---------------------------------------------------

check_machine() {
    case $(uname -m) in
        x86_64) arch=x64 ;;
        aarch64) arch=arm64 ;;
        *) stop "$(t "there is no program for a $(uname -m) machine" "não há programa para uma máquina $(uname -m)")" ;;
    esac
}

check_internet() {
    [ -z "$from" ] || return 0
    command -v curl >/dev/null || return 0
    head=$(curl -sSI --max-time 20 "$releases/latest" 2>&1) || stop "$(t \
        'no way to reach github.com. Check the internet of this machine and run this again' \
        'não foi possível acessar o github.com. Verifique a internet desta máquina e execute novamente')"
    there=$(printf '%s\n' "$head" | sed -n 's/^[Dd]ate: //p' | tr -d '\r')
    there=$(date -u -d "$there" +%s 2>/dev/null) || return 0
    off=$(($(date -u +%s) - there))
    [ "${off#-}" -lt 300 ] || stop "$(t \
        'the clock of this machine is wrong, and certificates depend on it. Run: sudo timedatectl set-ntp true' \
        'o relógio desta máquina está errado, e os certificados dependem dele. Rode: sudo timedatectl set-ntp true')"
}

# `check_room <megabytes> <folder>`: of the folder, or of the one that will hold it.
check_room() {
    at=$2
    while [ ! -d "$at" ]; do at=$(dirname "$at"); done
    free=$(df -Pk "$at" | awk 'NR == 2 { print int($4 / 1024) }')
    [ "$free" -ge "$1" ] || stop "$(t \
        "the disk is full: $at has ${free} MB free and this takes $1 MB. Free some space and run this again" \
        "o disco está cheio: $at tem ${free} MB livres e isto precisa de $1 MB. Libere espaço e execute novamente")"
}

# Who listens on a port, as far as can be told.
holder() {
    command -v ss >/dev/null || return 0
    [ -n "$(ss -H -ltn "sport = :$1")" ] || return 0
    ss -H -ltnp "sport = :$1" | sed -n 's/.*users:(("\([^"]*\)".*/\1/p' | head -n 1 | grep . ||
        t 'another program' 'outro programa'
}

# Where the server listens only for this machine: the usual port, or the next one nobody has. The
# one of before is kept, unless the server is stopped and another program took it meanwhile.
choose_port() {
    port=$(setting PORT)
    if [ -n "$port" ]; then
        ! systemctl is-active --quiet anarchy-bot.service 2>/dev/null || return 0
        [ -n "$(holder "$port")" ] || return 0
    fi
    port=4317
    while [ -n "$(holder "$port")" ]; do port=$((port + 2)); done
}

check_ports() {
    ! systemctl is-active --quiet anarchy-bot.service 2>/dev/null || return 0
    by=$(holder 443)
    [ -z "$by" ] || stop "$(t \
        "port 443, where HTTPS answers, is taken by $by. Stop it and run this again" \
        "a porta 443, onde o HTTPS responde, está com $by. Pare esse programa e execute novamente")"
    by=$(holder 80)
    [ -z "$by" ] || warn "$(t \
        "port 80 is taken by $by: only who types http:// misses the way to HTTPS" \
        "a porta 80 está com $by: só quem digitar http:// não será levado ao HTTPS")"
}

# The address of this server that others reach: one of its own, or else the one it goes out by.
public_address() {
    found=$(ip -o -4 addr show scope global | awk '{ print $4 }' | cut -d/ -f1 |
        grep -Ev "$networks" | head -n 1) || found=
    [ -n "$found" ] ||
        found=$(curl -4fsS --max-time 10 https://cloudflare.com/cdn-cgi/trace 2>/dev/null |
            sed -n 's/^ip=//p') || found=
    [ -n "$found" ] ||
        found=$(ip -o -6 addr show scope global | awk '{ print $4 }' | cut -d/ -f1 |
            grep -Ev "$networks" | head -n 1) || found=
    printf '%s' "$found"
}

# Refuses a name that leads elsewhere. A machine with no public address of its own is behind a
# router, where this cannot be told: the person is shown where the name leads.
check_name() {
    mine=$(ip -o addr show scope global | awk '{ print $4 }' | cut -d/ -f1)
    public=$(printf '%s\n' "$mine" | grep -Ev "$networks") || public=
    if in_numbers "$name"; then
        ! printf '%s' "$name" | grep -Eq "$networks" || stop "$(t \
            "$name is an address of a network of yours, which nobody reaches from the internet" \
            "$name é um endereço da sua rede, que ninguém alcança pela internet")"
        there=$name
    else
        printf '%s' "$name" | grep -Eqx '([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]*[a-z]' ||
            stop "$(t "$name is not a name: write it like team.example.com, with no https://" \
                "$name não é um nome: escreva como team.exemplo.com, sem https://")"
        there=$(getent ahosts "$name" | awk '{ print $1 }' | sort -u | tr '\n' ' ') || there=
        [ -n "$there" ] || stop "$(t \
            "$name leads nowhere yet. Where you bought the domain, point it to this server (record A), wait a few minutes and run this again" \
            "$name ainda não leva a lugar nenhum. Onde você comprou o domínio, aponte para este servidor (registro A), espere alguns minutos e execute novamente")"
    fi
    for address in $there; do
        ! printf '%s\n' "$mine" | grep -qxF "$address" || return 0
    done
    if [ -n "$public" ] && ! in_numbers "$name"; then
        stop "$(t "$name leads to $there and not to this server, which is at" \
            "$name leva a $there e não a este servidor, que está em") $(printf '%s' "$public" | tr '\n' ' ')"
    fi
    # Without a domain of their own, a server is reached through the account, which needs no port.
    [ -z "$domain" ] && [ -z "$(printenv ANARCHY_NO_ACCOUNTS)" ] && return 0
    warn "$(t "This server is behind a router: ports 80 and 443 of $there have to reach it." \
        "Este servidor está atrás de um roteador: as portas 80 e 443 de $there precisam chegar a ele.")"
}

# The certificate of the person is read by the user of the server, which does not see homes.
check_certificate() {
    [ -z "$certificate$certificate_key" ] && return 0
    if [ -z "$certificate" ] || [ -z "$certificate_key" ]; then
        stop "$(t '--certificate and --certificate-key go together' '--certificate e --certificate-key vão juntos')"
    fi
    for file in "$certificate" "$certificate_key"; do
        case $file in
            /home/* | /root/* | /tmp/* | /run/*) false ;;
            /*) [ -r "$file" ] ;;
            *) false ;;
        esac || stop "$(t "$file: give the whole path of a file outside /home, /root, /tmp and /run" \
            "$file: dê o caminho completo de um arquivo fora de /home, /root, /tmp e /run")"
    done
}

check_server() {
    [ -d /run/systemd/system ] || stop "$(t \
        'this machine does not run systemd, which keeps the server running' \
        'esta máquina não usa systemd, que é quem mantém o servidor no ar')"
    # shellcheck source=/dev/null
    . /etc/os-release
    command -v apt-get >/dev/null || stop "$(t \
        "this installer is for Debian and Ubuntu, and this is ${PRETTY_NAME:-another system}. With Docker already here, --docker works" \
        "este instalador é para Debian e Ubuntu, e aqui é ${PRETTY_NAME:-outro sistema}. Com o Docker já instalado, --docker funciona")"
    case "$ID:${VERSION_ID:-}" in
        debian:12 | debian:13 | ubuntu:22.04 | ubuntu:24.04 | ubuntu:26.04) ;;
        *) warn "$(t "This was not tried on ${PRETTY_NAME:-this system}; it goes on if you want." \
            "Isto não foi testado em ${PRETTY_NAME:-este sistema}; continua se você quiser.")" ;;
    esac
}

# --- Getting the program ------------------------------------------------------------------------

# Whether the program's packer signed the sums in the folder $1 with one of the keys.
signed() {
    for key in $keys; do
        printf -- '-----BEGIN PUBLIC KEY-----\n%s\n-----END PUBLIC KEY-----\n' "$key" >"$1/key.pem"
        ! openssl pkeyutl -verify -pubin -inkey "$1/key.pem" -rawin -in "$1/SHA256SUMS" \
            -sigfile "$1/SHA256SUMS.sig" >/dev/null 2>&1 || return 0
    done
    return 1
}
checks_signatures() {
    [ -n "$keys" ] && openssl version 2>/dev/null | grep -q '^OpenSSL [3-9]'
}
download() { curl -fsSL --proto '=https' --tlsv1.2 -o "$1" "$2"; }

# `fetch <folder>`: puts the program, checked and unpacked, in `<folder>/new`.
fetch() {
    rm -rf "$1/new"
    mkdir -p "$1/new"
    packed=$(mktemp -d)
    if [ -n "$from" ]; then
        file=$(basename "$from")
        cp "$from" "$(dirname "$from")/SHA256SUMS" "$packed/"
        ! checks_signatures || cp "$(dirname "$from")/SHA256SUMS.sig" "$packed/" ||
            stop "$(t "there is no SHA256SUMS.sig beside $from: nothing was changed" \
                "não há SHA256SUMS.sig ao lado de $from: nada foi alterado")"
    else
        url=$releases/latest/download
        [ -z "$version" ] || url=$releases/download/v$version
        file=anarchy-bot-linux-$arch.tar.gz
        signature=
        ! checks_signatures || signature=SHA256SUMS.sig
        for each in "$file" SHA256SUMS $signature; do
            download "$packed/$each" "$url/$each" ||
                stop "$(t "could not get $url/$each" "não foi possível baixar $url/$each")"
        done
    fi
    ! checks_signatures || signed "$packed" || stop "$(t \
        'the sums are not signed by who publishes anarchy-bot: nothing was changed' \
        'as somas não são assinadas por quem publica o anarchy-bot: nada foi alterado')"
    (cd "$packed" && awk -v file="$file" '$2 == file || $2 == "*" file' SHA256SUMS |
        sha256sum --check --strict --quiet) || stop "$(t \
        "the sum of $file is not the one published: nothing was changed" \
        "a soma de $file não é a publicada: nada foi alterado")"
    unpack "$packed/$file" "$1"
    rm -rf "$packed"
    step 'Program checked' 'Programa conferido'
}
# `unpack <package> <folder>`: into `<folder>/new`, with its sum beside.
unpack() {
    tar --no-same-owner -xzf "$1" -C "$2/new" &&
        sha256sum "$1" | cut -d' ' -f1 >"$2/new/sum" &&
        chmod 755 "$2" "$2/new"
}
first_fetch() {
    [ ! -f "$1/current/sum" ] || return 0
    fetch "$1"
    rm -rf "$1/current"
    mv "$1/new" "$1/current"
}

apt_install() {
    export DEBIAN_FRONTEND=noninteractive
    # What a run stopped in the middle left half done.
    dpkg --configure -a
    apt-get update --quiet
    apt-get install --yes --quiet --no-install-recommends "$@"
}

# --- The bots' tools and browser ----------------------------------------------------------------

# Runs as the user of the bots on a server, or as the person on their computer, with nothing of
# whoever called: the installers refuse to run as root, and must not see that root started them.
# What the bots can change never holds the terminal of root, where it could type: what it says
# goes by a file.
as_tools() {
    if [ "$kind" = server ]; then
        said=$(mktemp)
        worked=0
        (cd "$bots" && exec setsid --wait setpriv --reuid anarchy-bots --regid anarchy-bots \
            --clear-groups --no-new-privs -- env -i HOME="$bots" USER=anarchy-bots \
            LOGNAME=anarchy-bots SHELL=/bin/sh \
            PATH="$bots/.local/bin:/usr/local/bin:/usr/bin:/bin" "$@") </dev/null >"$said" 2>&1 ||
            worked=$?
        cat "$said"
        rm -f "$said"
        return $worked
    fi
    env PATH="$HOME/.local/bin:$PATH" "$@"
}
tools_home() { if [ "$kind" = server ]; then say "$bots"; else say "$HOME"; fi; }
# The other shell, and not this one, reads what is in the quotes.
# shellcheck disable=SC2016
has_tool() { as_tools sh -c 'command -v "$0" >/dev/null' "$1"; }

# `from_official <address> <shell>...`: runs the installer a tool publishes.
from_official() {
    official=$1
    shift
    script=$(mktemp)
    download "$script" "$official" && chmod 644 "$script" && as_tools "$@" "$script"
    worked=$?
    rm -f "$script"
    return $worked
}

# Claude Code publishes the sum of each version, signed: what was put has to be that.
check_claude() {
    binary=$(tools_home)/.local/bin/claude
    number=$(as_tools "$binary" --version | tail -n 1 | cut -d' ' -f1)
    checked=$(mktemp -d)
    published=https://downloads.claude.ai/claude-code-releases/$number
    download "$checked/manifest.json" "$published/manifest.json" &&
        download "$checked/manifest.json.sig" "$published/manifest.json.sig" &&
        download "$checked/key.asc" https://downloads.claude.ai/keys/claude-code.asc || return 1
    gpg --homedir "$checked" --batch --quiet --import "$checked/key.asc" 2>/dev/null
    gpg --homedir "$checked" --batch --status-fd 1 --verify "$checked/manifest.json.sig" \
        "$checked/manifest.json" 2>/dev/null | grep -q "VALIDSIG $claude_key" || return 1
    sum=$(tr -d ' \n' <"$checked/manifest.json" |
        sed -n "s/.*\"linux-$arch\":{[^}]*\"checksum\":\"\([0-9a-f]*\)\".*/\1/p")
    rm -rf "$checked"
    [ -n "$sum" ] && [ "$sum" = "$(sha256sum "$binary" | cut -d' ' -f1)" ]
}

put_tools() {
    [ -z "$no_tools" ] || return 0
    later=$(t 'run anarchy-bot setup again later' 'execute anarchy-bot setup novamente mais tarde')
    if ! has_tool claude; then
        say "$(t 'Claude Code, by its official installer...' 'Claude Code, pelo instalador oficial...')"
        if ! from_official https://claude.ai/install.sh bash; then
            warn "$(t "Claude Code did not get installed: $later." "O Claude Code não foi instalado: $later.")"
        elif command -v gpg >/dev/null && ! check_claude; then
            rm -f "$(tools_home)/.local/bin/claude"
            warn "$(t 'Claude Code was not what its makers published, and was taken away.' \
                'O Claude Code não era o que o fabricante publicou, e foi retirado.')"
        else
            step 'Claude Code installed' 'Claude Code instalado'
        fi
    fi
    if ! has_tool codex; then
        say "$(t 'Codex, by its official installer...' 'Codex, pelo instalador oficial...')"
        if from_official https://chatgpt.com/codex/install.sh env CODEX_NON_INTERACTIVE=1 sh; then
            step 'Codex installed' 'Codex instalado'
        else
            warn "$(t "Codex did not get installed: $later." "O Codex não foi instalado: $later.")"
        fi
    fi
}

browser_here() {
    for found in chromium google-chrome microsoft-edge; do
        at=$(command -v "$found") || continue
        case $(readlink -f "$at") in
            /snap/* | */snap) continue ;;
        esac
        say "$found"
        return 0
    done
    return 1
}
# Where the system has no package of a browser, the program downloads one: what it is linked with
# goes in here, and Ubuntu is told it may make its sandbox. The same as `PREPARE` of the program
# does on the computer of a person, which no shell file of a server can be read from.
for_own_browser() {
    command -v apt-get >/dev/null || return 1
    t64=
    ! apt-cache show libasound2t64 >/dev/null 2>&1 || t64=t64
    apt_install "libglib2.0-0$t64" libnss3 libnspr4 libdbus-1-3 "libatk1.0-0$t64" \
        "libatk-bridge2.0-0$t64" "libatspi2.0-0$t64" "libcups2$t64" libcairo2 libpango-1.0-0 \
        libx11-6 libxcb1 libxcomposite1 libxdamage1 libxext6 libxfixes3 libxrandr2 libgbm1 \
        libexpat1 libxkbcommon0 "libasound2$t64" fonts-liberation || return 1
    [ -f /etc/apparmor.d/abi/4.0 ] || return 0
    printf 'abi <abi/4.0>,\ninclude <tunables/global>\nprofile anarchy-bot-browser "%s/tools/browser/*/brave" flags=(unconfined) {\n  userns,\n}\n' \
        "$data" >/etc/apparmor.d/anarchy-bot-browser &&
        apparmor_parser -r /etc/apparmor.d/anarchy-bot-browser
}

# A browser for the bots, when there is none and the machine has the memory for one.
put_browser() {
    if [ -n "$no_browser" ] || browser_here >/dev/null; then
        return 0
    fi
    memory=$(awk '/^MemTotal:/ { print int($2 / 1024) }' /proc/meminfo)
    if [ "$memory" -lt 1800 ]; then
        warn "$(t "With $memory MB of memory, the bots stay without a browser." \
            "Com $memory MB de memória, os bots ficam sem navegador.")"
        return 0
    fi
    # shellcheck source=/dev/null
    . /etc/os-release
    case $ID:$arch in
        debian:*) apt_install chromium fonts-liberation ;;
        ubuntu:x64)
            deb=$(mktemp --suffix=.deb)
            download "$deb" https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb &&
                chmod 644 "$deb" && apt_install "$deb"
            rm -f "$deb"
            ;;
        *) false ;;
    esac || for_own_browser || warn "$(t 'No browser was installed for the bots on this system.' \
        'Nenhum navegador foi instalado para os bots neste sistema.')"
}

# --- A server, installed on the machine ---------------------------------------------------------

as_server() {
    setpriv --reuid anarchy --regid anarchy --clear-groups --inh-caps -all --no-new-privs -- \
        env ANARCHY_INSTALL="$settings" ANARCHY_NO_ACCOUNTS="$(setting ANARCHY_NO_ACCOUNTS)" "$@"
}

# Writes a unit when it is not as wanted, and says so to systemd.
unit() {
    [ "$(cat "$units/$1" 2>/dev/null)" != "$2" ] || return 0
    say "$2" >"$units/$1"
    systemctl daemon-reload
}

server_units() {
    unit anarchy-bot-guard.service "[Unit]
Description=Keeps the bots of anarchy-bot away from what is near this machine
After=nftables.service
PartOf=nftables.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=$home/current/linux/guard
ExecStop=-/usr/sbin/nft delete table inet anarchy_bot

[Install]
WantedBy=multi-user.target"
    own_certificate=
    # systemd, and not this shell, puts them in.
    # shellcheck disable=SC2016
    [ -z "$(setting CERTIFICATE)" ] ||
        own_certificate=' --certificate ${CERTIFICATE} --certificate-key ${CERTIFICATE_KEY}'
    cpus=$(nproc)
    [ "$cpus" -lt 2 ] || cpus=2
    # The server changes user to run the bots, which takes powers that could be those of root: it
    # sees none of what listens to root, no disk, and writes only in its own folder. An empty
    # folder is put over /run, not a TemporaryFileSystem: the systemd of Ubuntu 22.04 drops that
    # one beside the Protect lines, and leaves all of /run in sight.
    install -d -m 755 "$home/empty"
    unit anarchy-bot.service "[Unit]
Description=anarchy-bot
Wants=network-online.target
After=network-online.target anarchy-bot-guard.service
Requires=anarchy-bot-guard.service

[Service]
User=anarchy
Group=anarchy
EnvironmentFile=$settings
Environment=HOME=/nonexistent ANARCHY_AGENT=$home/agent ANARCHY_DATA=$data
Environment=ANARCHY_PROJECTS=$state/projects ANARCHY_BOTS=$bots ANARCHY_LISTEN=127.0.0.1
Environment=ANARCHY_SERVER_PROGRAM=$home/current/anarchy-bot \"ANARCHY_SIGN_IN=sudo anarchy-bot as-bots\"
ExecStart=$home/current/linux/start --port \${PORT} --domain \${ADDRESS} --managed --updater $answers$own_certificate
Restart=on-failure
RestartSec=2
AmbientCapabilities=CAP_SETUID CAP_SETGID CAP_KILL CAP_NET_BIND_SERVICE
CapabilityBoundingSet=CAP_SETUID CAP_SETGID CAP_KILL CAP_NET_BIND_SERVICE
NoNewPrivileges=yes
ProtectSystem=strict
ReadWritePaths=$state
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
BindReadOnlyPaths=$home/empty:/run:norbind -/run/systemd/resolve -/run/resolvconf -/run/NetworkManager
MemoryMax=80%
CPUQuota=$((cpus * 100))%
TasksMax=1024
LimitNOFILE=65536

[Install]
WantedBy=multi-user.target"
}

# The server may not write its program: it leaves an empty file in its folder, and this, run by
# root, changes or removes the program. Nothing the file or the folder says is read. A script of
# root's own, since the program it changes is where it came from.
updater_units() {
    install -d -m 755 "$answers"
    cp "$home/current/linux/install.sh" "$home/update.sh.new"
    chmod 755 "$home/update.sh.new"
    mv "$home/update.sh.new" "$home/update.sh"
    unit anarchy-bot-update.path "[Unit]
Description=Sees that anarchy-bot asks for a newer program, or to be removed

[Path]
PathExists=$data/private/update/wanted
PathExists=$data/private/update/wanted-test
PathExists=$data/private/update/remove

[Install]
WantedBy=multi-user.target"
    unit anarchy-bot-update.service "[Unit]
Description=Changes anarchy-bot for a newer one, or removes it
# A request that cannot be removed does not have it run forever, and who presses the button again
# and again is not stopped by it.
StartLimitIntervalSec=60
StartLimitBurst=20

[Service]
Type=oneshot
ExecStart=/bin/sh $home/update.sh auto
PrivateTmp=yes
ProtectHome=yes"
    systemctl enable --quiet anarchy-bot-update.path
    systemctl start anarchy-bot-update.path
}

# Everything of a server that is not its data nor its settings, as this version wants it.
apply_server() {
    getent passwd anarchy >/dev/null ||
        useradd --system --user-group --no-create-home --home-dir /nonexistent \
            --shell /usr/sbin/nologin anarchy
    getent passwd anarchy-bots >/dev/null ||
        useradd --system --user-group --no-create-home --home-dir "$bots" --shell /bin/bash anarchy-bots
    install -d -m 755 "$state" "$etc" "$home/agent"
    install -d -o anarchy -g anarchy -m 711 "$data"
    # Inside a folder of that user everything is made as them: root would follow a link they left.
    as_server install -d -m 711 "$data/files"
    as_server install -d -m 700 "$data/private"
    install -d -o anarchy-bots -g anarchy -m 750 "$bots"
    install -d -o anarchy-bots -g anarchy -m 2750 "$state/projects"
    printf 'user=anarchy-bots\nhome=%s\ntools=%s/.local/bin\n' "$bots" "$bots" >"$etc/agent"
    chmod 644 "$etc/agent"
    for tool in claude codex bash find run; do
        ln -sfn ../current/linux/as-agent "$home/agent/$tool"
    done
    rm -f "$home/agent/chromium" "$home/agent/google-chrome" "$home/agent/microsoft-edge"
    ! browser=$(browser_here) || ln -sfn ../current/linux/as-agent "$home/agent/$browser"
    install -m 755 "$home/current/linux/anarchy-bot" /usr/local/bin/anarchy-bot
    server_units
    updater_units
    systemctl enable --quiet anarchy-bot-guard.service anarchy-bot.service
    systemctl restart anarchy-bot-guard.service || stop "$(t \
        'the rules that keep the bots from what is near did not load: see journalctl -u anarchy-bot-guard' \
        'as regras que mantêm os bots longe da rede local não carregaram: veja journalctl -u anarchy-bot-guard')"
}

newest_backup() {
    find "$1" -maxdepth 1 -name 'anarchy-*.db' -printf '%T@ %p\n' | sort -n | tail -n 1 |
        cut -d' ' -f2- | grep .
}

# Waits until the server answers, or says it will not.
healthy() {
    for _ in $(seq 90); do
        ! "$1" health --port "$2" >/dev/null 2>&1 || return 0
        ! systemctl is-failed --quiet anarchy-bot.service 2>/dev/null || return 1
        sleep 1
    done
    return 1
}

server_stop() { systemctl stop anarchy-bot.service 2>/dev/null || :; }
server_start() {
    systemctl reset-failed anarchy-bot.service 2>/dev/null || :
    systemctl start anarchy-bot.service && healthy "$home/current/anarchy-bot" "$(setting PORT)"
}
server_logs() { journalctl --no-pager --lines 30 --unit anarchy-bot || :; }
server_schema() { as_server "$home/current/anarchy-bot" schema; }
server_backup() {
    as_server "$home/current/anarchy-bot" backup --data "$data/private" --files "$data/files" >&2 &&
        newest_backup "$data/private/backups"
}
server_restore() {
    as_server "$home/current/anarchy-bot" restore "$1" --data "$data/private" --files "$data/files"
}
server_keep() { :; }
server_unkeep() { :; }
server_prepare() { :; }
server_apply() { sh "$home/current/linux/install.sh" apply; }

install_server() {
    check_server
    check_certificate
    had=$(setting ADDRESS)
    name=${domain:-$had}
    [ -n "$name" ] || name=$(public_address)
    [ -n "$name" ] || stop "$(t 'could not tell the address of this server: give --domain' \
        'não foi possível descobrir o endereço deste servidor: informe --domain')"
    name=$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]')
    [ -n "$certificate$(setting CERTIFICATE)" ] || [ "$name" = "$had" ] || check_name
    check_ports
    check_room 1500 "$home"
    check_room 1500 "$state"
    choose_port

    command -v curl >/dev/null || apt_install curl ca-certificates
    check_internet
    apt_install curl ca-certificates openssl git ripgrep nftables iproute2 gpg gpg-agent
    put KIND server
    put ADDRESS "$name"
    put PORT "$port"
    put DATA "$data/private"
    put FILES "$data/files"
    put INSTALLER "$home/current/linux/install.sh"
    [ -z "$certificate" ] || put CERTIFICATE "$certificate"
    [ -z "$certificate_key" ] || put CERTIFICATE_KEY "$certificate_key"
    keep_off
    fresh=
    [ -f "$data/private/anarchy.db" ] || fresh=1
    first_fetch "$home"
    apply_server
    for file in $(setting CERTIFICATE) $(setting CERTIFICATE_KEY); do
        as_server test -r "$file" || stop "$(t "$file: the user anarchy, who runs the server, cannot read it" \
            "$file: o usuário anarchy, que roda o servidor, não consegue ler")"
    done
    put_tools
    put_browser
    apply_server
    ! command -v ufw >/dev/null || ! ufw status | grep -q '^Status: active' ||
        ufw allow 80,443/tcp >/dev/null
    systemctl restart anarchy-bot.service
    healthy "$home/current/anarchy-bot" "$port" || {
        server_logs
        stop "$(t 'the server did not start correctly: see anarchy-bot logs' \
            'o servidor não iniciou corretamente: veja anarchy-bot logs')"
    }
    step 'HTTPS on' 'HTTPS ligado'
    step 'It comes back by itself after a restart' 'Volta sozinho se reiniciar'
    as_server "$home/current/anarchy-bot" welcome ${join:+--invite "$join"}
    # What this server says by itself, and how to stop it, told once.
    [ -z "$fresh" ] || as_server "$home/current/anarchy-bot" map --data "$data/private"
}

# --- A server with Docker, as installed before there was any other ------------------------------

compose() {
    # With no name there is no server in front: the program answers by itself.
    over=
    ! in_numbers "$(setting ADDRESS)" || over=$home/current/docker/compose.address.yaml
    docker compose --env-file "$settings" --file "$home/current/docker/compose.yaml" \
        ${over:+--file "$over"} "$@"
}
# A command of the program over the data, with the server stopped or not.
docker_program() {
    entry=$1
    shift
    compose run --rm --no-deps -T --user anarchy --entrypoint "$entry" team "$@"
}
docker_stop() { compose stop team; }
docker_start() { compose up --detach --no-build --wait --wait-timeout 180; }
docker_logs() { compose logs --tail 30 team || :; }
docker_schema() { docker_program anarchy-bot schema; }
docker_backup() {
    docker_program anarchy-bot backup --data /data/private --files /data/files >&2 &&
        docker_program sh -c 'ls -t /data/private/backups/anarchy-*.db | head -n 1' | grep .
}
docker_restore() { compose run --rm --no-deps -T team restore "$1"; }
docker_keep() {
    docker tag anarchy-bot anarchy-bot:previous
    docker tag anarchy-bot:next anarchy-bot
}
docker_unkeep() { docker tag anarchy-bot:previous anarchy-bot; }
# The image of the program in a folder, under a tag.
build() {
    browser='chromium fonts-liberation'
    [ -z "$no_browser" ] || browser=
    docker build --quiet --build-context "program=$1" --tag "$2" --build-arg "BROWSER=$browser" "$1" >/dev/null ||
        stop "$(t "could not make the image of $1" "não foi possível montar a imagem de $1")"
}
docker_prepare() { build "$home/new" anarchy-bot:next; }
docker_apply() {
    unit anarchy-bot-guard.service "[Unit]
Description=Keeps the bots of anarchy-bot away from what is near this machine
Before=docker.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=$home/current/docker/guard-network

[Install]
WantedBy=multi-user.target"
    systemctl enable --quiet anarchy-bot-guard.service
    # Running it again changes nothing that is in place.
    systemctl restart anarchy-bot-guard.service
}

docker_from_its_repository() {
    apt_install ca-certificates curl
    # shellcheck source=/dev/null
    . /etc/os-release
    install -m 0755 -d /etc/apt/keyrings
    curl -fsSL "https://download.docker.com/linux/$ID/gpg" -o /etc/apt/keyrings/docker.asc
    chmod a+r /etc/apt/keyrings/docker.asc
    say "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] \
https://download.docker.com/linux/$ID $VERSION_CODENAME stable" >/etc/apt/sources.list.d/docker.list
    apt_install docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
}

docker_link() {
    url=$(compose exec -T --user anarchy team anarchy-bot link --data /data/private \
        --address "https://$(setting ADDRESS)")
    say "$(t 'Open this on your computer or phone. It enters once, within two minutes:' \
        'Abra no seu computador ou celular. Entra uma vez, em até dois minutos:')"
    say "  $url"
    say "$(t 'For another one:' 'Para outro:') sh $home/current/linux/install.sh link"
}

install_docker() {
    check_server
    had=$(setting ADDRESS)
    name=${domain:-$had}
    [ -n "$name" ] || name=$(public_address)
    [ -n "$name" ] || stop "$(t 'could not tell the address of this server: give --domain' \
        'não foi possível descobrir o endereço deste servidor: informe --domain')"
    name=$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]')
    if [ "$name" != "$had" ] || [ ! -f "$home/current/sum" ]; then
        check_name
    fi
    if ! command -v docker >/dev/null || [ -z "$(docker ps --quiet --filter label=com.docker.compose.project=anarchy 2>/dev/null)" ]; then
        check_ports
    fi
    if ! has_docker; then
        ! command -v docker >/dev/null || stop "$(t \
            'the Docker here lacks compose or buildx: add docker-compose-plugin and docker-buildx-plugin' \
            'o Docker daqui está sem compose ou buildx: instale docker-compose-plugin e docker-buildx-plugin')"
        docker_from_its_repository
    fi
    systemctl enable --quiet --now docker
    check_internet
    fresh=
    [ -f "$home/current/sum" ] || fresh=1
    first_fetch "$home"
    docker image inspect anarchy-bot >/dev/null 2>&1 || build "$home/current" anarchy-bot
    # What answers at a name and at an address is not the same, and both take the same ports.
    [ -z "$had" ] || [ "$had" = "$name" ] || compose down
    put ADDRESS "$name"
    cpus=$(nproc)
    [ "$cpus" -lt 2 ] || cpus=2
    grep -q '^CPUS=' "$settings" || put CPUS "$cpus"
    put SIGN_IN_WITH "sudo docker compose -p anarchy exec --user node team"
    keep_off
    docker_apply
    docker_start || stop "$(t 'it did not start correctly: see docker compose -p anarchy logs' \
        'não iniciou corretamente: veja docker compose -p anarchy logs')"
    docker_link
    # Says where to sign in to reach it from anywhere, on a program that has accounts.
    compose exec -T --user anarchy team anarchy-bot setup --data /data/private ||
        warn "$(t "It was not joined to an account: run sh $home/current/linux/install.sh setup" \
            "Não entrou numa conta: rode sh $home/current/linux/install.sh setup")"
    [ -z "$fresh" ] ||
        compose exec -T --user anarchy team anarchy-bot map --data /data/private
}

# --- On the computer of the person, in their folder -----------------------------------------------

computer_program() { "$own/current/anarchy-bot" "$@"; }
computer_stop() { computer_program stop >/dev/null 2>&1 || :; }
computer_start() { computer_program start >/dev/null; }
computer_logs() { computer_program logs 2>/dev/null | tail -n 30 || :; }
computer_schema() { computer_program schema; }
computer_data() { say "${XDG_DATA_HOME:-$HOME/.local/share}/anarchy-bot"; }
computer_backup() {
    computer_program backup >&2 &&
        newest_backup "$(computer_data)/backups"
}
computer_restore() { computer_program restore "$1"; }
computer_keep() { :; }
computer_unkeep() { :; }
computer_prepare() { :; }
computer_apply() {
    printf 'KIND=computer\nINSTALLER=%s\n' "$own/current/linux/install.sh" >"$own/current/install.env"
    mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" \
        "$HOME/.local/share/icons/hicolor/scalable/apps"
    ln -sfn "$own/current/anarchy-bot" "$HOME/.local/bin/anarchy-bot"
    cp "$own/current/web/public/icon.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/anarchy-bot.svg"
    printf '[Desktop Entry]\nType=Application\nName=anarchy-bot\nExec="%s" open\nIcon=anarchy-bot\nTerminal=false\nCategories=Utility;\nStartupWMClass=anarchy-bot\n' \
        "$own/current/anarchy-bot" >"$HOME/.local/share/applications/anarchy-bot.desktop"
}

install_computer() {
    check_room 500 "$own"
    command -v curl >/dev/null || stop "$(t 'install curl first' 'instale o curl primeiro')"
    check_internet
    mkdir -p "$own"
    first_fetch "$own"
    computer_apply
    put_tools
    computer_program autostart on 2>/dev/null ||
        warn "$(t 'It will not start by itself when you sign in: this system has no user services.' \
            'Ele não vai iniciar sozinho quando você entrar: este sistema não tem serviços de usuário.')"
    step 'Icon in the menu' 'Ícone no menu'
    case :$PATH: in
        *":$HOME/.local/bin:"*) ;;
        *) say "$(t 'In a terminal:' 'No terminal:') $HOME/.local/bin/anarchy-bot" ;;
    esac
    if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
        computer_program open
        step 'Open' 'Aberto'
        # `setup` ends saying where to sign in, with a screen too.
        [ "$command" != setup ] || computer_program welcome
    else
        computer_start && computer_program welcome
    fi
}

# --- Update, status, removal ---------------------------------------------------------------------

# Back to the one before, with the data as it was if the new one changed its form.
go_back() {
    "${kind}_logs"
    new=$("${kind}_schema") || new=unknown
    "${kind}_stop"
    "${kind}_unkeep"
    rm -rf "$root/current"
    mv "$root/previous" "$root/current"
    old=$("${kind}_schema") || old=
    [ "$new" = "$old" ] || "${kind}_restore" "$backup"
    "${kind}_apply"
    "${kind}_start" || stop "$(t 'the previous version did not start either: see anarchy-bot logs' \
        'a versão anterior também não iniciou: veja anarchy-bot logs')"
    stop "$(t 'the new version did not start: the previous one was restored' \
        'a nova versão não iniciou: a anterior foi restaurada')"
}

update() {
    installed || stop "$(t 'it is not installed yet' 'ainda não está instalado')"
    fetch "$root"
    if cmp -s "$root/new/sum" "$root/current/sum"; then
        rm -rf "$root/new"
        say "$(t 'Already up to date.' 'Já está atualizado.')"
        return
    fi
    "${kind}_prepare"
    "${kind}_stop"
    backup=$("${kind}_backup") || {
        "${kind}_start" || :
        stop "$(t 'the backup failed, so nothing was changed' 'o backup falhou, então nada foi alterado')"
    }
    say "Backup: $backup"
    "${kind}_keep"
    rm -rf "$root/previous"
    mv "$root/current" "$root/previous"
    mv "$root/new" "$root/current"
    "${kind}_apply"
    "${kind}_start" || go_back
    done_well "$(t 'Updated.' 'Atualizado.')"
}

# --- Asked by the button of a server -------------------------------------------------------------

# Written whole: the server reads it while it is written.
answer() {
    say "$*" >"$answers/result.new"
    chmod 644 "$answers/result.new"
    mv "$answers/result.new" "$answers/result"
}
asked() { as_server test -e "$data/private/update/$1"; }
asked_again() {
    for each in wanted wanted-test; do
        ! as_server test "$data/private/update/$each" -nt "$answers/result" || return 0
    done
    return 1
}
# The request and the word to go on are in a folder of the server, and are removed as its user.
forget_request() {
    as_server rm -rf "$data/private/update/wanted" "$data/private/update/wanted-test" \
        "$data/private/update/go" "$data/private/update/remove" || :
}

server_well() {
    systemctl reset-failed anarchy-bot.service 2>/dev/null || :
    systemctl restart anarchy-bot.service && healthy "$home/current/anarchy-bot" "$(setting PORT)"
}
# The one of before, whose server puts the data back itself when it cannot read it.
put_back() {
    # Cut before the one of before was moved: the one there is has nothing to give way to.
    [ -d "$home/previous" ] || {
        answer failed start
        return 1
    }
    systemctl stop anarchy-bot.service 2>/dev/null || :
    rm -rf "$home/current"
    mv "$home/previous" "$home/current"
    answer back
    rm -f "$answers/unproven"
    sh "$home/current/linux/install.sh" apply && server_well
}

# The program that is installed looks for a newer one by the keys it carries, never a lower one,
# and leaves it where only root writes. It is put in its place once the server says no bot is at
# work and the data is copied. Cut in the middle, it is run again and puts right what was left.
auto() {
    kind=server
    trap forget_request EXIT
    # Asked by who removed the server on the screen, which erased what it kept before asking. With
    # a database still there it is a request left over, and nothing is removed.
    if asked remove && ! as_server test -e "$data/private/anarchy.db"; then
        delete=1 yes=1
        uninstall
        return
    fi
    install -d -m 755 "$answers"
    [ -d "$home/current" ] || mv "$home/previous" "$home/current"
    if [ -f "$answers/unproven" ]; then
        if server_well; then
            rm -f "$answers/unproven"
        else
            put_back
            return
        fi
    fi
    asked wanted || asked wanted-test || return 0
    test=
    ! asked wanted-test || test=--test
    answer working
    said=$("$home/current/anarchy-bot" fetch-update $test --into "$answers/fetched") || said='failed unreachable'
    case $said in
        newer\ *) ;;
        *)
            answer "$said"
            return
            ;;
    esac
    rm -rf "$home/new"
    mkdir -p "$home/new"
    unpack "$answers/fetched/package" "$home" || {
        answer failed write
        return
    }
    rm -f "$answers/fetched/package"
    # One left by a time before would change the program under bots at work.
    as_server rm -f "$data/private/update/go"
    answer ready
    # A server that ended meanwhile waits for nothing.
    until asked go; do
        systemctl is-active --quiet anarchy-bot.service || {
            answer failed write
            return
        }
        # Asked again, as by a server started meanwhile: answered again, or it waits for nothing.
        ! asked_again || answer ready
        sleep 1
    done
    rm -rf "$home/previous"
    : >"$answers/unproven"
    mv "$home/current" "$home/previous"
    mv "$home/new" "$home/current"
    if sh "$home/current/linux/install.sh" apply && server_well; then
        rm -f "$answers/unproven"
        answer 'done'
    else
        put_back
    fi
}

status() {
    case $kind in
        computer) computer_program status ;;
        server) as_server "$home/current/anarchy-bot" status ;;
        docker)
            [ -f "$home/current/sum" ] || stop "$(t 'it is not installed' 'não está instalado')"
            name=$(setting ADDRESS)
            say "https://$name, $(cut -c1-12 "$home/current/sum")"
            compose ps
            if compose exec -T team anarchy-bot health; then
                done_well "$(t 'The server is working.' 'O servidor está funcionando.')"
            else
                warn "$(t 'The server is not working: see docker compose -p anarchy logs team' \
                    'O servidor não está funcionando: veja docker compose -p anarchy logs team')"
            fi
            if command -v curl >/dev/null &&
                curl -fsS --max-time 10 --output /dev/null --connect-to "$name:443:127.0.0.1:443" \
                    "https://$name/health"; then
                say "$(t 'HTTPS answers.' 'O HTTPS responde.')"
            else
                warn "$(t 'HTTPS does not answer: see docker compose -p anarchy logs' \
                    'O HTTPS não responde: veja docker compose -p anarchy logs')"
            fi
            systemctl is-active --quiet anarchy-bot-guard.service || warn "$(t \
                "The bots are NOT kept away from what is near: run sh $home/current/linux/install.sh" \
                "Os bots NÃO estão afastados do que está por perto: rode sh $home/current/linux/install.sh")"
            ;;
    esac
}

uninstall() {
    if [ -n "$delete" ]; then
        say "$(t 'This removes anarchy-bot and EVERYTHING it kept: conversations, files and backups.' \
            'Isto remove o anarchy-bot e TUDO que ele guardou: conversas, arquivos e backups.')"
    else
        say "$(t 'This removes anarchy-bot and keeps its data for a new installation.' \
            'Isto remove o anarchy-bot e guarda os dados para uma nova instalação.')"
    fi
    confirm
    case $kind in
        computer)
            if [ -x "$own/current/anarchy-bot" ]; then
                computer_program autostart off >/dev/null 2>&1 || :
                computer_stop
            fi
            rm -rf "$own" "$HOME/.local/bin/anarchy-bot" \
                "$HOME/.local/share/applications/anarchy-bot.desktop" \
                "$HOME/.local/share/icons/hicolor/scalable/apps/anarchy-bot.svg"
            [ -z "$delete" ] || rm -rf "$(computer_data)"
            ;;
        server)
            systemctl disable --now --quiet anarchy-bot-update.path anarchy-bot.service \
                anarchy-bot-guard.service 2>/dev/null || :
            rm -f "$units/anarchy-bot.service" "$units/anarchy-bot-guard.service" /usr/local/bin/anarchy-bot \
                "$units/anarchy-bot-update.path" "$units/anarchy-bot-update.service"
            systemctl daemon-reload
            rm -rf "$home"
            if [ -n "$delete" ]; then
                rm -rf "$state" "$etc"
                userdel anarchy 2>/dev/null || :
                userdel anarchy-bots 2>/dev/null || :
            fi
            ;;
        docker)
            [ ! -f "$home/current/sum" ] || compose down ${delete:+--volumes}
            docker image rm anarchy-bot anarchy-bot:previous anarchy-bot:next >/dev/null 2>&1 || :
            systemctl disable --now --quiet anarchy-bot-guard.service 2>/dev/null || :
            rm -f "$units/anarchy-bot-guard.service"
            systemctl daemon-reload
            rm -rf "$home"
            [ -z "$delete" ] || rm -rf "$etc"
            ;;
    esac
    # Written by the "Allow" button of the screen, which only an administrator may take back.
    [ "$(id -u)" != 0 ] || rm -f /etc/polkit-1/rules.d/49-anarchy-bot-awake.rules
    done_well "$(t 'Removed.' 'Removido.')"
}

# --- What was asked ------------------------------------------------------------------------------

parse() {
    command=install chosen='' domain='' from='' version='' yes='' delete='' no_tools='' no_browser=''
    certificate='' certificate_key='' join=''
    case ${1:-} in
        install | setup | update | status | link | uninstall | apply | auto)
            command=$1
            shift
            ;;
    esac
    while [ $# -gt 0 ]; do
        case $1 in
            --yes) yes=1 ;;
            --delete-data) delete=1 ;;
            --no-tools) no_tools=1 ;;
            --no-browser) no_browser=1 ;;
            --computer | --server | --docker) chosen=${1#--} ;;
            --domain | --name | --from | --version | --certificate | --certificate-key | --join)
                [ $# -gt 1 ] || stop "$(t "$1 needs a value" "$1 precisa de um valor")"
                case $1 in
                    --domain | --name) domain=$2 ;;
                    --from) from=$2 ;;
                    --version) version=${2#v} ;;
                    --certificate) certificate=$2 ;;
                    --certificate-key) certificate_key=$2 ;;
                    # The word of the app: only what one is made of, as it goes on a command.
                    --join)
                        case $2 in
                            '' | *[!A-Za-z0-9-]*) stop "$(t 'this word is not valid: get a new line in the app' \
                                'esta palavra não é válida: gere outra linha no app')" ;;
                        esac
                        join=$2
                        ;;
                esac
                shift
                ;;
            *) stop "$(t "it does not know $1" "$1 não é reconhecido")" ;;
        esac
        shift
    done
}

# What would be done, said before it is.
explain() {
    case $1 in
        computer)
            say "$(t 'This computer has a screen. The program will be installed for this user, with an icon in the menu.' \
                'Este computador tem tela. O programa será instalado somente para este usuário, com ícone no menu.')"
            ;;
        *)
            say "$(t 'This machine is a server. It will stay on, with HTTPS.' \
                'Este servidor não tem tela. Ele ficará sempre ativo e com HTTPS.')"
            ;;
    esac
    say "$(t 'This will:' 'Isto vai:')"
    case $1 in
        computer)
            item "$(t "install anarchy-bot for you only, in $own, with an icon in the menu, starting when you sign in" \
                "instalar o anarchy-bot só para você, em $own, com ícone no menu, iniciando quando você entrar")"
            ;;
        server | docker)
            if [ "$1" = server ]; then
                item "$(t "install anarchy-bot in $home, run by systemd as the user anarchy" \
                    "instalar o anarchy-bot em $home, mantido pelo systemd como o usuário anarchy")"
                item "$(t 'create the user anarchy-bots for the bots, closed to what the server keeps and to the networks near' \
                    'criar o usuário anarchy-bots para os bots, fechado ao que o servidor guarda e às redes próximas')"
            else
                item "$(t 'run anarchy-bot with Docker' 'rodar o anarchy-bot com Docker')"
                has_docker || item "$(t 'install Docker from its official repository' \
                    'instalar o Docker pelo repositório oficial')"
            fi
            item "$(t 'answer by HTTPS on ports 443 and 80, with a certificate from Let'\''s Encrypt, whose terms you accept with this' \
                'responder por HTTPS nas portas 443 e 80, com um certificado do Let'\''s Encrypt, cujos termos você aceita com isto')"
            item "$(t 'open those two ports in the firewall of this machine, when ufw is on' \
                'abrir essas duas portas no firewall desta máquina, quando o ufw está ligado')"
            ;;
    esac
    if [ "$1" != docker ] && [ -z "$no_tools" ]; then
        item "$(t 'put Claude Code and Codex, by their official installers' \
            'colocar o Claude Code e o Codex, pelos instaladores oficiais')"
    fi
    if [ "$1" = server ] && [ -z "$no_browser" ]; then
        item "$(t 'put a browser for the bots, when there is none and the machine has the memory' \
            'colocar um navegador para os bots, quando não há um e a máquina tem memória')"
    fi
}

# Says what will be done and lets the person change where.
choose() {
    there=$(existing)
    if [ -n "$there" ]; then
        [ -z "$chosen" ] || [ "$chosen" = "$there" ] || stop "$(t \
            "it is already installed here ($there): uninstall it first, which keeps the data" \
            "já está instalado aqui ($there): desinstale antes, o que guarda os dados")"
        kind=$there
        say "$(t 'anarchy-bot is already here: this puts right what is not.' \
            'O anarchy-bot já está aqui: isto conserta o que não estiver certo.')"
        return
    fi
    if [ -n "$chosen" ]; then
        kind=$chosen
    elif has_screen; then
        kind=computer
    else
        kind=server
    fi
    while :; do
        explain "$kind"
        [ -z "$yes" ] || return 0
        has_terminal || stop "$(t 'say --yes to go on without being asked' \
            'diga --yes para continuar sem perguntas')"
        answer_to "$(t 'Enter installs as recommended. M changes something, n stops:' \
            'Enter instala do jeito recomendado. M muda algo, n para:')"
        case $answer in
            '' | y | Y | s | S) return 0 ;;
            m | M)
                say "$(t '1) my computer   2) a server' '1) meu computador   2) um servidor')$(
                    ! has_docker || t '   3) a server with Docker' '   3) um servidor com Docker'
                )"
                answer_to '>'
                case $answer in
                    1) kind=computer ;;
                    2) kind=server ;;
                    3) ! has_docker || kind=docker ;;
                esac
                ;;
            *) stop "$(t 'nothing was changed' 'nada foi alterado')" ;;
        esac
    done
}

# Runs this again as root, with what was chosen. When it came by a pipe there is no file to run, so
# the same one is taken again.
as_root() {
    [ "$(id -u)" != 0 ] || return 0
    command -v sudo >/dev/null || stop "$(t 'run this as root' 'rode isto como root')"
    script=$0
    case $script in
        *.sh) ;;
        *)
            script=$(mktemp)
            download "$script" "$releases/latest/download/install.sh"
            ;;
    esac
    exec sudo --preserve-env=ANARCHY_NO_MAP,ANARCHY_NO_ACCOUNTS,ANARCHY_NO_REPORTS,NO_COLOR,LANG,LC_ALL,LC_MESSAGES \
        -- sh "$script" "$@"
}

main() {
    case ${0##*/} in
        install-server.sh) as_server_script=1 ;;
        *) as_server_script= ;;
    esac
    parse "$@"
    [ -z "$as_server_script" ] || [ -n "$chosen$(existing)" ] || chosen=server
    check_machine
    case $command in
        apply)
            kind=server
            apply_server
            return
            ;;
        auto)
            auto
            return
            ;;
        install | setup) choose ;;
        *)
            kind=$(existing)
            [ -n "$kind" ] || stop "$(t 'it is not installed' 'não está instalado')"
            ;;
    esac
    if [ "$kind" = computer ]; then
        [ "$(id -u)" != 0 ] || stop "$(t 'on your own computer, run this without sudo' \
            'no seu computador, rode isto sem sudo')"
        root=$own
    else
        case $command in
            install | setup)
                # Said and accepted already: root asks nothing again.
                as_root "$@" --yes "--$kind"
                ;;
            *) as_root "$@" ;;
        esac
        root=$home
    fi
    case $command in
        install | setup) "install_$kind" ;;
        update) update ;;
        status) status ;;
        link)
            if [ "$kind" = docker ]; then
                docker_link
            else
                anarchy-bot link
            fi
            ;;
        uninstall) uninstall ;;
    esac
}

# Last, so that half a script, cut by the network, runs nothing.
main "$@" </dev/null
