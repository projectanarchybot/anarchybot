"""Of an experiment alone, taken out after it: what small models add to the look by words.

`weigh.py fetch` brings the models. `weigh.py score DUMP...` adds what each finds to what the
words found in each dump, choosing its thresholds on the first half and reporting both.
`weigh.py cost NAME THREADS` says the disk, the memory and the time of one, in a process of its
own.
"""

import itertools
import json
import os
import subprocess
import sys
import time

import numpy as np

SETS = ["crates/engine-lab/recall/pt.txt", "crates/engine-lab/recall/en.txt"]
FOLDER = os.environ.get("MODELS", os.path.expanduser("~/models"))
# What goes with a message: at most this many notes and pages, in this many bytes.
MOST = 4
ROOM = 800
NOTE = 300
PAGE = 200

MODELS = {
    "e5-small-int8": {
        "repo": "Xenova/multilingual-e5-small",
        "rev": "761b726dd34fb83930e26aab4e9ac3899aa1fa78",
        "files": ["onnx/model_quantized.onnx"],
        "tokenizer": "tokenizer.json",
        "prefix": ("query: ", "passage: "),
        "pool": "mean",
    },
    "minilm-l12-int8": {
        "repo": "sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2",
        "rev": "e8f8c211226b894fcb81acc59f3b34ba3efd5f42",
        "files": ["onnx/model_quint8_avx2.onnx"],
        "tokenizer": "tokenizer.json",
        "prefix": ("", ""),
        "pool": "mean",
    },
    "static-int8": {
        "repo": "sentence-transformers/static-similarity-mrl-multilingual-v1",
        "rev": "b68f4122911bcffcd6e1f695f2d99cd6788972d8",
        "files": ["onnx/model_int8.onnx"],
        "tokenizer": "0_StaticEmbedding/tokenizer.json",
        "prefix": ("", ""),
        "pool": "static",
    },
    # Far over the room on disk: only to tell whether the size or the way is what falls short.
    "bge-m3-reference": {
        "repo": "BAAI/bge-m3",
        "rev": "5617a9f61b028005a4858fdac845db406aefb181",
        "files": ["onnx/model.onnx", "onnx/model.onnx_data"],
        "tokenizer": "tokenizer.json",
        "prefix": ("", ""),
        "pool": "first",
    },
}


def path(name, file):
    return os.path.join(FOLDER, name, os.path.basename(file))


def fetch():
    for name, model in MODELS.items():
        os.makedirs(os.path.join(FOLDER, name), exist_ok=True)
        for file in model["files"] + [model["tokenizer"]]:
            url = f"https://huggingface.co/{model['repo']}/resolve/{model['rev']}/{file}"
            subprocess.run(["curl", "-sSfL", "-o", path(name, file), url], check=True)
            print(name, os.path.basename(file), os.path.getsize(path(name, file)), "bytes")


class Embedder:
    def __init__(self, name, threads=0):
        import onnxruntime
        from tokenizers import Tokenizer

        self.model = MODELS[name]
        self.tokenizer = Tokenizer.from_file(path(name, self.model["tokenizer"]))
        self.tokenizer.no_padding()
        self.tokenizer.enable_truncation(512)
        self.after_tokenizer = resident()["VmRSS"]
        options = onnxruntime.SessionOptions()
        options.intra_op_num_threads = threads
        # The least memory it can be run with.
        options.enable_cpu_mem_arena = False
        options.enable_mem_pattern = False
        self.session = onnxruntime.InferenceSession(
            path(name, self.model["files"][0]), options, providers=["CPUExecutionProvider"]
        )
        self.inputs = [one.name for one in self.session.get_inputs()]

    def one(self, text, as_query):
        static = self.model["pool"] == "static"
        text = self.model["prefix"][0 if as_query else 1] + text
        ids = self.tokenizer.encode(text, add_special_tokens=not static).ids or [0]
        ids = np.array(ids, dtype=np.int64)
        feed = {}
        for name in self.inputs:
            if name == "input_ids":
                feed[name] = ids if "offsets" in self.inputs else ids[None]
            elif name == "offsets":
                feed[name] = np.array([0], dtype=np.int64)
            elif name == "attention_mask":
                feed[name] = np.ones((1, len(ids)), dtype=np.int64)
            else:
                feed[name] = np.zeros((1, len(ids)), dtype=np.int64)
        out = self.session.run(None, feed)[0]
        if out.ndim == 3:
            out = out[0, 0] if self.model["pool"] == "first" else out[0].mean(axis=0)
        else:
            out = out.reshape(-1) if out.shape[0] == 1 else out.mean(axis=0)
        return out / max(float(np.linalg.norm(out)), 1e-9)


