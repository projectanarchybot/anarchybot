#!/bin/bash
# Packs what was built in `target/release`, as a release holds it: `pack.sh <system-machine>`,
# from the root of the project.
set -euo pipefail

name=$1
cp LICENSE.md NOTICES.txt target/release/
# The installers go with the public keys, which check what they get afterwards.
# With `sed`, since there may be no key yet, which `grep` takes for a failure.
keys=$(tr -d '\r' <crates/server/release-keys.txt | sed -e '/^#/d' -e '/^$/d' | paste -sd ' ' -)
sed -i.was "s|^keys=''\$|keys='$keys'|" linux/install.sh
# Without the end of the line, which a checkout of Windows writes its own way.
sed -i.was "s|^    \$keys = ''|    \$keys = '$keys'|" windows/install.ps1
grep -qF "keys='$keys'" linux/install.sh
grep -qF "keys = '$keys'" windows/install.ps1
if [[ $name == windows-* ]]; then
    7z a "anarchy-bot-$name.zip" ./target/release/{anarchy-bot.exe,anarchy-botw.exe,anarchy-voice.exe,LICENSE.md,NOTICES.txt} ./windows/install.ps1
else
    # On Linux, also what installs it, with Docker or without.
    server=()
    if [[ $name == linux-* ]]; then
        server=(--directory "$PWD" Dockerfile docker/compose.yaml docker/compose.address.yaml docker/guard-network
            linux/{install.sh,start,as-agent,guard,anarchy-bot} web/public/icon.svg)
    fi
    tar --create --gzip --file "anarchy-bot-$name.tar.gz" --directory target/release anarchy-bot anarchy-voice LICENSE.md NOTICES.txt ${server[@]+"${server[@]}"} # the old bash of macOS minds an empty list
fi
ls -l target/release/anarchy-bot* target/release/anarchy-voice* anarchy-bot-*
