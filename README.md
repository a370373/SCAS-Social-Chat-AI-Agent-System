## 🚀 SCAS — Social Chat AI Agent System

跨平台、可擴充、高度解耦的社交 AI Agent 系統

# SCAS 是一套以 Rust 建構的開源社交 AI Agent 系統，旨在將不同社交平台的訊息接入、AI 對話、記憶管理與訊息派送整合為統一架構。

透過模組化設計與平台適配器（Platform Adapters），SCAS 讓不同社交平台能夠共用同一套 AI 核心，而不必為每個平台重新開發一套完整的 AI Bot。

«不需要為每個社交平台重新打造 AI。只需要實作平台適配器，其餘交給 SCAS Core。»

---

## ✨ 核心特色

- 🦀 Rust Core — 使用 Rust 建構核心系統，重視效能、可靠性與型別安全。
- 🔌 高度解耦架構 — 社交平台、AI Provider、儲存系統與核心邏輯彼此分離。
- 🌐 跨平台社交整合 — 透過 Adapter 架構支援不同社交平台。
- 🧠 Conversation-scoped Memory — 每個聊天室擁有獨立的對話上下文與記憶。
- 🎭 Persona System — 支援不同 AI 身份、人格、行為規則與回覆模式。
- 🤖 AI Provider Abstraction — 可替換底層 AI 推理服務，不將核心綁定於特定模型。
- 📦 Transactional Outbox — 透過持久化訊息佇列管理待發送訊息與重試。
- 🔁 Event Deduplication — 避免重複接收的事件造成重複推理。
- 💾 SQLite Storage — 使用 SQLite 保存對話、記憶與訊息派送資料。
- 🛡️ AI Identity Disclosure — 支援 AI 身份揭露與禁止冒充帳號主人的設定。

## 🏗️ 系統架構

SCAS 採用分層與模組化架構，將平台接入、對話處理、AI 推理與資料儲存分離。

                    Social Platforms
                           │
             ┌─────────────┼─────────────┐
             │             │             │
         Instagram      Telegram      Discord
             │             │             │
             └─────────────┼─────────────┘
                           │
                  Platform Adapters
                           │
                  Platform Interface
                           │
                    ┌──────┴──────┐
                    │  SCAS Core  │
                    │             │
                    │ Conversation│
                    │ Memory      │
                    │ Persona     │
                    │ Dispatcher  │
                    └──────┬──────┘
                           │
                  AI Provider Layer
                           │
              ┌────────────┴────────────┐
              │                         │
          llama.cpp                Other Providers
              │
          Local GGUF Model

                  SQLite Storage

## 核心模組

模組| 職責
AI Provider| 統一 AI 推理介面
Conversation Engine| 管理對話生命週期與訊息處理
Memory Manager| 管理聊天室獨立記憶
Persona Manager| 管理 AI 身份與人格
Platform Registry| 管理平台適配器
Sender Registry| 根據平台選擇訊息發送器
Outbox Dispatcher| 管理待發送訊息與重試
SQLite Storage| 保存對話、記憶與 Outbox 資料

## 🔌 平台適配架構

SCAS 不將核心邏輯綁定於任何單一社交平台。

每個平台只需要實作自己的接入邏輯，再透過統一介面與 SCAS Core 溝通。

平台適配器主要負責：

1. 接收平台事件。
2. 驗證與解析平台訊息。
3. 將平台資料轉換為 SCAS 統一訊息格式。
4. 實作平台專屬訊息發送。
5. 提供平台必要的設定與憑證。

未來可擴充的方向包括：

- Instagram
- Telegram
- Discord
- LINE
- Matrix
- WeChat
- 其他支援訊息整合的社交平台

上述為可擴充方向，並非代表所有平台目前都已完成實作。

## 🤖 AI Provider 架構

SCAS 使用 AI Provider Abstraction 隔離底層 AI 推理實作。

目前已實作：

- llama.cpp — 透過本地 HTTP API 使用 GGUF 模型。
- Mock Provider — 用於開發與測試。

未來可以新增其他本地或雲端 AI Provider，而不需要將特定模型的實作邏輯混入 Conversation Engine。

## 🧠 對話與記憶隔離

SCAS 使用以下資訊區分不同對話：

platform
account_id
conversation_id
persona_id

每個對話都有自己的上下文與記憶範圍。

這可以避免不同聊天室之間的私人對話資料互相混用，也讓同一套 SCAS 系統能夠管理不同平台、帳號與 Persona。

## 🎭 Persona System

SCAS 支援可配置的 Persona。

每個 Persona 可以定義：

- 名稱與身份
- 人格描述
- 語言設定
- 行為規則
- AI 身份揭露設定
- 禁止冒充帳號主人的規則
- 模型生成參數
- 初次接觸時的開場訊息

# Persona 與平台適配器分離，因此不同平台或帳號可以使用不同 Persona。當然，本系統也沒有限制AI身份數量、平台帳號數量

## 📦 訊息派送與可靠性

SCAS 使用 Transactional Outbox 管理待發送訊息。

主要包含：

- 持久化待發送訊息。
- 背景派送程序。
- 訊息 Claim 與 Lease 管理。
- 失敗重試。
- 派送狀態追蹤。
- Incoming Event Deduplication。

這讓訊息處理與平台發送流程分離，降低短暫派送失敗對整體系統的影響。

## 🛠️ 技術組成

技術| 用途
Rust| 系統核心
Tokio| 非同步執行環境
Axum| HTTP Server / Webhook
SQLite| 持久化儲存
rusqlite| SQLite 存取
reqwest| HTTP Client
llama.cpp| 本地 AI 推理
GGUF| 本地模型格式
Cloudflare Tunnel| 開發與測試期間的 Webhook 公開入口