def read(file):
    """The things kept of one person: kind, key, what is embedded, and the line that is told."""
    things, section = [], ""
    for line in open(file, encoding="utf-8"):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("== "):
            section = line[3:]
            continue
        parts = line.split(" | ")
        if section == "notes":
            things.append(("note", parts[0], parts[1], parts[1][:NOTE]))
        elif section == "pages":
            told = f'Page "{parts[1]}": {parts[2][:PAGE]}'
            things.append(("page", parts[0], f"{parts[1]}. {parts[2]}", told))
        elif section == "skills":
            things.append(("skill", parts[0], f"{parts[1]}: {parts[2]}", parts[1]))
    return things


def words_of(text):
    return len(text.split())


def score(cases, choose):
    """What `Score` of the measure says, of the keys `choose` gives for each case."""
    total = dict(wanted=0, three=0, anywhere=0, with_right=0, wrong=0, messages=0, nothing=0, noisy=0)
    for case in cases:
        with_message, in_all = choose(case)
        expected = case["expected"]
        total["messages"] += 1
        total["wanted"] += len(expected)
        total["three"] += sum(key in in_all[:3] for key in expected)
        total["anywhere"] += sum(key in in_all for key in expected)
        total["with_right"] += sum(key in with_message for key in expected)
        wrong = sum(key not in expected for key in with_message)
        total["wrong"] += wrong
        if not expected:
            total["nothing"] += 1
            total["noisy"] += wrong > 0
    return total


def said(total):
    share = lambda part: 100 * part / max(total["wanted"], 1)
    return (
        f"right in all {share(total['anywhere']):.1f}% (among 3 {share(total['three']):.1f}%), "
        f"with the message {share(total['with_right']):.1f}% of {total['wanted']}; "
        f"wrong {total['wrong'] / max(total['messages'], 1):.2f} a message; "
        f"{total['noisy']} of {total['nothing']} with nothing brought something"
    )


def fused(case, floor, margin, most_added, dropped, skill_floor):
    """The words' keys and what the model adds: the best memories not there yet."""
    sims, kinds, lines = case["sims"], case["kinds"], case["lines"]
    memories, skills = case["memories"], case["skills"]
    kept = lambda keys: [key for key in keys if kinds.get(key) == "skill" or sims.get(key, 1) >= dropped]
    best = sims[memories[0]] if memories else 0

    def added(there):
        adds, count = [], sum(kinds.get(key) != "skill" for key in there)
        room = ROOM - sum(len(lines[key].encode()) for key in there if kinds.get(key) in ("note", "page"))
        for key in memories:
            if len(adds) == most_added or count == MOST or sims[key] < floor or sims[key] < best - margin:
                break
            if key in there:
                continue
            size = len(lines[key].encode())
            if size > room:
                break
            adds.append(key)
            room -= size
            count += 1
        if skills and not any(kinds.get(key) == "skill" for key in there):
            if sims[skills[0]] >= skill_floor:
                adds.append(skills[0])
        return adds

    with_message = kept(case["with"])
    with_message += added(with_message)
    told = kept(case["told"])
    told += added(told)
    return with_message, told + [key for key in case["briefed"] if key not in told]


