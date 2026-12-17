# 注英

不用切換中／英的 macOS 輸入法（大千注音＋英文）。直接打字，能拼成注音就出中文，是英文字就出英文；按著 Shift 打的字一律是英文。打到一半會在游標下方的小氣泡推薦補完的詞，按 Tab 接受。

## 安裝

```bash
./scripts/install.sh
```

建置 Release 版、安裝到 `~/Library/Input Methods`，並向系統註冊、啟用。之後在選單列的輸入法選單切換到「注英」即可。

## 用法

| 按鍵 | 作用 |
|---|---|
| 一般打字 | 自動判斷中文或英文，組字區即時顯示結果 |
| Shift＋字母 | 大寫英文，整個字固定為英文（`Hello`、`iPhone`） |
| Shift＋`,` `.` `/` `;` | 前文是中文時輸出 ，。？：，否則為半形 |
| `` ` `` 再按符號鍵 | 一律輸出全形符號：`,` ， `.` 。 `;` ； `'` 、 `[` 「 `]` 」，以及 Shift 的 ？：！（）～ |
| 短按 Shift | 切換英數模式（按鍵全部原樣輸出），再按一次回到自動判斷 |
| 空白 | 注音一聲，或結束英文字；明確是英文時直接送出 |
| Enter | 送出組字區 |
| ↓ | 開候選窗（第一個是另一種語言的解讀，如「因」↔ up），1–9 選字，↑↓ 移動、←→ 翻頁、Enter 確認、Esc 關閉；選完游標自動移到下一個字 |
| Tab | 接受游標下方氣泡推薦的詞（`inte` → international、人工 → 人工智慧） |
| ←→ / Backspace / Esc | 移動游標／刪除／清空組字區 |

選過的字與中英判斷會記在 `~/Library/Application Support/MacType/user.json`，之後優先使用。

## 開發

- `Packages/MacTypeCore`：判斷引擎（純 Swift，可單元測試）
  - `Engine`：把按鍵串當成格子圖（中文詞、英文字、數字、標點都是邊），用 Viterbi 找最佳切法；中文詞頻與英文字頻都是 log10 機率，可直接比較，中英切換有懲罰，所以會傾向延續前文的語言。
  - `Composer`：組字區狀態、游標、候選字、補完推薦、送出時機。
- `MacType/`：InputMethodKit 外殼、候選窗、推薦氣泡與模式提示。
- 測試：`cd Packages/MacTypeCore && swift test`（含 5000 個英文字、3000 個中文詞的判斷正確率回歸測試）。
- 重新產生詞庫：`./scripts/build-data.sh`

## 資料來源

- 中文詞庫：[McBopomofo](https://github.com/openvanilla/McBopomofo)（MIT，授權見 `Packages/MacTypeCore/Sources/MacTypeCore/Resources/LICENSE-McBopomofo.txt`）
- 英文字頻：[wordfreq](https://github.com/rspeer/wordfreq)（資料採 CC BY-SA 4.0）