## 📁 專案結構
```
SCAS/
├── config/
│   ├── account_personas.toml
│   ├── ai.toml
│   ├── app.toml
│   ├── personas.toml
│   └── instagram_accounts.example.toml
│
├── data/
│   └── .gitkeep
│
├── Model/
│   └── .gitkeep
│
├── llama.cpp/
│   └── .gitkeep
│
├── src/
│   ├── ai/
│   ├── bootstrap.rs
│   ├── config/
│   ├── core/
│   ├── platforms/
│   ├── server/
│   ├── storage/
│   └── main.rs
│
├── .env.example
├── .gitignore
├── Cargo.toml
└── Cargo.lock
```
## 🚀 開始使用

1. 取得專案
```
git clone https://github.com/a370373/SCAS-Social-Chat-AI-Agent-System.git

cd SCAS-Social-Chat-AI-Agent-System
```
2. 建立環境設定
```
cp .env.example .env
```
編輯 ".env"，填入自己需要的 Meta / Instagram API 設定。

# 請勿將 ".env" 或任何真實憑證提交至 Git

3. 準備 AI Provider

目前預設使用 llama.cpp。

請自行準備：

- llama.cpp 執行環境。
- 支援的 GGUF 模型。
- 可供 SCAS 存取的本地 HTTP API。

確認 "config/ai.toml" 中的 Provider 設定與本地 AI Server 相符。

4. 準備 Instagram 帳號設定

複製範例：
```
cp config/instagram_accounts.example.toml \
   config/instagram_accounts.toml
```
填入自己的 Instagram 帳號 ID、Persona 與模式設定。

# Access Token 應透過環境變數提供，不要直接寫入公開設定檔。

5. 建置與啟動
```
cargo build --release
cargo run --release
```
SCAS 會依照設定啟動 HTTP Server，並初始化所需的 SQLite 儲存結構。

資料庫與資料目錄會在初始化時建立，不需要事先下載其他人的 SQLite 資料庫。

«注意：以上是目前專案的基本啟動流程。實際運作仍需先完成對應 AI Provider、Meta 憑證、Webhook 與平台設定。»

## 🌍 跨平台與擴充方向

SCAS 的核心以 Rust 建構，並避免將對話邏輯綁定於特定作業系統或社交平台。

未來預計探索：

- Linux
- Windows
- macOS
- Android / Termux

不同執行環境可能需要各自的部署、程序管理、檔案路徑與權限處理。

SCAS 的目標是讓核心邏輯盡可能共用，將必要的平台差異限制在對應的適配層。

## 🗺️ 開發狀態

項目| 狀態
Rust Core| ✅ 已實作
Conversation Engine| ✅ 已實作
Memory System| ✅ 已實作
Persona System| ✅ 已實作
AI Provider Abstraction| ✅ 已實作
llama.cpp Provider| ✅ 已實作
SQLite Storage| ✅ 已實作
Transactional Outbox| ✅ 已實作
Instagram Adapter| ✅ 已實作
Instagram Webhook| ✅ 已整合測試
Instagram 真實訊息收發| ✅ 已驗證
Telegram Adapter| 🔜 未來擴充
Discord Adapter| 🔜 未來擴充
LINE Adapter| 🔜 未來擴充
WeChat Adapter| 🔜 未來擴充
其他作業系統完整驗證| 🔜 未來工作

## 🔐 安全注意事項

- 不要公開 ".env"。
- 不要公開 Instagram Access Token 或 Meta App Secret。
- 不要將私人 SQLite 資料庫提交至 Git。
- 建議使用獨立的 AI Persona，明確揭露 AI 身份。
- 不要讓 AI 冒充帳號主人。
- 對外公開 Webhook 時，應使用 HTTPS 並驗證平台簽章。
- 正式部署前，請依照平台官方文件確認 API 權限與版本。

---

## 📜 授權條款

本專案採用 Apache License 2.0。

---

## ⭐ 如果你對 Rust、AI Agent、社交平台整合或模組化系統架構有興趣，歡迎探索 SCAS，並依照專案授權參與擴充與開發。

---

## 📬 聯繫創作者

- Gmail: b0953166696@gmail.com
- 本人17歲 🤔 做的不好請見諒
- 獨立開發 ＆ AI 協作
- 緩慢更新 ＆ 除錯
- 純手機 Termux 開發 👀
- 持續開發中…

---

## 👀 作品 & 產品集

- [Social-Chat-AI-Agent-System](https://github.com/a370373/SCAS-Social-Chat-AI-Agent-System)
- [MySSH](https://github.com/a370373/MySSS-Server/tree/main)
- [UTE-Universal Training Engine](https://github.com/a370373/UTE-Universal-Training-Engine)
- [0-or-1](https://github.com/a370373/0-or-1)
- [MyDNS](https://github.com/a370373/MyDNS/tree/main)
- [Cyber-Fly-Android-Bridge](https://github.com/a370373/Cyber-Fly-Android-Bridge)
- [My-ADB-Shell](https://github.com/a370373/My-ADB-Shell/tree/main)
- [Cyber-Fly](https://github.com/a370373/Cyber-Fly)
- [MyOS](https://github.com/a370373/MyOS)
- [RWM-1:1 Real World Minecraft](https://github.com/a370373/RWM-Real-World-Minecraft)
- [MyAI - Offline Personal AI Agent System](https://github.com/a370373/MyAI-Offline-Personal-AI-Agent-System-/tree/main)
- [WCL - Web Clone Lab](https://github.com/a370373/web-clone-lab/)
- 持續增加中… 👀

---

## 🤖 AI 協作

SCAS 由 a370373/XRH 發起、設計與開發。

開發過程中使用 OpenAI ChatGPT 作為 AI 協作夥伴，協助進行技術分析、程式碼檢查、除錯與文件整理。