def words_alone(case):
    told = case["told"]
    return case["with"], told + [key for key in case["briefed"] if key not in told]


def near_of(cases, sets, name):
    """How near each thing of its person each message is, by the model: the same for every dump."""
    embedder = Embedder(name)
    started = time.time()
    kept = [{key: embedder.one(text, False) for _, key, text, _ in things} for things in sets]
    print(f"{name}: {sum(map(len, kept))} things embedded in {time.time() - started:.1f} s")
    found = []
    for case in cases:
        text = case["text"]
        if case["before"] and words_of(text) <= 4:
            text = f"{case['before']} {text}"
        query = embedder.one(text, True)
        found.append({key: float(query @ vector) for key, vector in kept[case["set"]].items()})
    return found


def weigh(name, cases, sets, near, standing):
    """With `standing`, how near is told by how far above the others of the message it is."""
    for case, sims in zip(cases, near):
        things = sets[case["set"]]
        if standing:
            values = np.array(list(sims.values()))
            mean, spread = values.mean(), max(values.std(), 1e-9)
            sims = {key: float((value - mean) / spread) for key, value in sims.items()}
        kinds = {key: kind for kind, key, _, _ in things}
        nearest = sorted(sims, key=lambda key: -sims[key])
        case["sims"], case["kinds"] = sims, kinds
        case["lines"] = {key: told for _, key, _, told in things}
        case["memories"] = [key for key in nearest if kinds[key] != "skill"]
        case["skills"] = [key for key in nearest if kinds[key] == "skill"]

    seen = [case for case in cases if not case["apart"]]
    apart = [case for case in cases if case["apart"]]
    # The ceiling: how many of the right ones are among the nearest, with nothing held back.
    if not standing:
        for among in (3, 5, 10):
            for half, those in (("first half", seen), ("half kept apart", apart)):
                wanted = found = 0
                for case in those:
                    nearest = sorted(case["sims"], key=lambda key: -case["sims"][key])[:among]
                    wanted += len(case["expected"])
                    found += sum(key in nearest for key in case["expected"])
                print(f"{name}: the model alone, {half}: {100 * found / wanted:.1f}% of the right among its {among} nearest")

    every = np.array(sorted(sim for case in seen for sim in case["sims"].values()))
    margins = (0.2, 0.5, 1.0, 100.0) if standing else (0.02, 0.05, 0.1, 100.0)
    # Thresholds among the nearest of everything, where a choice changes something.
    floors = sorted({float(np.quantile(every, q)) for q in np.linspace(0.93, 0.999, 18)}) + [1e9]
    drops = [-1e9] + [float(np.quantile(every, q)) for q in (0.5, 0.7, 0.8, 0.9)]
    skill_floors = [float(np.quantile(every, q)) for q in (0.98, 0.995, 0.999)] + [1e9]
    base = score(seen, words_alone)
    bounds = {
        "no more wrong than today": base["wrong"],
        "wrong up to 1.00 a message": base["messages"],
    }
    best = {label: (None, None) for label in bounds}
    for params in itertools.product(floors, margins, (1, 2, 3), drops, skill_floors):
        total = score(seen, lambda case: fused(case, *params))
        for label, most_wrong in bounds.items():
            value = (total["anywhere"] + total["with_right"], -total["wrong"])
            if total["wrong"] <= most_wrong and (best[label][0] is None or value > best[label][0]):
                best[label] = (value, params)
    how = f"{name} by standing" if standing else name
    for label, (_, params) in best.items():
        if params is None:
            print(f"{how}, {label}: no thresholds hold it")
            continue
        print(f"{how}, {label}: floor {params[0]:.3f} margin {params[1]} adds {params[2]} drops {params[3]:.3f} skill {params[4]:.3f}")
        for half, those in (("first half", seen), ("half kept apart", apart)):
            print(f"{how}, {label}, {half}: {said(score(those, lambda case: fused(case, *params)))}")


