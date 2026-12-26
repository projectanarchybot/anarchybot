# What the tries of a server share, read by them with `.`: a machine of Debian or Ubuntu with
# systemd, which is a container here, the releases it is given and entering it from outside.
# The try is run with `<image of the system> <the packed program>`, by root.
system=$1 archive=$2
name=team.localhost
address=172.30.0.10
work=$(mktemp -d)
packed=$(basename "$archive")

check() { echo "ok: $1"; }
# In the machine.
inside() { docker exec machine "$@"; }
install_server() { inside sh /root/install-server.sh "$@"; }

# `refused <what it has to say> <command>...`: the command fails, saying so.
refused() {
    local says=$1
    shift
    if "$@" >"$work/said" 2>&1; then
        cat "$work/said"
        echo "it was not refused" && return 1
    fi
    cat "$work/said"
    grep -q -- "$says" "$work/said"
}

# `machine <memory> <packages>`. A test never talks to the real service of accounts, nor to who
# makes anarchy.
machine() {
    printf 'FROM %s\nRUN apt-get update && apt-get install -y --no-install-recommends systemd systemd-sysv iproute2 openssl %s\nCMD ["/sbin/init"]\n' "$system" "$2" |
        docker build --quiet --tag machine -
    docker network create --subnet 172.30.0.0/24 outside >/dev/null
    # Docker inside keeps its images on volumes: it cannot stack its filesystem on the one of a container.
    docker run --detach --name machine --hostname server --privileged --cgroupns private \
        --tmpfs /run --tmpfs /run/lock --volume machine-docker:/var/lib/docker \
        --volume machine-containerd:/var/lib/containerd --memory "$1" --memory-swap "$1" \
        --env ANARCHY_NO_ACCOUNTS=1 --env ANARCHY_NO_REPORTS=1 --env ANARCHY_NO_MAP=1 \
        --network outside --ip "$address" --add-host "$name:$address" machine >/dev/null
    booted
    # This runner is the computer of the person, which knows the name.
    echo "$address $name" >>/etc/hosts
}

booted() {
    for _ in $(seq 120); do
        case $(inside systemctl is-system-running 2>/dev/null || true) in
            running | degraded) return 0 ;;
        esac
        sleep 1
    done
    return 1
}

# The keys of this try, made and used with the tool of the owner, and written into the installer as
# the packaging writes ours. Four releases: the one built, another of it, one that does not start
# and one signed by a stranger.
releases() {
    local key
    key=$(sh release/sign.sh keys "$work/key")
    sh release/sign.sh keys "$work/stranger" >/dev/null
    mkdir "$work/unpacked"
    tar -xzf "$archive" -C "$work/unpacked"
    sed -i "s|^keys='.*'\$|keys='$key'|" "$work/unpacked/linux/install.sh"
    grep -qxF "keys='$key'" "$work/unpacked/linux/install.sh"
    cp "$work/unpacked/linux/install.sh" "$work/install-server.sh"
    release first "$work/unpacked"
    echo again >"$work/unpacked/AGAIN"
    release second "$work/unpacked"
    release strange "$work/unpacked" stranger
    printf '#!/bin/sh\nexit 1\n' >"$work/unpacked/anarchy-bot"
    release broken "$work/unpacked"
    docker cp "$work/install-server.sh" machine:/root/
}
release() {
    mkdir -p "$work/$1"
    tar --create --gzip --file "$work/$1/$packed" --directory "$2" .
    (cd "$work/$1" && sha256sum ./*.tar.gz | sed 's| \./| |' >SHA256SUMS)
    sh release/sign.sh sign "$work/${3:-key}" "$work/$1/SHA256SUMS"
    docker cp "$work/$1" "machine:/root/$1"
}

# `https <curl arguments>`, trusting `$work/root.crt`. Said again to curl, which takes a name of
# `.localhost` for this computer, whatever its hosts say.
https() {
    curl --silent --show-error --cacert "$work/root.crt" --resolve "$name:443:$address" \
        --retry 30 --retry-all-errors --retry-delay 1 "$@"
}
# Enters by the link in what was said, and keeps the cookie.
enter() {
    link=$(grep -o "https://$name/enter?once=[0-9a-f]*" "$work/said" | head -n 1)
    cookie=$(https --fail --output /dev/null --dump-header - "$link" | tr -d '\r' |
        sed -n 's/^set-cookie: \([^;]*\).*/\1/Ip')
    [[ -n $cookie ]]
}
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
