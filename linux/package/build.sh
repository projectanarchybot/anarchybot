#!/bin/bash
# Makes the packages of Debian and of Fedora out of what was built in `target/release`:
# `linux/package/build.sh <x64|arm64> <version> <folder to leave them in>`, from the root of the
# project. Needs `dpkg-dev` and `rpm`.
set -euo pipefail

arch=$1 version=$2
mkdir -p "$3"
out=$(cd "$3" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
case $arch in
    x64) deb_arch=amd64 rpm_arch=x86_64 ;;
    arm64) deb_arch=arm64 rpm_arch=aarch64 ;;
    *) echo "no package for $arch" >&2 && exit 1 ;;
esac
maintainer='anarchy-bot <372123080+projectanarchybot@users.noreply.github.com>'
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# What both put on the machine; `install.env` tells the program that a package of the system did.
files() {
    local root=$1 kind=$2
    install -d -m 755 "$root/usr/lib/anarchy-bot" "$root/usr/bin" "$root/usr/share/applications" \
        "$root/usr/share/icons/hicolor/scalable/apps" "$root/usr/share/metainfo"
    for program in anarchy-bot anarchy-voice; do
        install -m 755 "target/release/$program" "$root/usr/lib/anarchy-bot/$program"
        strip --strip-unneeded "$root/usr/lib/anarchy-bot/$program"
    done
    printf 'KIND=%s\n' "$kind" >"$root/usr/lib/anarchy-bot/install.env"
    chmod 644 "$root/usr/lib/anarchy-bot/install.env"
    ln -s ../lib/anarchy-bot/anarchy-bot "$root/usr/bin/anarchy-bot"
    install -m 644 "$here/anarchy-bot.desktop" "$root/usr/share/applications/anarchy-bot.desktop"
    install -m 644 "$here/anarchy-bot.metainfo.xml" "$root/usr/share/metainfo/anarchy-bot.metainfo.xml"
    install -m 644 web/public/icon.svg "$root/usr/share/icons/hicolor/scalable/apps/anarchy-bot.svg"
}

# --- Debian and Ubuntu ------------------------------------------------------------------------

deb=$work/deb
files "$deb" deb
docs=$deb/usr/share/doc/anarchy-bot
install -d -m 755 "$docs" "$deb/DEBIAN"
{
    printf 'Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\n\n'
    printf 'Files: *\nCopyright: 2026 RFL\nLicense: FSL-1.1-ALv2\n'
    sed 's/^$/./; s/^/ /' LICENSE.md
} >"$docs/copyright"
printf 'anarchy-bot (%s) stable; urgency=medium\n\n  * Release %s.\n\n -- %s  %s\n' \
    "$version" "$version" "$maintainer" "$(date -R)" | gzip -9 -n >"$docs/changelog.gz"
gzip -9 -n -c NOTICES.txt >"$docs/NOTICES.txt.gz"
chmod 644 "$docs"/*

# The libraries of this machine that the programs were linked with, by the names of their packages.
mkdir -p "$work/shlibs/debian"
printf 'Source: anarchy-bot\n\nPackage: anarchy-bot\nArchitecture: any\n' >"$work/shlibs/debian/control"
libraries=$(cd "$work/shlibs" && dpkg-shlibdeps -O --ignore-missing-info \
    "$deb"/usr/lib/anarchy-bot/anarchy-bot "$deb"/usr/lib/anarchy-bot/anarchy-voice |
    sed -n 's/^shlibs:Depends=//p')

cat >"$deb/DEBIAN/control" <<CONTROL
Package: anarchy-bot
Version: $version
Architecture: $deb_arch
Maintainer: $maintainer
Section: utils
Priority: optional
Installed-Size: $(du -sk "$deb/usr" | cut -f1)
Depends: $libraries, xdg-utils
Recommends: chromium | google-chrome-stable | microsoft-edge-stable, git, ripgrep
Description: personal assistant made of bots
 Bots that use Claude Code and Codex, opened from the menu of the system.
 Removing the package keeps what you made with it. To delete that too, first use
 "Remove the server" in the settings of the program.
CONTROL
for script in prerm postrm; do
    cat "$here/leaving.sh" "$here/$script.deb" >"$deb/DEBIAN/$script"
    chmod 755 "$deb/DEBIAN/$script"
done
dpkg-deb --root-owner-group -Zxz --build "$deb" "$out/anarchy-bot-linux-$arch.deb" >/dev/null

# --- Fedora and its relatives -----------------------------------------------------------------

rpm=$work/rpm
files "$rpm/root" rpm
install -d -m 755 "$rpm/root/usr/share/licenses/anarchy-bot"
install -m 644 LICENSE.md NOTICES.txt "$rpm/root/usr/share/licenses/anarchy-bot/"
{
    cat <<SPEC
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none
Name: anarchy-bot
Version: $version
Release: 1
Summary: Personal assistant made of bots
License: LicenseRef-FSL-1.1-ALv2
URL: https://github.com/projectanarchybot/anarchybot
Requires: xdg-utils
# Its removal acts as each person by runuser, which the smallest systems lack.
Requires: util-linux
Recommends: chromium
Recommends: git-core
Recommends: ripgrep

%description
Bots that use Claude Code and Codex, opened from the menu of the system.
Removing the package keeps what you made with it. To delete that too, first use
"Remove the server" in the settings of the program.

%install
cp -a $rpm/root/. %{buildroot}/

%preun
SPEC
    cat "$here/leaving.sh" "$here/preun.rpm"
    cat <<SPEC

%files
%dir /usr/lib/anarchy-bot
/usr/lib/anarchy-bot/*
/usr/bin/anarchy-bot
/usr/share/applications/anarchy-bot.desktop
/usr/share/metainfo/anarchy-bot.metainfo.xml
/usr/share/icons/hicolor/scalable/apps/anarchy-bot.svg
%license /usr/share/licenses/anarchy-bot

%changelog
* $(LC_ALL=C date '+%a %b %d %Y') $maintainer - $version-1
- Release $version.
SPEC
} >"$rpm/anarchy-bot.spec"
rpmbuild -bb --target "$rpm_arch" --define "_topdir $rpm/build" --define "_rpmdir $rpm/done" \
    "$rpm/anarchy-bot.spec" >"$work/rpmbuild.log" 2>&1 || { cat "$work/rpmbuild.log" && exit 1; }
cp "$rpm/done/$rpm_arch"/anarchy-bot-*.rpm "$out/anarchy-bot-linux-$arch.rpm"
ls -l "$out"/anarchy-bot-linux-"$arch".{deb,rpm}
