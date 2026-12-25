#!/bin/sh
# What the owner does with the keys that sign a release, on their own computer (docs/publishing.md).
# A script of openssl and not a program of ours: signing never runs anything that GitHub built.
#
#   release/sign.sh keys <file>              makes a pair: the private key in <file>, and prints the public
#   release/sign.sh sign <key> <file>...     writes <file>.sig beside each, giving stable.json,
#                                            test.json and store-list.json their serial
#   release/sign.sh check <file> [<keys>]    says whether <file>.sig is of one of the keys
set -eu

# The public keys the program carries for a file: the list of the store has its own.
carried() {
    case $(basename "$1") in
    store-list.json) echo "$(dirname "$0")/../crates/server/list-keys.txt" ;;
    *) echo "$(dirname "$0")/../crates/server/release-keys.txt" ;;
    esac
}

die() {
    echo "sign.sh: $*" >&2
    exit 1
}

# The line of the public key of a private one, as release-keys.txt has it.
public() { openssl pkey -in "$1" -pubout | sed -n 2p; }

keys_of() { grep -v -e '^#' -e '^[[:space:]]*$' "$1" || true; }

# Each signing is later than the one before, so that an older file is not taken again.
number() {
    numbered=$(mktemp)
    sed -E "s/(\"serial\": *)[0-9]+/\1$(date +%s)/" "$1" >"$numbered"
    cat "$numbered" >"$1"
    rm -f "$numbered"
}

# The app of Android is signed with the key of the app before this: its size and sum in <file> are
# those of the one that lies beside it.
apk=anarchy-bot.apk
measure_apk() {
    grep -q "\"$apk\"" "$1" || return 0
    beside=$(dirname "$1")/$apk
    [ -f "$beside" ] || die "put the signed $apk beside $1"
    if command -v apksigner >/dev/null; then
        apksigner verify "$beside" || die "$beside is not signed for Android"
    fi
    size=$(wc -c <"$beside" | tr -d ' ')
    sum=$(openssl dgst -sha256 -r "$beside" | cut -d ' ' -f 1)
    measured=$(mktemp)
    awk -v name="\"name\": \"$apk\"" -v size="$size" -v sum="$sum" '
        index($0, name) { of_apk = 1 }
        of_apk && /"size":/ { sub(/[0-9]+/, size) }
        of_apk && /"sha256":/ { sub(/"[0-9a-f]+"/, "\"" sum "\""); of_apk = 0 }
        { print }' "$1" >"$measured"
    cat "$measured" >"$1"
    rm -f "$measured"
}

# Whether <file>.sig is of one of the keys listed in the second file.
signed_by() {
    one=$(mktemp)
    for line in $(keys_of "$2"); do
        printf -- '-----BEGIN PUBLIC KEY-----\n%s\n-----END PUBLIC KEY-----\n' "$line" >"$one"
        if openssl pkeyutl -verify -pubin -inkey "$one" -rawin -in "$1" -sigfile "$1.sig" >/dev/null 2>&1; then
            rm -f "$one"
            return 0
        fi
    done
    rm -f "$one"
    return 1
}

openssl version | grep -q '^OpenSSL [3-9]' || die 'this takes OpenSSL 3 or later (on a Mac: brew install openssl)'

command=${1:-}
[ $# -gt 0 ] && shift
case $command in
keys)
    [ $# = 1 ] || die 'say the file for the private key'
    [ ! -e "$1" ] || die "$1 is there already, and a key is not written over"
    (umask 077 && openssl genpkey -algorithm ed25519 -out "$1")
    public "$1"
    ;;
sign)
    [ $# -ge 2 ] || die 'say the private key and the files'
    key=$1
    shift
    [ -r "$key" ] || die "there is no key at $key"
    for file in "$@"; do
        [ -f "$file" ] || die "there is no file at $file"
        keys=$(carried "$file")
        keys_of "$keys" | grep -qxF "$(public "$key")" ||
            echo "sign.sh: this key is not in $(basename "$keys"): no program takes $(basename "$file") signed with it" >&2
        case $(basename "$file") in
        stable.json | test.json)
            ! grep -qE '"(pt|en)": *(""|\[\])' "$file" || die "say in $file what changed, in pt and in en"
            number "$file"
            measure_apk "$file"
            ;;
        store-list.json) number "$file" ;;
        esac
        openssl pkeyutl -sign -inkey "$key" -rawin -in "$file" -out "$file.sig"
        echo "signed: $file.sig"
    done
    ;;
check)
    [ $# -ge 1 ] || die 'say the file that was signed'
    signed_by "$1" "${2:-$(carried "$1")}" || die "$1 is not signed by any of the keys"
    echo "good: $1"
    ;;
*)
    die 'keys <file> | sign <key> <file>... | check <file> [<keys>]'
    ;;
esac
