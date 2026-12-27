# 第三方授權

注英的程式碼採 [MIT 授權](LICENSE)。安裝檔與原始碼內含以下第三方元件與資料，各自依原授權散布。

## McBopomofo 小麥注音詞庫

- 檔案：`data/lexicon.txt`
- 來源：[openvanilla/McBopomofo](https://github.com/openvanilla/McBopomofo) 的 `Source/Data`（commit `77dd797`），由 `scripts/build-data.py` 依小麥注音相同的方式換算詞頻，再由 `scripts/build-context.py` 依下列語料調整
- 授權：MIT，全文見 [`LICENSE-McBopomofo.txt`](data/LICENSE-McBopomofo.txt)

## 台灣中文語料

- 檔案：`data/lexicon.txt` 的詞頻、`data/bigrams.txt` 的前後詞搭配。只含統計出來的數字，不含原文
- 由 `scripts/build-context.py` 統計自：
  - [agentlans/traditional-chinese](https://huggingface.co/datasets/agentlans/traditional-chinese)（ODC-By 1.0）
  - [openfun/tw-cc-data](https://huggingface.co/datasets/openfun/tw-cc-data) 的議會逐字稿（CC BY 4.0）
  - [aigrant/taiwan-legislator-transcript](https://huggingface.co/datasets/aigrant/taiwan-legislator-transcript) 的立法院逐字稿（Apache 2.0）
  - [Common Voice](https://commonvoice.mozilla.org) 台灣華語的句子（CC0）
  - [Tatoeba](https://tatoeba.org) 的中文句子（CC BY 2.0 FR）

## wordfreq 英文字頻

- 檔案：`data/english.txt`
- 來源：[wordfreq](https://github.com/rspeer/wordfreq)，作者 Robyn Speer。取前 80,000 個英文字的 Zipf 頻率
- 授權：[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/)。這個檔案是 wordfreq 資料的改作，同樣以 CC BY-SA 4.0 授權，檔頭附有出處與授權聲明
- wordfreq 的資料包含：[Google Books Ngrams](http://books.google.com/ngrams)、Leeds Internet Corpus、Wikipedia、ParaCrawl、OPUS OpenSubtitles 2018（[OpenSubtitles.org](http://www.opensubtitles.org/)）、Marc Brysbaert 等人的 [SUBTLEX 字表](http://crr.ugent.be/programs-data/subtitle-frequencies)（免費公開資料），以及 Twitter

## Sparkle

- 用途：自動更新，安裝檔內含 `Sparkle.framework`
- 來源：[sparkle-project/Sparkle](https://github.com/sparkle-project/Sparkle) 2.11.0
- 授權：MIT 及其他相容授權，全文見 [`LICENSE-Sparkle.txt`](mac/Resources/LICENSE-Sparkle.txt)（安裝檔內也附上）
