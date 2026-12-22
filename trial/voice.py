"""Tries one open voice model, in Brazilian Portuguese, on an ordinary four-core machine."""
import glob, os, re, resource, statistics, sys, time, unicodedata
import numpy as np, sherpa_onnx as so, soundfile as sf

kind, folder, name = sys.argv[1:4]
one = lambda pattern, within=None: sorted(glob.glob(f"{within or folder}/{pattern}"))[0]
THREADS = 2

def loaded(started):
    print(f"load {time.time() - started:.1f} s, memory {resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024:.0f} MB")

SAY = [
    "Oi! Tudo bem?",
    "Achei três que chegam antes de sexta.",
    "O kit de ervas é o que mais combina com ela, e custa cento e quarenta e nove reais.",
    "Quer que eu coloque um lembrete para comprar hoje, às seis da tarde?",
    "Amanhã você tem dentista às 14h30 e a conta de luz, de R$ 214,90, vence na quinta.",
]

def speaker():
    model = dict(num_threads=THREADS, provider="cpu")
    if kind == "piper":
        model["vits"] = so.OfflineTtsVitsModelConfig(model=one("*.onnx"), tokens=f"{folder}/tokens.txt", data_dir=f"{folder}/espeak-ng-data")
    elif kind == "kokoro":
        model["kokoro"] = so.OfflineTtsKokoroModelConfig(model=one("model*.onnx"), voices=f"{folder}/voices.bin", tokens=f"{folder}/tokens.txt", data_dir=f"{folder}/espeak-ng-data", dict_dir=f"{folder}/dict", lexicon=f"{folder}/lexicon-us-en.txt,{folder}/lexicon-zh.txt", lang="pt-br")
    else:
        part = lambda p: one(f"{p}*.onnx")
        model["supertonic"] = so.OfflineTtsSupertonicModelConfig(duration_predictor=part("duration_predictor"), text_encoder=part("text_encoder"), vector_estimator=part("vector_estimator"), vocoder=part("vocoder"), tts_json=f"{folder}/tts.json", unicode_indexer=f"{folder}/unicode_indexer.bin", voice_style=f"{folder}/voice.bin")
    started = time.time()
    tts = so.OfflineTts(so.OfflineTtsConfig(model=so.OfflineTtsModelConfig(**model)))
    loaded(started)
    return tts

def speak():
    tts = speaker()
    # Kokoro keeps its Brazilian voices at 42 to 44, after those of the other languages.
    sids = {"piper": [0], "kokoro": [42, 43], "super": [0, 3, 6]}[kind]
    os.makedirs("out", exist_ok=True)
    for sid in sids:
        def make(text):
            if kind != "super":
                return tts.generate(text, sid=sid, speed=1.0)
            config = so.GenerationConfig()
            config.sid, config.num_steps, config.speed = sid, 5, 1.05
            config.extra["lang"] = "pt"
            return tts.generate(text, config)
        make("Um, dois.")
        whole, took, lasted, times = [], 0, 0, []
        for text in SAY:
            t = time.time(); audio = make(text); t = time.time() - t
            samples = np.asarray(audio.samples)
            took += t; lasted += len(samples) / audio.sample_rate; times.append(t)
            whole += [samples, np.zeros(int(audio.sample_rate * 0.35))]
        sf.write(f"out/{name}-{sid}.wav", np.concatenate(whole), audio.sample_rate, subtype="PCM_16")
        print(f"RESULT {name}-{sid}: short sentence {times[1] * 1000:.0f} ms, longest {max(times) * 1000:.0f} ms, {lasted / took:.1f}x faster than speech")

def plain(text):
    text = re.sub(r"<[^>]*>", "", text.lower())
    text = "".join(c if c.isalnum() else " " for c in unicodedata.normalize("NFC", text))
    return text.split()

def distance(a, b):
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        last, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            last, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, last + (x != y))
    return row[-1]

def listen():
    clips = [line.split("\t") for line in open("fleurs/dev.tsv", encoding="utf-8")]
    seen, chosen = set(), []
    for clip in clips:
        if clip[0] not in seen and os.path.exists(f"fleurs/dev/{clip[1]}"):
            seen.add(clip[0]); chosen.append(clip)
    chosen = chosen[:40]
    parts = dict(tokens=f"{folder}/tokens.txt", encoder=one("encoder*.onnx"), decoder=one("decoder*.onnx"), joiner=one("joiner*.onnx"), num_threads=THREADS)
    started = time.time()
    live = kind == "live"
    model = so.OnlineRecognizer.from_transducer(**parts) if live else so.OfflineRecognizer.from_transducer(**parts, model_type="nemo_transducer")
    loaded(started)
    wrong = total = 0; spent = lasted = 0.0; steps, ends = [], []
    for clip in chosen:
        samples, rate = sf.read(f"fleurs/dev/{clip[1]}", dtype="float32")
        lasted += len(samples) / rate
        stream = model.create_stream()
        if live:
            stream.set_option("language", "pt-BR")
            size = rate // 10
            for at in range(0, len(samples), size):
                t = time.time(); stream.accept_waveform(rate, samples[at:at + size])
                worked = False
                while model.is_ready(stream): model.decode_stream(stream); worked = True
                t = time.time() - t; spent += t
                if worked: steps.append(t)
            t = time.time()
            stream.accept_waveform(rate, np.zeros(int(rate * 0.6), dtype="float32")); stream.input_finished()
            while model.is_ready(stream): model.decode_stream(stream)
            said = model.get_result(stream)
        else:
            t = time.time(); stream.accept_waveform(rate, samples); model.decode_stream(stream); said = stream.result.text
        t = time.time() - t; spent += t; ends.append(t)
        a, b = plain(clip[3]), plain(said)
        wrong += distance(a, b); total += len(a)
        if len(ends) <= 3: print("  said:", clip[2], "\n heard:", said)
    p95 = lambda v: sorted(v)[int(len(v) * 0.95)] * 1000 if v else 0
    print(f"RESULT {name}: {wrong / total:.1%} of the words wrong in {len(chosen)} clips, {lasted / spent:.1f}x faster than speech, step p95 {p95(steps):.0f} ms, from the end of the speech to the text median {statistics.median(ends) * 1000:.0f} ms, p95 {p95(ends):.0f} ms")

if __name__ == "__main__":
    listen() if kind in ("live", "whole") else speak()
    print(f"memory at the end {resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024:.0f} MB")
