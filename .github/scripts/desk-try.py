#!/usr/bin/env python3
"""The window of the program and the icon by the clock, as a person of Linux has them: on a
screen of its own, with a panel that shows the icon. Says what is so, measures, and takes pictures.

Run inside `xvfb-run` and `dbus-run-session`, as: desk-try.py <program> <web> <pictures>
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

from gi.repository import GdkPixbuf, Gio, GLib

PROGRAM, WEB, PICTURES = (os.path.abspath(path) for path in sys.argv[1:4])
HOME = tempfile.mkdtemp(prefix="desk-")
DATA = os.path.join(HOME, "data")
OPTIONS = ["--data", DATA, "--web", WEB, "--project", os.path.join(HOME, "project")]
os.makedirs(os.path.join(HOME, "project"))
BUS = Gio.bus_get_sync(Gio.BusType.SESSION)


def check(good, what):
    if not good:
        raise SystemExit(f"not so: {what}")
    print(f"ok: {what}", flush=True)


def wait(ask, what, seconds=60):
    """What `ask` answers, once it answers something."""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        answer = ask()
        if answer:
            return answer
        time.sleep(0.05)
    picture("failed")
    raise SystemExit(f"it did not happen: {what}")


def output(*command):
    return subprocess.run(command, capture_output=True, text=True).stdout.split()


def program(*words, env=None):
    return subprocess.run([PROGRAM, *words], env=env, timeout=120).returncode


def healthy():
    try:
        return urllib.request.urlopen("http://127.0.0.1:4317/health", timeout=2).status == 204
    except OSError:
        return False


def windows():
    return output("xdotool", "search", "--onlyvisible", "--class", "^anarchy-bot$")


def companions():
    return output("pgrep", "-f", f"^{PROGRAM} icon ")


def browsers():
    """The browsers of the window, and not the processes each one starts."""
    profile = f"--user-data-dir={DATA}/window"
    found = []
    for pid in output("pgrep", "-f", "--", profile):
        with open(f"/proc/{pid}/cmdline", "rb") as line:
            if b"--type=" not in line.read():
                found.append(pid)
    return found


def picture(name):
    os.makedirs(PICTURES, exist_ok=True)
    subprocess.run(["import", "-window", "root", os.path.join(PICTURES, f"{name}.png")])


def call(name, path, interface, method, arguments=None):
    return BUS.call_sync(name, path, interface, method, arguments, None, 0, 10000, None).unpack()


def read(name, path, interface, key):
    properties = "org.freedesktop.DBus.Properties"
    return call(name, path, properties, "Get", GLib.Variant("(ss)", (interface, key)))[0]


def item():
    """The icon the panel holds, as its bus name and path."""
    watcher = "org.kde.StatusNotifierWatcher"
    try:
        items = read(watcher, "/StatusNotifierWatcher", watcher, "RegisteredStatusNotifierItems")
    except GLib.Error:
        return None
    for held in items:
        name, slash, path = held.partition("/")
        path = slash + path or "/StatusNotifierItem"
        try:
            if read(name, path, "org.kde.StatusNotifierItem", "Id") == "anarchy-bot":
                return name, path
        except GLib.Error:
            pass
    return None


def says():
    """What the tip of the icon says."""
    held = item()
    return held and read(*held, "org.kde.StatusNotifierItem", "ToolTip")[2]


def rows():
    """The rows of the menu, as what each says, whether it can be picked and its number."""
    name, path = item()
    menu = read(name, path, "org.kde.StatusNotifierItem", "Menu")
    asked = GLib.Variant("(iias)", (0, -1, []))
    _, (_, _, children) = call(name, menu, "com.canonical.dbusmenu", "GetLayout", asked)
    return {
        held["label"]: (held.get("enabled", True), number)
        for number, held, _ in children
        if "label" in held
    }


def pick(label):
    name, path = item()
    menu = read(name, path, "org.kde.StatusNotifierItem", "Menu")
    number = rows()[label][1]
    asked = GLib.Variant("(isvu)", (number, "clicked", GLib.Variant("s", ""), 0))
    call(name, menu, "com.canonical.dbusmenu", "Event", asked)


def menu_picture():
    """Opens the menu with the mouse, where the green dot of the icon is on the screen."""
    picture("panel")
    screen = GdkPixbuf.Pixbuf.new_from_file(os.path.join(PICTURES, "panel.png"))
    dots, row, channels = screen.get_pixels(), screen.get_rowstride(), screen.get_n_channels()
    green = [
        (x, y)
        for y in range(screen.get_height())
        for x in range(screen.get_width())
        if all(abs(dots[y * row + x * channels + at] - want) < 28 for at, want in enumerate((19, 147, 90)))
    ]
    if not green:
        print("no picture of the menu: the icon was not found on the panel")
        return
    x = sum(point[0] for point in green) // len(green)
    y = sum(point[1] for point in green) // len(green)
    subprocess.run(["xdotool", "mousemove", str(x - 3), str(y - 3), "click", "3"])
    time.sleep(1.5)
    picture("menu")
    subprocess.run(["xdotool", "key", "Escape"])


def ticks(pid):
    with open(f"/proc/{pid}/stat") as stat:
        fields = stat.read().rsplit(")", 1)[1].split()
    return int(fields[11]) + int(fields[12])


def switches(pid):
    total = 0
    for task in os.listdir(f"/proc/{pid}/task"):
        with open(f"/proc/{pid}/task/{task}/status") as status:
            total += sum(int(line.split()[1]) for line in status if "ctxt_switches" in line)
    return total


def kilobytes(pid, field):
    with open(f"/proc/{pid}/smaps_rollup") as rollup:
        return next(int(line.split()[1]) for line in rollup if line.startswith(field))


def opened():
    """Opens it and says how long until the window is on the screen."""
    before = time.monotonic()
    check(program("open", *OPTIONS) == 0, "open ended well")
    wait(windows, "a window")
    return int((time.monotonic() - before) * 1000)


def close_window():
    subprocess.run(["wmctrl", "-c", "anarchy-bot", "-x"])
    wait(lambda: not windows() and not browsers(), "the window closed, and its browser")


def main():
    os.environ["LANG"] = "pt_BR.UTF-8"
    print(f"cold, from the start of the server to the window: {opened()} ms")
    check(healthy(), "the server answers")
    check(len(windows()) == 1 and len(browsers()) == 1, "one window, of one browser")
    wait(lambda: item(), "the icon on the panel")
    wait(lambda: says() == "Ligado", f"the icon says it is on, and said {says()}")
    time.sleep(4)
    picture("window-first")

    first = windows()
    check(program("open", *OPTIONS) == 0, "open again ended well")
    time.sleep(2)
    # It is shrunk and shown again, which a busy machine takes longer to do.
    wait(lambda: windows() == first and len(browsers()) == 1, "the same window came back")

    subprocess.run(["xdotool", "windowsize", first[0], "820", "640"])
    time.sleep(2)
    size = output("xdotool", "getwindowgeometry", first[0])[-1]
    close_window()
    check(healthy(), "closing the window did not stop the bots")
    check(len(companions()) == 1, "the icon stays")

    print(f"from the touch to the window, with the server up: {opened()} ms")
    time.sleep(3)
    again = output("xdotool", "getwindowgeometry", windows()[0])[-1]
    check(again == size, f"the size was kept: {size}, then {again}")
    picture("window-again")
    close_window()

    for label in ("Abrir", "Entrar no celular", "Configurações", "Parar tudo"):
        check(rows()[label][0], f"the menu offers {label}")
    menu_picture()

    pick("Entrar no celular")
    wait(windows, "the window of entering by the phone")
    time.sleep(3)
    picture("window-phone")
    close_window()

    (pid,) = companions()
    time.sleep(5)
    before = ticks(pid), switches(pid)
    time.sleep(60)
    spent = ticks(pid) - before[0], switches(pid) - before[1]
    print(f"the icon at rest: PSS {kilobytes(pid, 'Pss:')} kB, private {kilobytes(pid, 'Private_Dirty:')} kB")
    print(f"in 60 s at rest: {spent[0]} ticks of processor, {spent[1]} context switches")
    check(spent[0] <= 5, "the icon at rest takes no processor")

    stranger = subprocess.run(
        ["sudo", "-u", "nobody", "python3", "-c",
         "import socket,sys; socket.socket(socket.AF_UNIX).connect(sys.argv[1])",
         os.path.join(DATA, "desk.sock")],
        capture_output=True,
    )
    check(stranger.returncode != 0, "another user cannot ask anything of it")

    pick("Parar tudo")
    wait(lambda: not healthy(), "the server stopped")
    wait(lambda: says() == "Parado", "the icon says it is stopped")
    check(not rows()["Parar tudo"][0], "nothing is left to stop")
    picture("stopped")

    pick("Abrir")
    wait(healthy, "the menu starts it again")
    wait(windows, "and shows the window")
    wait(lambda: says() == "Ligado", "the icon says it is on again")

    check(program("stop", *OPTIONS) == 0, "stop ended well")
    check(not companions() and not browsers(), "stop left nothing running")

    # A computer with no browser that opens a window: the usual one gets the link.
    stubs = os.path.join(HOME, "stubs")
    os.makedirs(stubs)
    asked = os.path.join(HOME, "asked")
    with open(os.path.join(stubs, "xdg-open"), "w") as stub:
        stub.write(f'#!/bin/sh\necho "$1" >> {asked}\n')
    os.chmod(os.path.join(stubs, "xdg-open"), 0o755)
    for needed in ("sh", "systemd-run"):
        os.symlink(shutil.which(needed), os.path.join(stubs, needed))
    check(program("open", *OPTIONS, env={**os.environ, "PATH": stubs}) == 0, "open ended well")
    with open(asked) as said:
        check("/enter?once=" in said.read(), "the usual browser got the link")
    check(not windows(), "and no window opened")
    check(program("stop", *OPTIONS) == 0, "stop ended well")


try:
    main()
finally:
    subprocess.run([PROGRAM, "stop", "--data", DATA], timeout=60)
    for name in ("server.log", "desk.log"):
        path = os.path.join(DATA, name)
        if os.path.exists(path):
            with open(path, errors="replace") as log:
                print(f"--- {name}", log.read()[-4000:], sep="\n")
