#!/usr/bin/env python3
"""Adds context to ZhuYing's lexicon, using openly licensed Taiwanese text.

- Merges data/extra-words.txt into the lexicon and re-estimates word frequencies.
- Writes bigrams.txt: which words tend to follow which, relative to how common they are on their own.

Usage: build-context.py <base lexicon.txt> <extra-words.txt> <corpus dir> <output dir>
The corpus is downloaded into <corpus dir> on first use (about 300 MB).
"""

import bz2
import csv
import io
import json
import math
import re
import sys
import urllib.request
from collections import Counter
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

HF = "https://huggingface.co/datasets"
WEB = [2, 4, 6, 8, 10, 12, 14, 16, 20, 24, 28, 32, 36, 37, 38]
COUNCILS = ["tao", "khh", "tnn", "hsz"]
VOICE = [
    "train-00000-of-00001", "test-00000-of-00001", "validation-00000-of-00001",
    "validated-00000-of-00005", "validated-00002-of-00005", "validated-00004-of-00005",
]
# Short everyday sentences are scarce; count them several times.
WEIGHTS = {"voice.txt": 4, "tatoeba.bz2": 4}

MAX_WORD = 6
NUMBER = "#"
UNKNOWN = -9.0
# Share of the corpus frequency; the rest comes from McBopomofo.
CORPUS_SHARE = 0.9
# New words are often too recent for the corpus.
MIN_NEW_WORD = -5.6
# Characters whose reading only occurs inside words (the second syllable of 爺爺).
RARE_READING = -6.0
DISCOUNT = 0.7
MIN_PAIR = 4
PAIRS = 400_000

RUN = re.compile(r"[\u4e00-\u9fff0-9]+(?:\.[0-9]+)?")
TOKEN = re.compile(r"[0-9]+(?:\.[0-9]+)?|[\u4e00-\u9fff]+")

lexicon = {}


def download(corpus):
    files = {f"web-{i:04}.zst": f"{HF}/agentlans/traditional-chinese/resolve/main/taiwan-style-quality/{i:04}.jsonl.zst" for i in WEB}
    files |= {f"council-{c}.parquet": f"{HF}/openfun/tw-cc-data/resolve/main/meet_transcript/{c}.parquet" for c in COUNCILS}
    files["legislature.csv"] = f"{HF}/aigrant/taiwan-legislator-transcript/resolve/main/csv/11-1.csv"
    files["tatoeba.bz2"] = "https://downloads.tatoeba.org/exports/per_language/cmn/cmn_sentences.tsv.bz2"

    def fetch(item):
        path = corpus / item[0]
        if not path.exists():
            part = path.with_suffix(".part")
            urllib.request.urlretrieve(item[1], part)
            part.rename(path)

    with ThreadPoolExecutor(8) as pool:
        list(pool.map(fetch, files.items()))
    voice = corpus / "voice.txt"
    if not voice.exists():
        import duckdb

        # Only the sentence column is read, not the audio.
        urls = [f"{HF}/OpenFormosa/common_voice_25_zh-TW/resolve/main/data/{f}.parquet" for f in VOICE]
        found = duckdb.sql(f"INSTALL httpfs; LOAD httpfs; SELECT DISTINCT sentence FROM read_parquet({urls!r})").fetchall()
        voice.write_text("\n".join(sorted(s.strip() for (s,) in found if s)), encoding="utf-8")
    return [corpus / name for name in [*files, "voice.txt"]]


def texts(path):
    if path.suffix == ".zst":
        import zstandard

        with open(path, "rb") as f:
            for line in io.TextIOWrapper(zstandard.ZstdDecompressor().stream_reader(f), encoding="utf-8"):
                yield json.loads(line)["text"]
    elif path.suffix == ".parquet":
        import duckdb

        for (text,) in duckdb.sql(f"SELECT \"發言內容\" FROM read_parquet('{path}') WHERE \"發言內容\" IS NOT NULL").fetchall():
            yield text
    elif path.suffix == ".csv":
        csv.field_size_limit(10**9)
        with open(path, encoding="utf-8") as f:
            for row in csv.DictReader(f):
                # Drop speaker names and stage directions.
                yield re.sub(r"（[^）]*）|^[^：]{2,8}：", "", row["transcript"], flags=re.M)
    elif path.suffix == ".bz2":
        import opencc

        convert = opencc.OpenCC("s2twp").convert
        with bz2.open(path, "rt", encoding="utf-8") as f:
            for line in f:
                yield convert(line.split("\t")[2])
    else:
        yield from path.read_text(encoding="utf-8").splitlines()


def load_lexicon(scores):
    """Runs once in every worker process."""
    lexicon.update(scores)


def segment(text):
    """Most probable split into words, by word frequency alone."""
    n = len(text)
    best, back = [0.0] + [-math.inf] * n, [0] * (n + 1)
    for i in range(n):
        for j in range(i + 1, min(n, i + MAX_WORD) + 1):
            score = lexicon.get(text[i:j])
            if score is None:
                if j > i + 1:
                    continue
                score = UNKNOWN
            if best[i] + score > best[j]:
                best[j], back[j] = best[i] + score, i
    words, j = [], n
    while j:
        words.append(text[back[j]:j])
        j = back[j]
    return words[::-1]


