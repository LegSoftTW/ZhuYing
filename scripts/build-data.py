#!/usr/bin/env python3
"""Builds ZhuYing's lexicon and English word list.

Chinese: reads McBopomofo's raw data files (MIT) as plain data and scores them
the same way McBopomofo's own compiler does (phrase.occ -> log10 frequency,
heterophone readings demoted).
English: top words from wordfreq with their Zipf frequency.

Usage: build-data.py <McBopomofo/Source/Data> <output dir>
"""

import math
import re
import sys
import unicodedata
from pathlib import Path

UNK_LOG_FREQ = -99.0
H_DEFLT_FREQ = -6.8
LN2 = 0.69314718055994
FSCALE = 2.7
BOPOMOFO = re.compile(r"^[ㄅ-ㄩˊˇˋ˙]+$")


def rows(path):
    with open(path, encoding="utf-8") as f:
        for line in f:
            if not line.strip() or line.startswith("#"):
                continue
            yield line.rstrip("\n").split()


def phrase_freqs(data):
    occ = {k: int(v) for k, v in rows(data / "phrase.occ")}
    for k, v in (r[:2] for r in rows(data / "exclusion.txt")):
        if k in v and k in occ and v in occ:
            occ[k] -= occ[v]
    norm = sum(FSCALE ** (len(k) - 1) * c for k, c in occ.items())
    return {
        k: math.log10(FSCALE ** (len(k) - 1) * (c if c >= 1 else 0.5) / norm)
        for k, c in occ.items()
    }


def heterophony(data, n):
    return {r[0]: r[1] for r in rows(data / f"heterophony{n}.list")}


def build_chinese(data, out):
    phon = [heterophony(data, n) for n in (1, 2, 3)]
    chars, readings = {}, {}
    for r in rows(data / "BPMFBase.txt"):
        ch, reading = r[0], r[1]
        if BOPOMOFO.match(ch):
            continue
        chars.setdefault(ch, []).append(reading)
        readings.setdefault(ch, []).append(reading)
    for r in rows(data / "BPMFMappings.txt"):
        readings.setdefault(r[0], []).append("-".join(r[1:]))

    scores = {ch: UNK_LOG_FREQ for ch in chars}
    scores.update(phrase_freqs(data))

    entries = []
    for phrase, score in scores.items():
        for reading in dict.fromkeys(readings.get(phrase, [])):
            s = score
            if len(phrase) <= 3 and phrase in phon[0] and phon[0][phrase] != reading:
                s = H_DEFLT_FREQ
                for i in (1, 2):
                    if phrase not in phon[i]:
                        break
                    if phon[i][phrase] == reading:
                        s = max(score - LN2 * i, H_DEFLT_FREQ)
                        break
            entries.append((reading, phrase, s))

    entries.sort(key=lambda e: (e[0], -e[2]))
    seen, count = set(), 0
    with open(out / "lexicon.txt", "w", encoding="utf-8") as f:
        for reading, phrase, s in entries:
            # Compatibility ideographs (e.g. U+FA0C) duplicate an ordinary character with the same reading.
            key = (reading, unicodedata.normalize("NFC", phrase))
            if key in seen:
                continue
            seen.add(key)
            f.write(f"{reading} {phrase} {s:.4f}\n")
            count += 1
    print(f"lexicon: {count} entries")


ENGLISH_HEADER = """\
# English word frequencies (Zipf scale), derived from wordfreq by Robyn Speer:
# https://github.com/rspeer/wordfreq
# This file is licensed under CC BY-SA 4.0: https://creativecommons.org/licenses/by-sa/4.0/
# wordfreq includes data from Google Books Ngrams (http://books.google.com/ngrams),
# the Leeds Internet Corpus, Wikipedia, ParaCrawl, OPUS OpenSubtitles 2018
# (http://www.opensubtitles.org/), the SUBTLEX word lists by Marc Brysbaert et al.
# (freely available data: http://crr.ugent.be/programs-data/subtitle-frequencies),
# and Twitter.
"""


def build_english(out, limit=80000):
    from wordfreq import top_n_list, zipf_frequency

    word = re.compile(r"^[a-z]+(?:['-][a-z]+)*$")
    n = 0
    with open(out / "english.txt", "w", encoding="utf-8") as f:
        f.write(ENGLISH_HEADER)
        for w in top_n_list("en", limit * 2):
            if not word.match(w):
                continue
            f.write(f"{w} {zipf_frequency(w, 'en'):.2f}\n")
            n += 1
            if n >= limit:
                break
    print(f"english: {n} words")


if __name__ == "__main__":
    data, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    build_chinese(data, out)
    build_english(out)