def resident():
    with open("/proc/self/status") as status:
        found = dict(line.split(":", 1) for line in status)
    return {key: int(found[key].split()[0]) / 1024 for key in ("VmRSS", "VmHWM")}


def percentiles(took):
    took = np.array(took) * 1000
    return f"p50 {np.percentile(took, 50):.2f} ms, p99 {np.percentile(took, 99):.2f} ms"


def cost(name, threads):
    import onnxruntime
    import tokenizers

    model = MODELS[name]
    said_ones = [line.split(" | ")[1] for file in SETS for line in open(file, encoding="utf-8").read().split("== messages", 1)[1].splitlines() if " | " in line]
    kept = [text for file in SETS for kind, _, text, _ in read(file) if kind == "note"]
    before = resident()["VmRSS"]
    started = time.perf_counter()
    embedder = Embedder(name, threads)
    loaded = resident()["VmRSS"]
    embedder.one(said_ones[0], True)
    if threads == 1:
        disk = sum(os.path.getsize(path(name, file)) for file in model["files"] + [model["tokenizer"]])
        print(f"{name}: {disk} bytes on disk ({disk / 1e6:.1f} MB), onnxruntime {onnxruntime.__version__}, tokenizers {tokenizers.__version__}")
    print(f"{name}: ready in {time.perf_counter() - started:.2f} s with {threads} threads")
    took = []
    for text in said_ones:
        started = time.perf_counter()
        embedder.one(text, True)
        took.append(time.perf_counter() - started)
    print(f"{name}: a message, {threads} threads: {percentiles(took)}")
    if threads != 1:
        return
    now = resident()
    print(
        f"{name}: memory over the {before:.0f} MB of the script: tokenizer {embedder.after_tokenizer - before:.0f} MB, "
        f"with the model {loaded - before:.0f} MB, after {len(said_ones)} messages {now['VmRSS'] - before:.0f} MB, at most {now['VmHWM'] - before:.0f} MB"
    )
    took = []
    vectors = []
    for at in range(500):
        text = f"{kept[at % len(kept)]} ({at})"
        started = time.perf_counter()
        vectors.append(embedder.one(text, False))
        took.append(time.perf_counter() - started)
    print(f"{name}: a note: {percentiles(took)}; 10,000 notes in about {np.mean(took) * 10_000:.0f} s")
    matrix = np.resize(np.stack(vectors).astype(np.float32), (10_000, len(vectors[0])))
    took = []
    for query in vectors[:300]:
        started = time.perf_counter()
        near = matrix @ query.astype(np.float32)
        np.argpartition(near, -4)[-4:]
        took.append(time.perf_counter() - started)
    print(f"{name}: the nearest of 10,000 notes of {len(vectors[0])} numbers: {percentiles(took)}; kept {matrix.nbytes / 1e6:.0f} MB as f32")


def main():
    what = sys.argv[1]
    if what == "fetch":
        fetch()
    elif what == "cost":
        cost(sys.argv[2], int(sys.argv[3]))
    else:
        dumps = {}
        for file in sys.argv[2:]:
            dumps[os.path.basename(file)] = [json.loads(line) for line in open(file, encoding="utf-8")]
        sets = [read(file) for file in SETS]
        for dump, cases in dumps.items():
            for half, apart in (("first half", False), ("half kept apart", True)):
                those = [case for case in cases if case["apart"] == apart]
                print(f"{dump}: words alone, {half}: {said(score(those, words_alone))}")
        for name in MODELS:
            near = None
            for dump, cases in dumps.items():
                print(f"{name}: over the words of {dump}")
                near = near or near_of(cases, sets, name)
                for standing in (False, True):
                    weigh(name, cases, sets, near, standing)
            for threads in (1, 4):
                subprocess.run([sys.executable, __file__, "cost", name, str(threads)], check=True)


main()
