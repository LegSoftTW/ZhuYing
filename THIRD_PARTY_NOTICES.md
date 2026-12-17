# 第三方授權

注英的程式碼採 [MIT 授權](LICENSE)。安裝檔與原始碼內含以下第三方元件與資料，各自依原授權散布。

## McBopomofo 小麥注音詞庫

- 檔案：`Packages/ZhuYingCore/Sources/ZhuYingCore/Resources/lexicon.txt`
- 來源：[openvanilla/McBopomofo](https://github.com/openvanilla/McBopomofo) 的 `Source/Data`（commit `77dd797`），由 `scripts/build-data.py` 依小麥注音相同的方式換算詞頻
- 授權：MIT，全文見 [`LICENSE-McBopomofo.txt`](Packages/ZhuYingCore/Sources/ZhuYingCore/Resources/LICENSE-McBopomofo.txt)

## wordfreq 英文字頻

- 檔案：`Packages/ZhuYingCore/Sources/ZhuYingCore/Resources/english.txt`
- 來源：[wordfreq](https://github.com/rspeer/wordfreq)，作者 Robyn Speer。取前 80,000 個英文字的 Zipf 頻率
- 授權：[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/)。這個檔案是 wordfreq 資料的改作，同樣以 CC BY-SA 4.0 授權，檔頭附有出處與授權聲明
- wordfreq 的資料包含：[Google Books Ngrams](http://books.google.com/ngrams)、Leeds Internet Corpus、Wikipedia、ParaCrawl、OPUS OpenSubtitles 2018（[OpenSubtitles.org](http://www.opensubtitles.org/)）、Marc Brysbaert 等人的 [SUBTLEX 字表](http://crr.ugent.be/programs-data/subtitle-frequencies)（免費公開資料），以及 Twitter

## Sparkle

- 用途：自動更新，安裝檔內含 `Sparkle.framework`
- 來源：[sparkle-project/Sparkle](https://github.com/sparkle-project/Sparkle) 2.11.0
- 授權：MIT 及其他相容授權，全文見 [`LICENSE-Sparkle.txt`](ZhuYing/Resources/LICENSE-Sparkle.txt)（安裝檔內也附上）
