# 參與開發

歡迎回報問題與送 PR。

## 環境

- macOS 14 以上、Xcode 16 以上
- [XcodeGen](https://github.com/yonaskolb/XcodeGen) 與 [rustup](https://rustup.rs)：`brew install xcodegen rustup`

`ZhuYing.xcodeproj` 由 `project.yml` 產生，不進版控。改專案設定請改 `project.yml`。

## 開發流程

1. 判斷邏輯都在 `core/`，先寫測試再改：`cargo test --release -p zhuying-core -p zhuying-ffi`。
2. 改了 `engine.rs` 的分數或參數，`core/tests/accuracy.rs` 的正確率不能下降。
3. 要實際打字測試時，`./scripts/install.sh` 會建置並安裝到 `~/Library/Input Methods`。
4. 候選窗、推薦氣泡等畫面，深色與淺色模式都要看過。
5. 合併到 `main` 就會自動發布新版，請確認測試都通過。

## 回報判斷錯誤

請附上：

- 實際按的鍵（例如 `su3cl3`、`up `）
- 前文是中文還是英文
- 預期的結果與實際的結果

## 詞庫

缺的新詞加在 `data/extra-words.txt`。`data/` 的 `lexicon.txt`、`bigrams.txt` 與 `english.txt` 由 `./scripts/build-data.sh` 產生，不要手動編輯；要調整來源或換算方式，請改 `scripts/build-data.py`（詞庫來源）或 `scripts/build-context.py`（詞頻與前後詞搭配）後重新產生。