def count(path):
    words, pairs = Counter(), Counter()
    for text in texts(path):
        # Both spellings are in use; people mostly type the simpler one.
        for run in RUN.findall(text.replace("臺", "台").replace("裏", "裡").replace("着", "著")):
            tokens = []
            for token in TOKEN.findall(run):
                tokens += [NUMBER] if token[0].isdigit() else segment(token)
            words.update(tokens)
            pairs.update(zip(tokens, tokens[1:]))
    # Rare pairs of a single file cannot matter; dropping them keeps memory in check.
    return words, Counter({pair: n for pair, n in pairs.items() if n > 1})


def read_lexicon(path):
    entries = []
    for line in path.read_text(encoding="utf-8").splitlines():
        reading, word, score = line.split(" ")
        entries.append((reading, word, float(score)))
    return entries


def extra_words(path, entries):
    """(reading, word) of every extra word that the lexicon lacks."""
    known = {word for _, word, _ in entries}
    top = {}
    for reading, word, score in entries:
        if score > top.get(word, (-math.inf, ""))[0]:
            top[word] = (score, reading)
    usage = {}
    for word, (_, reading) in top.items():
        for char, syllable in zip(word, reading.split("-")):
            usage.setdefault(char, Counter())[syllable] += len(word) > 1
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("#"):
            continue
        for item in line.split():
            word, _, readings = item.partition("=")
            if word in known:
                continue
            if readings:
                for reading in readings.split("/"):
                    yield reading, word
                continue
            syllables = [usage[c].most_common(1)[0][0] for c in word]
            yield "-".join(syllables), word
            # People type 一 and 不 with either their base tone or the spoken one.
            changed = [spoken_tone(word, syllables, i) for i in range(len(word))]
            if changed != syllables:
                yield "-".join(changed), word


def spoken_tone(word, syllables, i):
    falling = i + 1 < len(word) and syllables[i + 1].endswith("ˋ")
    if word[i] == "不":
        return "ㄅㄨˊ" if falling else "ㄅㄨˋ"
    if word[i] == "一" and i + 1 < len(word):
        return "ㄧˊ" if falling else "ㄧˋ"
    return syllables[i]


def main():
    base, extra, corpus, out = map(Path, sys.argv[1:])
    corpus.mkdir(parents=True, exist_ok=True)
    files = download(corpus)

    entries = read_lexicon(base)
    added = list(dict.fromkeys(extra_words(extra, entries)))
    entries += [(reading, word, MIN_NEW_WORD) for reading, word in added]
    top = {}
    for _, word, score in entries:
        top[word] = max(score, top.get(word, -math.inf))

    words, pairs = Counter(), Counter()
    known = {word: score for word, score in top.items() if score > -50}
    with ProcessPoolExecutor(8, initializer=load_lexicon, initargs=(known,)) as pool:
        for path, (w, p) in zip(files, pool.map(count, files)):
            for total, part in ((words, w), (pairs, p)):
                for key, n in part.items():
                    total[key] += n * WEIGHTS.get(path.name, 1)
    total = sum(n for word, n in words.items() if word != NUMBER)

    # Word frequencies. A word's less common readings keep their distance from the main one.
    new = {word for _, word in added}
    probability = {}
    scored = []
    for reading, word, score in entries:
        if score > -50:
            mixed = CORPUS_SHARE * words[word] / total + (1 - CORPUS_SHARE) * 10 ** top[word]
            mixed = max(math.log10(mixed), MIN_NEW_WORD if word in new else -math.inf)
            probability[word] = 10**mixed
            score = mixed + score - top[word]
        scored.append((reading, word, round(score, 2)))
    singles = {reading for reading, _, _ in entries if "-" not in reading}
    for reading, word, score in entries:
        if score > -50:
            scored += [(s, c, RARE_READING) for s, c in zip(reading.split("-"), word) if s not in singles]
    scored = list(dict.fromkeys(scored))
    probability[NUMBER] = words[NUMBER] / total
    scored.sort(key=lambda e: (e[0], -e[2]))
    with open(out / "lexicon.txt", "w", encoding="utf-8") as f:
        f.writelines(f"{reading} {word} {score:.4f}\n" for reading, word, score in scored)

    # How much more likely a word is right after another one (log10), with absolute discounting.
    kinds = Counter(a for (a, _), n in pairs.items() if n >= MIN_PAIR)
    gains = []
    for (a, b), n in pairs.items():
        if n < MIN_PAIR or b not in probability or a not in probability:
            continue
        backoff = DISCOUNT * kinds[a] / words[a]
        gain = math.log10((n - DISCOUNT) / words[a] / probability[b] + backoff)
        if gain >= 0.05:
            gains.append((n * gain, a, b, gain))
    gains.sort(key=lambda g: (-g[0], g[1], g[2]))
    followers = {}
    for _, a, b, gain in gains[:PAIRS]:
        followers.setdefault(a, []).append((b, gain))
    with open(out / "bigrams.txt", "w", encoding="utf-8") as f:
        f.write("// 前一個詞，後面接著各個可能的下一個詞與加分（log10 × 100）；# 代表數字。由 scripts/build-context.py 產生\n")
        for a in sorted(followers):
            f.write(" ".join([a, *(f"{b}:{round(gain * 100)}" for b, gain in sorted(followers[a]))]) + "\n")
    print(f"lexicon: {len(scored)} entries ({len(added)} added), {min(len(gains), PAIRS)} of {len(gains)} pairs")


if __name__ == "__main__":
    main()
