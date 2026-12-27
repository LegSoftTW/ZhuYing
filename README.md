# 注英

不用切換中／英的 macOS 輸入法：大千注音＋英文。直接打字，能拼成注音就出中文，是英文字就出英文；按著 Shift 打的字母一律是英文。打到一半，游標下方的小氣泡會推薦補完的詞；按錯一個鍵湊不成字時，氣泡會改提修正。按 Tab 接受。

A macOS input method that mixes Zhuyin (Bopomofo, Dachen layout) and English without switching modes: it decides per word whether you are typing Chinese or English.

## 安裝

1. 到 [Releases](https://github.com/LegSoftTW/ZhuYing/releases/latest) 下載 `ZhuYing-<版本>.pkg`，打開後依指示安裝。
2. 安裝完會自動加入並切換到「注英」。如果 macOS 改為打開「鍵盤」設定，請在「文字輸入 → 輸入方式」按「編輯」，再按 ＋，從「繁體中文」加入「注英」。清單裡找不到「注英」時，先登出再登入。
3. 之後從選單列的輸入法選單切換。有新版時會發系統通知，按一下就能更新。

需要 macOS 14 以上，Apple 晶片與 Intel 都支援。

如果打開安裝檔時 macOS 說無法驗證開發者：到「系統設定 → 隱私權與安全性」，在下方按「強制打開」。

### Windows（測試中）

目前要從原始碼安裝，需要 [Rust](https://rustup.rs)。在專案資料夾執行：

```powershell
powershell -ExecutionPolicy Bypass -File scripts\install-windows.ps1
```

腳本會建置、裝到 `C:\Program Files\ZhuYing`（會跳出系統管理員權限確認），並把「注英」加進「中文（台灣）」的鍵盤清單；之後按 Win＋空白鍵切換。工作列上的「中／英」按鈕左鍵切換英數模式、右鍵開輸入法選單。要支援 32 位元的程式，先執行 `rustup target add i686-pc-windows-msvc` 再安裝。移除用 `scripts\uninstall-windows.ps1`。

## 用法

| 按鍵 | 作用 |
|---|---|
| 一般打字 | 自動判斷中文或英文，組字區即時顯示結果 |
| Shift＋字母 | 大寫英文（`Hello`、`iPhone`）；後面可以直接接中文，不用空白（`Claude你好`） |
| Shift＋`,` `.` `/` `;` | 前文是中文時輸出 ，。？：，否則為半形；按 ↓ 可改選半形／全形或相近符號（如 。 → `>` 》 〉） |
| `` ` `` 再按符號鍵 | 一律輸出全形符號：`,` ， `.` 。 `;` ； `'` 、 `[` 「 `]` 」，以及 Shift 的 ？：！（）～ |
| 短按 Shift | 切換英數模式（按鍵全部原樣輸出），再按一次回到自動判斷；每個 app 各自記住（終端機停在英數、聊天維持自動），切到模式不同的 app 時會短暫顯示「A」或「注」 |
| 空白 | 注音一聲，或結束英文字；明確是英文時直接送出 |
| Enter | 送出組字區 |
| ↓ | 開候選窗（第一個是另一種語言的解讀，如「因」↔ up；第 8、9 個是原樣按鍵與注音，如 `2. `、ㄉㄡ），1–9 或滑鼠點選，↑↓ 移動、←→ 或滾輪翻頁、Enter 確認、Esc 關閉；選完游標自動移到下一個字；符號可換半形／全形與相近符號，數字可換全形或中文數字（`2026` → ２０２６、二〇二六）；黏在英文後面的字切錯時，多抓或少抓一個鍵的字也列在裡面（`xa87` → 嗎、啊） |
| 數字鍵盤 | 一律輸出數字與符號 |
| Tab | 接受游標下方氣泡推薦的詞（`inte` → international、人工 → 人工智慧），或打錯鍵的修正（`su3cl2` 你cl2 → 你好、`helko` → hello） |
| ←→ / Backspace / Esc | 移動游標／刪除／清空組字區 |

### 輸入法選單

切到注英後，點選單列右上角的「注」：

| 項目 | 說明 |
|---|---|
| 推薦詞 | 組字時在氣泡顯示推薦詞與打錯鍵的修正，按 Tab 接受（預設開） |
| 短按 Shift 切換英數 | 預設開；常誤切可以關掉 |
| 清除學習記錄… | 清掉選過的字與中英判斷 |
| 自動檢查更新 | 每天檢查一次新版（預設開） |
| 檢查更新… | 立刻檢查新版 |

### 選字記憶

送出時記住選過的字，以最近的選擇為準：

- 選過的字詞連同前後的字一起記，同樣的地方直接出現，不太影響其他句子。
- 連續選了好幾個單字（例如人名）會合起來記成一個詞。
- 數字鍵選成中文（`56` → 直），只在前面打的內容一樣時才照選過的。

### 打錯鍵的修正

組字區裡出現湊不成字詞的英數字（例如「你好」的三聲按成隔壁的 2，變成「你cl2」）時，注英會試著把附近一個鍵換成鍵盤上相鄰的鍵，或把相鄰兩鍵對調；換了之後整段變成通順的中文，或變成常用的英文字，就在氣泡提出來，按 Tab 套用，不理它就照原樣。按著 Shift 打的字、從候選窗選定的字不會被改。

## 隱私

打的字只在本機處理，不會傳出去。注英唯一的連網是每天向 GitHub 檢查一次有沒有新版本（可在輸入法選單關掉）。選過的字與中英判斷記在 `~/Library/Application Support/ZhuYing/user.json`，只用來讓之後的判斷更準，可在輸入法選單清除。

## 移除

```bash
sudo rm -rf "/Library/Input Methods/ZhuYing.app"
rm -rf ~/Library/Input\ Methods/ZhuYing.app ~/Library/Application\ Support/ZhuYing
```

再到「系統設定 → 鍵盤 → 輸入方式」把注英移除，或登出再登入。

## 從原始碼建置

需要 Xcode 16 以上、[XcodeGen](https://github.com/yonaskolb/XcodeGen) 與 [rustup](https://rustup.rs)（`brew install xcodegen rustup`）。

```bash
./scripts/install.sh
```

建置 Release 版、安裝到 `~/Library/Input Methods`，並向系統註冊、啟用。不需要 Apple 開發者帳號。

`./scripts/package.sh` 會打包成安裝檔 `build/ZhuYing-<版本>.pkg`。

## 架構

- `core/`：判斷核心（Rust，Mac 與 Windows 共用）
  - `engine.rs`：把按鍵串當成格子圖（中文詞、英文字、數字、標點都是邊），用 Viterbi 找最佳切法。中文詞頻與英文字頻都換成 log10 機率，可以直接比較；同音字詞由前後詞的搭配決定；中英切換有懲罰，所以會傾向延續前文的語言。
  - `composer.rs`：組字區狀態、游標、候選字、補完推薦、送出時機。
  - `memory.rs`：選字與中英判斷的學習記錄。
  - `session.rs`：把按鍵與滑鼠事件換成外殼要做的事。
- `ffi/`：核心的 C 介面。`mac/`：InputMethodKit 外殼、候選窗、推薦氣泡與模式提示。`windows/`：TSF 外殼。
- `data/`：文字詞庫（詞頻、前後詞搭配、英文字頻），建置時編譯成 `zhuying.dat`。
- 測試：`cargo test --release -p zhuying-core -p zhuying-ffi`（含 5000 個英文字、3000 個中文詞的判斷正確率回歸測試）。
- 重新產生詞庫：`./scripts/build-data.sh`；詞庫缺的新詞加在 `data/extra-words.txt`。

參與開發請看 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 發布

推送到 `main` 後，GitHub Actions 會跑測試、打包安裝檔並自動建立新版的 Release；只改文件不會發布。版本號是 `project.yml` 的 `MARKETING_VERSION`（主.次）加上提交數，例如 `0.1.57`。要升主版本或次版本時改 `MARKETING_VERSION`。

已安裝的注英透過 [Sparkle](https://sparkle-project.org) 每天檢查最新 Release 附的 `appcast.xml`，有新版就提示更新。

在倉庫的 Actions secrets 設定以下項目：

| Secret | 內容 |
|---|---|
| `SPARKLE_PRIVATE_KEY` | 自動更新的 EdDSA 私鑰（`generate_keys -x` 匯出的內容）。沒設定就不產生 `appcast.xml`，已安裝的使用者收不到更新 |
| `MACOS_CERTIFICATES_P12` | Developer ID Application 與 Developer ID Installer 憑證（含私鑰）匯出成同一個 .p12，再以 base64 編碼 |
| `MACOS_CERTIFICATES_PASSWORD` | 上述 .p12 的密碼 |
| `NOTARY_KEY` | App Store Connect API 金鑰（.p8）的 base64 編碼 |
| `NOTARY_KEY_ID` | API 金鑰 ID |
| `NOTARY_ISSUER_ID` | API 金鑰的 Issuer ID |

後五項讓安裝檔簽章並經 Apple 公證，使用者打開時不會出現警告；沒設定就產生未簽章的安裝檔。

## 授權

程式碼採 [MIT 授權](LICENSE)。內含的詞庫資料與 Sparkle 另有授權，見 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)：

- 中文詞庫取自 [McBopomofo 小麥注音](https://github.com/openvanilla/McBopomofo)（MIT）
- 詞頻與前後詞搭配由公開的台灣語料統計而來（立法院與議會逐字稿、Common Voice、Tatoeba 等）
- 英文字頻取自 [wordfreq](https://github.com/rspeer/wordfreq)（資料採 CC BY-SA 4.0）
