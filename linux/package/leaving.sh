#!/bin/sh
# What both packages do when the program is removed. Run by the package manager, as root.
set -e

installed=/usr/lib/anarchy-bot

# Ends the servers that people left running, which would go on without their program.
stop_all() {
    for process in /proc/[0-9]*; do
        # One whose file an upgrade replaced is told with " (deleted)" after its path.
        case $(readlink "$process/exe" 2>/dev/null) in
            "$installed/anarchy-bot"*) kill "${process#/proc/}" 2>/dev/null || : ;;
        esac
    done
}

# `each_person <function>`: with the name and the home of everybody on the machine.
each_person() {
    getent passwd | while IFS=: read -r person _ _ _ _ home _; do
        [ ! -d "$home" ] || "$1" "$person" "$home"
    done
}

# What starts the program with the computer would fail at every sign-in. Removed as the person it
# is of, so that no link of theirs has root remove anything else.
forget_start() {
    icon=$2/.config/autostart/anarchy-bot.desktop
    ! grep -qsF "$installed/" "$icon" || runuser -u "$1" -- rm -f "$icon"
    unit=$2/.config/systemd/user/anarchy-bot.service
    grep -qsF "$installed/" "$unit" || return 0
    runuser -u "$1" -- rm -f "$unit" "$2/.config/systemd/user/default.target.wants/anarchy-bot.service"
}

# What the person made with it, only ever on their clear word.
delete_data() {
    data=$2/.local/share/anarchy-bot
    [ -f "$data/anarchy.db" ] && [ ! -L "$data" ] || return 0
    runuser -u "$1" -- rm -rf -- "$data"
}

