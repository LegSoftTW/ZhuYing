# 語言模型訓練語料：來源清單

給注英的續寫模型用的中英文語料候選。篩選條件是授權允許再散布與商用，這樣訓練出的模型才能以 Apache-2.0 開源。

查證日期：2026-12-17。每一項都讀過資料集頁面或原始網站的授權聲明，但**還沒下載，也還沒看過實際內容**。

## 怎麼讀這份清單

- **確定可用**：原始頁面明確寫出授權，且允許再散布與商用。
- **有疑慮**：標示的授權很寬鬆，但內容的原始權利不清楚，或條款彼此矛盾。
- **不能用**：授權禁止商用、禁止改作，或根本沒有授權。
- **沒查到**：頁面打不開或需要登入，無法確認。

授權帶來的義務分三種：

| 類型 | 授權 | 義務 |
|---|---|---|
| 無條件 | 公眾領域、CC0 | 無 |
| 標示來源 | CC BY、ODC-By、政府資料開放授權條款、Apache-2.0、MIT | 釋出模型時列出來源 |
| 相同方式分享 | CC BY-SA | 列出來源；衍生作品要用同樣授權。模型算不算衍生作品目前沒有定論 |

## 確定可用：中文

### 寫作

| 來源 | 授權 | 規模 | 內容 | 注意 |
|---|---|---|---|---|
| [`agentlans/traditional-chinese`](https://huggingface.co/datasets/agentlans/traditional-chinese) | ODC-By | 壓縮後 4.8 GB，三種篩選程度 | 從四個公開網頁語料篩出的台灣繁中文字 | 資料卡自述仍混有少量港、中內容，個資只做了部分遮蔽 |
| [`HuggingFaceFW/fineweb-2`](https://huggingface.co/datasets/HuggingFaceFW/fineweb-2) 的 `cmn_Hani` | ODC-By | 1,622 GB | 網頁文字，繁簡混在一起 | 要自己篩出繁體；量太大，只在上一項不夠時才用 |
| [`yuhuanstudio/wikipedia-zh-tw`](https://huggingface.co/datasets/yuhuanstudio/wikipedia-zh-tw) | CC BY-SA 4.0 | 約 150 萬篇 | 中文維基百科，已轉成台灣用語，每月更新 | 相同方式分享；要保留網址欄位 |
| [中文維基文庫](https://zh.wikisource.org/wiki/Wikisource:版权信息)、維基教科書、[維基導遊](https://zh.wikivoyage.org/wiki/Wikivoyage:版权信息) | CC BY-SA 4.0 | 文庫約 3 GB，其餘很小 | 古籍與舊文獻、教材、旅遊介紹 | 相同方式分享；文庫多為文言文，對現代打字幫助有限 |
| [`openfun/tw-ly-law_content`](https://huggingface.co/datasets/openfun/tw-ly-law_content) | CC BY 4.0 | 未查 | 法律條文 | 文體很正式，只需少量 |

### 新聞

| 來源 | 授權 | 規模 | 內容 | 注意 |
|---|---|---|---|---|
| [Global Voices 繁體中文版](https://zht.globalvoices.org/) | CC BY 3.0 | 未知 | 國際新聞與評論的繁中翻譯 | 沒找到現成資料集，要自己從網站取；照片影音不在授權內 |
| [中文維基新聞](https://zh.wikinews.org/wiki/Wikinews:版权信息) | CC BY 4.0（2025-01-30 前為 CC BY 2.5） | 約 9 MB | 志願者寫的新聞 | 量很小；繁簡混雜要轉換 |
| 政府機關的新聞稿與講稿，例如[總統府](https://www.president.gov.tw/Page/18) | 政府資料開放授權條款第 1 版 | 未知 | 新聞稿、致詞稿 | 要自己從各機關網站取；[著作權法第 9 條](https://law.moj.gov.tw/LawClass/LawSingle.aspx?pcode=J0070017&flno=9)也明定公文（含講稿、新聞稿）不受著作權保護 |

### 對話與口語

| 來源 | 授權 | 規模 | 內容 | 注意 |
|---|---|---|---|---|
| [`openfun/tw-cc-data`](https://huggingface.co/datasets/openfun/tw-cc-data) 的會議逐字稿 | CC BY 4.0 | 545 萬筆發言，16 個縣市議會 | 議員與官員的現場發言 | 目前找到最大的台灣口語來源；題材偏政治與市政 |
| [`openfun/tw-ly-ivod`](https://huggingface.co/datasets/openfun/tw-ly-ivod) | CC BY 4.0 | 0.7 GB | 立法院會議影片的逐字稿 | 部分是語音辨識產生的，會有錯字 |
| [`aigrant/taiwan-legislator-transcript`](https://huggingface.co/datasets/aigrant/taiwan-legislator-transcript) | Apache-2.0 | 0.15 GB | 立法院公報的發言紀錄，第 10 屆第 5 會期到第 11 屆第 3 會期 | 跟上一項內容重疊，要去重 |
| [`OpenFormosa/common_voice_25_zh-TW`](https://huggingface.co/datasets/OpenFormosa/common_voice_25_zh-TW) 的句子文字 | CC0 | 約 14 萬段錄音的對應句子 | 志願者朗讀用的短句 | 只取文字欄位；Mozilla 官方頁面已撤下，這是鏡像 |
| [Tatoeba 中文句子](https://tatoeba.org/en/downloads) | CC BY 2.0 FR，部分 CC0 | 未知，量不大 | 日常短句 | 繁簡混雜要轉換 |
| [`GEM/CrossWOZ`](https://huggingface.co/datasets/GEM/CrossWOZ) | Apache-2.0 | 6 千段對話、10 萬句 | 訂房、餐廳、景點的客服式對話 | 中國用語，要轉換；題材窄 |

### 貼文與討論

| 來源 | 授權 | 規模 | 內容 | 注意 |
|---|---|---|---|---|
| [g0v Slack 的 #rand0m 頻道](https://g0v-slack-archive.g0v.ronny.tw/) | CC0 | 未知 | 台灣開源社群的閒聊，預期會有中英夾雜 | 只有這個頻道有授權；標註「(no CC0)」的句子要排除；沒有整包下載 |
| 中文維基百科的討論頁與互助客棧 | CC BY-SA 4.0 | 未知 | 編輯之間的討論串 | 相同方式分享；要從[維基資料庫備份](https://dumps.wikimedia.org/legal.html)自己取；繁簡混雜 |

## 確定可用：英文

### 寫作

| 來源 | 授權 | 規模 | 內容 | 注意 |
|---|---|---|---|---|
| [`HuggingFaceFW/fineweb`](https://huggingface.co/datasets/HuggingFaceFW/fineweb)、[`fineweb-edu`](https://huggingface.co/datasets/HuggingFaceFW/fineweb-edu) | ODC-By | 非常大 | 篩過品質的英文網頁文字 | 只取一小部分 |
| [`wikimedia/wikipedia`](https://huggingface.co/datasets/wikimedia/wikipedia) 英文版 | CC BY-SA | 641 萬篇 | 英文維基百科 | 相同方式分享 |
| [`common-pile/project_gutenberg`](https://huggingface.co/datasets/common-pile/project_gutenberg)、[Standard Ebooks](https://standardebooks.org/about) | 美國公眾領域；CC0 | 數萬本書 | 經典文學 | 文字年代久遠，只需少量 |
| [Common Pile](https://huggingface.co/collections/common-pile/common-pile-v01) 其餘子集 | 各文件自帶授權欄位，都是開放授權 | 共 8 TB、30 個來源 | 教科書、論文、政府文件等 | 使用時依授權欄位篩選 |

### 新聞

| 來源 | 授權 | 規模 | 內容 | 注意 |
|---|---|---|---|---|
| [`common-pile/news`](https://huggingface.co/datasets/common-pile/news) | CC BY 或 CC BY-SA，各文件自帶授權欄位 | 17 萬篇、0.4 GB | 20 個開放授權新聞網站，Global Voices 佔最多 | |
| 英文維基新聞 | CC BY 2.5 | 數萬篇 | 志願者寫的新聞 | |

### 對話與口語

| 來源 | 授權 | 規模 | 內容 | 注意 |
|---|---|---|---|---|
| [`allenai/soda`](https://huggingface.co/datasets/allenai/soda) | CC BY 4.0 | 149 萬段對話 | 日常情境對話 | 是模型生成的，不是真人對話；也可以翻成台灣口語補中文對話 |
| [`common-pile/ubuntu_irc`](https://huggingface.co/datasets/common-pile/ubuntu_irc) | 公眾領域 | 4.7 GB | 2004 年起的聊天室紀錄 | 真人即時聊天；題材偏技術 |
| [`common-pile/youtube`](https://huggingface.co/datasets/common-pile/youtube) | CC BY | 113 萬支影片的逐字稿 | 口語演講與解說 | 語音辨識產生的 |
| [`common-pile/uk_hansard`](https://huggingface.co/datasets/common-pile/uk_hansard) | Open Parliament Licence | 3.2 GB | 英國國會發言紀錄 | 正式口語 |
| [Schema-Guided Dialogue](https://github.com/google-research-datasets/dstc8-schema-guided-dialogue) | CC BY-SA 4.0 | 2 萬段對話 | 訂位、查詢類的客服式對話 | 相同方式分享 |

### 貼文與討論

| 來源 | 授權 | 規模 | 內容 | 注意 |
|---|---|---|---|---|
| [`common-pile/stackexchange`](https://huggingface.co/datasets/common-pile/stackexchange) | CC BY-SA，各文件自帶授權欄位 | 3,340 萬篇、104 GB | 各領域的問答與留言 | 相同方式分享；只取一小部分 |

## 有疑慮

| 來源 | 標示的授權 | 疑慮 |
|---|---|---|
| [`yentinglin/twllm-data`](https://huggingface.co/datasets/yentinglin/twllm-data) | Apache-2.0 | 2.5 萬段台灣使用者的真實提問，很貼近打字情境；但資料卡沒有使用者同意的說明，回答是用商業模型重新生成的 |
| [`thu-coai/lccc`](https://huggingface.co/datasets/thu-coai/lccc) | MIT | 1,200 萬段社群平台對話；授權條文寫的是「軟體」，貼文作者的權利沒有交代 |
| [`liwu/MNBVC`](https://huggingface.co/datasets/liwu/MNBVC) | MIT | 來源包含知乎、字幕組、部落格，資料卡沒有交代這些內容的著作權 |
| [`yuhuanstudio/OpenNewsArchive_pretrain_zhtw`](https://huggingface.co/datasets/yuhuanstudio/OpenNewsArchive_pretrain_zhtw) | MIT | 中國新聞轉成繁體，上游授權沒查到；用語也不是台灣的 |
| [`yuhuanstudio/c4_pretrain_zhtw`](https://huggingface.co/datasets/yuhuanstudio/c4_pretrain_zhtw) | Apache-2.0 | 上游是 ODC-By，重新標成 Apache-2.0 的依據不明；預覽看到不少廣告文 |
| [美國之音](https://www.voanews.com/p/5338.html) | 自製內容為公眾領域 | 混有美聯社、法新社、路透社的稿件，沒有可靠的方法分開 |
| [`PleIAs/YouTube-Commons`](https://huggingface.co/datasets/PleIAs/YouTube-Commons) 的中文部分 | CC BY 4.0 | 授權沒問題，但 71% 是英文，中文有多少沒有寫 |

## 不能用

| 來源 | 原因 |
|---|---|
| [`yuhuanstudio/PTT-pretrain-zhtw`](https://huggingface.co/datasets/yuhuanstudio/PTT-pretrain-zhtw) | 資料卡寫明僅供學術與個人學習、禁止商用 |
| OpenSubtitles 繁中字幕，含 [`Heng666/OpenSubtitles-TW-Corpus`](https://huggingface.co/datasets/Heng666/OpenSubtitles-TW-Corpus) | 授權標示為 unknown |
| [`liswei/Taiwan-Text-Excellence-2B`](https://huggingface.co/datasets/liswei/Taiwan-Text-Excellence-2B) | CC BY-NC-SA 4.0，非商用 |
| [`OpenFormosa/parliament`](https://huggingface.co/datasets/OpenFormosa/parliament) | CC BY-NC 4.0，非商用 |
| [`yentinglin/TaiwanChat`](https://huggingface.co/datasets/yentinglin/TaiwanChat) | CC BY-NC 4.0，非商用 |
| [`liswei/news-collection-zhtw`](https://huggingface.co/datasets/liswei/news-collection-zhtw)、`liswei/common-crawl-zhtw`、`liswei/c4-zhtw` | 沒有授權 |
| [`jed351/Traditional-Chinese-Web-Data`](https://huggingface.co/datasets/jed351/Traditional-Chinese-Web-Data)、[`erhwenkuo/c4-chinese-zhtw`](https://huggingface.co/datasets/erhwenkuo/c4-chinese-zhtw) | 沒有授權 |
| [報導者](https://www.twreporter.org/a/license-footer) | CC BY-NC-ND 3.0 台灣，非商用且禁止改作 |
| [公視新聞網](https://news.pts.org.tw/service/2025-07-29) | 保留所有權利 |
| [公共政策網路參與平臺](https://join.gov.tw/) | 頁面標示版權所有，沒有找到開放授權 |
| 中英夾雜的語音語料 CS-Dialogue、MELI | 非商用 |

## 沒查到

| 來源 | 狀況 |
|---|---|
| `voidful/fineweb-zhtw` | 資料介面回應需要登入，可能未公開或已移除 |
| `yentinglin/zh_TW_c4`、`benchang1110/pretrainedtw`、`lianghsun/fineweb-edu-zhtw`、`thu-coai/kd_conv` | 同上 |
| `BAAI/CCI3-HQ` | 要登入同意才能取用，頁面沒有授權欄位；內容是簡體 |
| [臺灣主權 AI 訓練語料庫](https://taic.moda.gov.tw/) | 要申請帳號，使用規範沒讀到 |
| 司法院裁判書開放資料 | 網站讀不到內容 |
| [`Ethan615/taiwan-conversation-context-100-domains`](https://huggingface.co/datasets/Ethan615/taiwan-conversation-context-100-domains) | 標示 CC BY 4.0，要申請才能看內容 |
| Taskmaster、MultiWOZ、Synthetic-Persona-Chat | 標籤是 CC BY 4.0 或 Apache-2.0，但沒讀到原始授權檔 |

## 各類型的涵蓋情況

| 類型 | 中文 | 英文 |
|---|---|---|
| 寫作 | 充足 | 充足 |
| 新聞 | 少，都要自己取 | 夠用 |
| 對話與口語 | 正式口語充足；日常對話少 | 充足 |
| 貼文與討論 | 很少 | 充足 |
| 中英夾雜 | 只有 g0v 一個頻道 | — |

中文的日常對話與貼文是最大缺口。補法有兩個：把 `allenai/soda` 翻成台灣口語，以及加入你自己的打字內容。

## 要注意的事

- **資料集的授權不等於內容的授權**。網頁類語料的 ODC-By 管的是彙整本身，原網頁的著作權仍屬原作者。這是業界普遍的做法，但不是零風險。
- **相同方式分享**的來源（維基系列、Stack Exchange）用於 Apache-2.0 的模型是否有衝突，目前沒有定論。
- **標籤可能是錯的**。上傳者可以任意填授權欄位，PTT 那份就是標籤寫 Apache-2.0、內文寫禁止商用。下載後還要再讀一次資料卡。
- **個資**。逐字稿與聊天紀錄含有人名；訓練前要移除電子郵件、電話與網址。
- 這份清單不是法律意見。
