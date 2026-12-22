"""Says ordinary sentences with every voice and lets another model write down what it hears."""
import os, sys, time
import numpy as np, sherpa_onnx as so, soundfile as sf
from voice import THREADS, distance, kind, one, plain, speaker

SAY = [
    "Oi! Tudo bem?",
    "Achei três que chegam antes de sexta.",
    "O café acaba na quarta, e o fornecedor subiu nove por cento.",
    "Quer que eu coloque um lembrete para comprar hoje, às seis da tarde?",
    "Não consegui abrir a página da prefeitura. Tento de novo amanhã cedo?",
    "Amanhã você tem dentista às 14h30 e a conta de luz, de R$ 214,90, vence na quinta.",
]
ears = sys.argv[3]
parts = {part: one(f"{part}*.onnx", ears) for part in ("encoder", "decoder", "joiner")}
hear = so.OfflineRecognizer.from_transducer(tokens=f"{ears}/tokens.txt", num_threads=THREADS, model_type="nemo_transducer", **parts)
tts = speaker()
os.makedirs("out", exist_ok=True)
for sid in range(10) if kind == "super" else (42, 43, 44):
    whole, wrong, total, took, lasted = [], 0, 0, 0.0, 0.0
    for at, text in enumerate(SAY):
        t = time.time()
        if kind == "super":
            config = so.GenerationConfig()
            config.sid, config.num_steps, config.speed = sid, 5, 1.05
            config.extra["lang"] = "pt"
            audio = tts.generate(text, config)
        else:
            audio = tts.generate(text, sid=sid, speed=1.0)
        took += time.time() - t
        samples = np.asarray(audio.samples, dtype="float32"); lasted += len(samples) / audio.sample_rate
        whole += [samples, np.zeros(int(audio.sample_rate * 0.35))]
        stream = hear.create_stream(); stream.accept_waveform(audio.sample_rate, samples); hear.decode_stream(stream)
        if at < len(SAY) - 1:
            a, b = plain(text), plain(stream.result.text); wrong += distance(a, b); total += len(a)
        if at in (2, len(SAY) - 1): print(f"  heard from {sid}: {stream.result.text}")
    sf.write(f"out/{sys.argv[1]}-{sid}.wav", np.concatenate(whole), audio.sample_rate, subtype="PCM_16")
    print(f"RESULT voice {sid}: {wrong / total:.0%} of the words not understood, {lasted / took:.1f}x faster than speech, {lasted:.0f} s")
