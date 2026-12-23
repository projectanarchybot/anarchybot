"""Turns the voice on with the real program and models, speaks three sentences, hears them back and
says how long each took and how many words were lost. Talks to `anarchy-voice` as the server does."""

import json
import os
import re
import struct
import subprocess
import sys
import threading
import time
import unicodedata
import wave

program, data = sys.argv[1], sys.argv[2]
# What is written to be spoken, the language, and the words it should come to.
SENTENCES = [
    ("Lembra de pagar a conta de luz na sexta de manhã.", "pt",
     "lembra de pagar a conta de luz na sexta de manhã"),
    ("A consulta é às 15:30 e custa R$ 120,00.", "pt",
     # The model that hears writes hours and money back as figures.
     "a consulta é às 15h30 e custa r 120 00"),
    ("The meeting moved to Friday afternoon.", "en", "the meeting moved to friday afternoon"),
    ("Please remind me to buy bread and milk tomorrow morning before work.", "en",
     "please remind me to buy bread and milk tomorrow morning before work"),
]

process = subprocess.Popen([program, "--data", data], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
last = 0


def ask(**request):
    global last
    last += 1
    process.stdin.write((json.dumps({"id": last, **request}) + "\n").encode())
    process.stdin.flush()
    return last


def answer(wanted):
    while True:
        reply = json.loads(process.stdout.readline())
        sound = process.stdout.read(reply.get("bytes", 0)) if reply["tell"] == "sound" else b""
        if reply["id"] == wanted:
            if reply["tell"] == "failed":
                sys.exit(f"failed: {reply['why']}")
            return reply, sound


def words(text):
    return re.findall(r"\w+", unicodedata.normalize("NFC", text.lower()))


def lost(expected, heard):
    row = list(range(len(heard) + 1))
    for i, one in enumerate(expected, 1):
        before, row[0] = row[0], i
        for j, other in enumerate(heard, 1):
            before, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, before + (one != other))
    return row[-1]


def peak_memory():
    """The most each process of the voice has held, in MB."""
    found = {}
    if not os.path.isdir("/proc"):
        return "not told on this system"
    for pid in os.listdir("/proc"):
        if not pid.isdigit():
            continue
        try:
            status = open(f"/proc/{pid}/status").read()
        except OSError:
            continue
        name = re.search(r"^Name:\s*(.+)$", status, re.M).group(1)
        high = re.search(r"^VmHWM:\s*(\d+)", status, re.M)
        if high and name in ("anarchy-voice", "pocket-tts"):
            found[name] = int(high.group(1)) // 1024
    return found


started = time.monotonic()
answer(ask(ask="install", english=True))
installed = time.monotonic() - started
status, _ = answer(ask(ask="status"))
report = [f"Downloaded in {installed:.0f} s: state {status['state']}, parts {status['parts']}"]
if status["state"] != "on":
    sys.exit(report[0])

missed = total = 0
for number, (text, language, expected) in enumerate(SENTENCES, 1):
    started = time.monotonic()
    request = ask(ask="speak", text=text, language=language)
    first, samples = None, bytearray()
    while True:
        reply, sound = answer(request)
        if reply["tell"] == "done":
            break
        first = first or time.monotonic() - started
        samples += sound
    took = time.monotonic() - started
    source = struct.unpack(f"<{len(samples) // 2}h", samples[: len(samples) // 2 * 2])
    # From 24 kHz to the 16 kHz the page records at.
    resampled = []
    for at in range(len(source) * 2 // 3):
        place = at * 1.5
        low = int(place)
        high = min(low + 1, len(source) - 1)
        resampled.append(round(source[low] + (source[high] - source[low]) * (place - low)))
    path = os.path.abspath(f"{data}/said-{number}.wav")
    with wave.open(path, "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(16_000)
        file.writeframes(struct.pack(f"<{len(resampled)}h", *resampled))

    started = time.monotonic()
    reply, _ = answer(ask(ask="hear", files=[path], names=["Lia", "Tobias"]))
    hearing = time.monotonic() - started
    heard = reply["texts"][0]
    loud = (sum(one * one for one in source) / max(len(source), 1)) ** 0.5
    plain, _ = answer(ask(ask="hear", files=[path], names=[]))
    wrong = lost(words(expected), words(heard))
    missed, total = missed + wrong, total + len(words(expected))
    seconds = len(source) / 24_000
    report.append(
        f"{number}. first sound {first * 1000:.0f} ms, {seconds:.1f} s of sound in {took:.1f} s, "
        f"written down in {hearing:.1f} s, {wrong} words wrong of {len(words(expected))}: “{heard}” "
        f"(loudness {loud:.0f}; without names: “{plain['texts'][0]}”)"
    )

# A call: the first sentence as a microphone would take it, at its own pace, then quiet.
FRAME = 3200
with wave.open(os.path.abspath(f"{data}/said-1.wav"), "rb") as file:
    spoken = file.readframes(file.getnframes())
listening = ask(ask="listen", language="pt")
heard = []


def read_heard():
    while True:
        reply, _ = answer(listening)
        if reply["tell"] == "said":
            heard.append((time.monotonic(), reply["text"]))
            return


# Read as the sound goes, so that the time of what is told is true.
reader = threading.Thread(target=read_heard, daemon=True)
reader.start()
ended = None
sound = spoken + bytes(FRAME * 30)
for at in range(0, len(sound), FRAME):
    frame = sound[at : at + FRAME]
    request = json.dumps({"id": last + 1, "ask": "frames", "of": listening, "bytes": len(frame)})
    process.stdin.write(request.encode() + b"\n" + frame)
    process.stdin.flush()
    time.sleep(len(frame) / 32_000)
    if ended is None and at + FRAME >= len(spoken):
        ended = time.monotonic()
reader.join(timeout=60)
if not heard:
    sys.exit("the live hearing told of nothing said")
said, text = heard[0]
ask(ask="stop", of=listening)
speaking = ask(ask="speak", text="Pronto, anotei.", language="pt")
answer(speaking)
first = time.monotonic()
report.append(
    f"In a call: heard “{text}” {said - ended:.2f} s after the end of speech, "
    f"first sound of a reply {first - said:.2f} s later, without the time the bot takes to answer"
)

report.append(f"Word error over all: {100 * missed / total:.1f}%")
report.append(f"Most memory held, MB: {peak_memory()}")
process.stdin.close()
process.wait(timeout=30)
print("\n".join(report))
with open(os.environ.get("GITHUB_STEP_SUMMARY", os.devnull), "a") as summary:
    summary.write("\n".join(f"- {line}" for line in report) + "\n")
