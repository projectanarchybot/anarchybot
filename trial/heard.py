"""Says ordinary sentences with every voice and lets another model write down what it hears."""
import http.client, os, subprocess, sys, time, urllib.parse
import numpy as np, sherpa_onnx as so, soundfile as sf
from voice import THREADS, distance, folder, kind, name, one, plain, speaker

SAY = [
    "Oi! Tudo bem?",
    "Achei três que chegam antes de sexta.",
    "O café acaba na quarta, e o fornecedor subiu nove por cento.",
    "Quer que eu coloque um lembrete para comprar hoje, às seis da tarde?",
    "Não consegui abrir a página da prefeitura. Tento de novo amanhã cedo?",
    "Amanhã você tem dentista às duas e meia da tarde, e a conta de luz, de duzentos e quatorze reais e noventa centavos, vence na quinta.",
]
# Only voices whose licence allows a paid product, besides the one of the language.
POCKET = ["rafael", "eve", "vera", "mary", "charles", "alba", "bill_boerst", "caro_davy", "peter_yearsley", "marius", "javert"]
PORT = 8123

def super_says():
    tts = speaker()
    def say(voice, text):
        config = so.GenerationConfig()
        config.sid, config.num_steps, config.speed = voice, 5, 1.05
        config.extra["lang"] = "pt"
        t = time.time(); audio = tts.generate(text, config); t = time.time() - t
        return np.asarray(audio.samples, dtype="float32"), audio.sample_rate, t, t
    return say

def pocket_says():
    env = {**os.environ, "RAYON_NUM_THREADS": str(THREADS)}
    server = subprocess.Popen([one("pocket-tts-*/pocket-tts"), "serve", "--port", str(PORT), "--language", os.environ["LANGUAGE"], "--quantize"], env=env)
    def ask(method, path, body=None):
        link = http.client.HTTPConnection("localhost", PORT, timeout=60)
        link.request(method, path, body, {"Content-Type": "application/x-www-form-urlencoded"} if body else {})
        return link.getresponse()
    for _ in range(120):
        try:
            if ask("GET", "/health").status == 200: break
        except OSError: time.sleep(1)
    else: sys.exit("the server did not start")
    def say(voice, text):
        t = time.time()
        answer = ask("POST", "/tts", urllib.parse.urlencode({"text": text, "voice_url": voice}))
        if answer.status != 200: sys.exit(f"{voice}: {answer.status} {answer.read()[:300]}")
        head = answer.read(44); first = answer.read1(4096); early = time.time() - t
        sound = first + answer.read(); t = time.time() - t
        rate = int.from_bytes(head[24:28], "little")
        return np.frombuffer(sound[: len(sound) // 2 * 2], "<i2").astype("float32") / 32768, rate, early, t
    memory = lambda: next(int(line.split()[1]) // 1024 for line in open(f"/proc/{server.pid}/status") if line.startswith("VmHWM"))
    return say, memory

ears = sys.argv[4]
parts = {part: one(f"{part}*.onnx", ears) for part in ("encoder", "decoder", "joiner")}
hear = so.OfflineRecognizer.from_transducer(tokens=f"{ears}/tokens.txt", num_threads=THREADS, model_type="nemo_transducer", **parts)
say, memory = pocket_says() if kind == "pocket" else (super_says(), None)
os.makedirs("out", exist_ok=True)
for voice in POCKET if kind == "pocket" else range(10):
    say(voice, "Um, dois.")
    whole, wrong, total, took, lasted, starts = [], 0, 0, 0.0, 0.0, []
    for text in SAY:
        samples, rate, early, all_of_it = say(voice, text)
        took += all_of_it; lasted += len(samples) / rate; starts.append(early)
        whole += [samples, np.zeros(int(rate * 0.35))]
        stream = hear.create_stream(); stream.accept_waveform(rate, samples); hear.decode_stream(stream)
        a, b = plain(text), plain(stream.result.text); wrong += distance(a, b); total += len(a)
        if a != b: print(f"  heard from {voice}: {stream.result.text}")
    sf.write(f"out/{name}-{voice}.wav", np.concatenate(whole), rate, subtype="PCM_16")
    print(f"RESULT {name} {voice}: {wrong / total:.0%} not understood, starts in {sorted(starts)[len(starts) // 2] * 1000:.0f} ms (worst {max(starts) * 1000:.0f}), {lasted / took:.1f}x faster than speech, {lasted:.0f} s")
if memory: print(f"RESULT {name} memory {memory()} MB")
