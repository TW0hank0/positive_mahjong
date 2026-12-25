# 貢獻說明

此說明文件將說明如何對 positive_mahjong 進行貢獻。

專案主儲存庫在 [gitlab.com/TW0hank0/positive_mahjong](https://gitlab.com/TW0hank0/positive_mahjong)。

如有問題需聯繫維護者請傳送電子郵件至 `public.email.hank@tutamail.com`。

### 工具安裝

#### Rust

專案使用 Rust 語言開發，需要編譯器及相關工具。

建議使用 [Rustup](https://rustup.rs/) 安裝。

#### uv

專案使用 Python 作為腳本語言，此工具用於下載依賴和執行腳本。

<https://docs.astral.sh/uv/>。

#### 其他工具

其他工具請使用 `mise install` 安裝。

### AI/LLM

如欲使用 AI，則 AI 為開發過程，不該出現在最終程式碼。

所有使用 AI/LLM 的內容皆須經人類檢查與披露。

#### 禁止

AI/LLM 生成的程式碼。

#### 允許

- 使用 AI/LLM 搜尋資料
- 使用 AI 協助閱讀理解程式碼/結構
- 使用 AI 進行 Review/Check
- AI issue（需確認內容正確）
