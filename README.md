## 🚀 SCAS — Social Chat AI Agent System

跨平台、可擴充、高度解耦的社交 AI Agent 系統

# SCAS 是一套以 Rust 建構的開源社交 AI Agent 系統，旨在將不同社交平台的訊息接入、AI 對話、記憶管理、Persona 管理與訊息派送整合為統一架構。

透過模組化設計與平台適配器（Platform Adapters），不同社交平台可以共用同一套 AI 核心，而不必為每個平台重新開發一套完整的 AI Bot。

SCAS 不只是一個 Instagram 自動回覆程式，而是一套能夠持續擴充平台、AI Provider、Persona 與執行環境的社交 AI Agent Framework。

«不需要為每個社交平台重新打造 AI。只需要實作平台適配器，其餘交給 SCAS Core。»

---

## 📌 目錄

- "核心特色" (#-核心特色)
- "設計理念" (#-設計理念)
- "系統架構" (#-系統架構)
- "核心模組" (#-核心模組)
- "訊息處理流程" (#-訊息處理流程)
- "平台適配器架構" (#-平台適配器架構)
- "AI Provider 架構" (#-ai-provider-架構)
- "Conversation 與 Memory 隔離" (#-conversation-與-memory-隔離)
- "Persona System" (#-persona-system)
- "Transactional Outbox" (#-transactional-outbox)
- "事件去重與可靠性" (#-事件去重與可靠性)
- "資料儲存架構" (#-資料儲存架構)
- "設定檔與環境變數" (#-設定檔與環境變數)
- "技術組成" (#-技術組成)
- "專案結構" (#-專案結構)
- "開始使用" (#-開始使用)
- "新增平台與 Provider" (#-新增平台與-provider)
- "跨平台設計" (#-跨平台設計)
- "開發狀態" (#-開發狀態)
- "已知限制與注意事項" (#-已知限制與注意事項)
- "安全注意事項" (#-安全注意事項)
- "未來方向" (#-未來方向)
- "授權條款" (#-授權條款)
- "作品與產品集" (#-作品與產品集)

---

## ✨ 核心特色

功能| 說明
- 🦀 Rust Core| 使用 Rust 建構系統核心，重視效能、可靠性與型別安全。
- 🔌 高度解耦架構| 社交平台、AI Provider、儲存系統與核心邏輯彼此分離。
- 🌐 Platform Adapters| 透過統一介面整合不同社交平台。
- 🧠 Conversation-scoped Memory| 每個聊天室擁有獨立的對話上下文與記憶範圍。
- 🎭 Persona System| 支援不同 AI 身份、人格、行為規則與回覆模式。
- 🤖 AI Provider Abstraction| 可替換底層 AI 推理服務，不將核心綁定於特定模型。
- 📦 Transactional Outbox| 持久化管理待發送訊息、派送狀態與失敗重試。
- 🔁 Event Deduplication| 識別重複接收的事件，避免重複進入 AI 推理流程。
- 💾 SQLite Storage| 使用 SQLite 保存對話、記憶與訊息派送資料。
- 🔐 Webhook Signature Verification| 驗證 Instagram Webhook 請求簽章。
- ⚙️ Configurable System| 使用 TOML 與環境變數管理系統設定。
- 🛡️ AI Identity Disclosure| 支援 AI 身份揭露與禁止冒充帳號主人的設定。
- 🔄 Independent Components| 平台接入、對話引擎、推理服務與訊息派送可以獨立擴充。

---

## 🧭 設計理念

SCAS 的核心設計方向是：

將社交平台差異與 AI 核心邏輯分離。

傳統社交平台 Bot 常常將以下功能全部寫在同一個程式中：

- 平台 Webhook 接收。
- 平台事件解析。
- AI Prompt 組裝。
- 模型推理。
- 對話記憶。
- 身份與人格設定。
- 平台 API 發送。
- 錯誤處理與重試。

當需要新增另一個社交平台時，往往需要複製大量程式碼，再修改其中的平台專屬邏輯。

SCAS 嘗試將這些職責拆分為獨立模組。

例如：

- Instagram 負責提供平台事件與訊息發送能力。
- AI Provider 負責提供模型推理能力。
- Conversation Engine 負責管理對話生命週期。
- Memory Manager 負責管理對話記憶。
- Persona Manager 負責管理 AI 身份與人格。
- Outbox Dispatcher 負責管理訊息派送。

這些模組透過統一介面協作，而不是互相依賴特定平台的實作細節。

核心設計原則

1. Platform Independent — 核心對話邏輯不依賴單一社交平台。
2. Provider Independent — 不將 AI 推理綁定於特定模型或推理引擎。
3. Conversation Isolation — 不同聊天室具有獨立的上下文與記憶範圍。
4. Persona Separation — AI 身份與平台帳號設定分離。
5. Persistent Delivery — 將訊息生成與實際派送分離。
6. Extensibility — 新增平台與 Provider 時，盡可能避免修改既有核心邏輯。
7. Runtime Flexibility — 不將系統核心綁定於特定作業系統或執行環境。

---

##🏗️ 系統架構

SCAS 採用分層與模組化架構，將平台接入、對話處理、AI 推理、資料儲存與訊息派送分離。

                       Social Platforms
                              │
               ┌──────────────┼──────────────┐
               │              │              │
           Instagram       Telegram        Discord
               │              │              │
               └──────────────┼──────────────┘
                              │
                     Platform Adapters
                              │
                      Platform Interface
                              │
                     ┌────────┴────────┐
                     │    SCAS Core    │
                     │                │
                     │ Conversation   │
                     │ Memory         │
                     │ Persona        │
                     │ Event Handling │
                     └────────┬───────┘
                              │
                     AI Provider Layer
                              │
                 ┌────────────┴────────────┐
                 │                         │
             llama.cpp                Other Providers
                 │
             GGUF Models

                              │
                       SQLite Storage
                              │
                       Transactional
                           Outbox
                              │
                      Outbox Dispatcher
                              │
                       Sender Registry
                              │
                       Platform Sender

上圖中的 Telegram、Discord 與其他 Provider 是架構擴充方向，不代表目前已經完成實作。

系統主要分層

層級| 職責
Platform Layer| 平台事件接收、驗證、解析與訊息發送。
Core Layer| 對話生命週期、Memory 與 Persona 管理。
AI Layer| 統一 AI 推理介面與 Provider 實作。
Storage Layer| 對話、記憶、事件與 Outbox 持久化。
Server Layer| HTTP Server、Webhook Routes 與背景派送。
Configuration Layer| 管理系統、平台、AI 與儲存設定。
Bootstrap Layer| 組裝各模組並建立系統執行狀態。

---

## 🧩 核心模組

SCAS 不是單一大型程式，而是由多個具有明確職責的模組組成。

1. AI Module

負責 AI 推理介面與 Provider 管理。

主要包含：

- AI Provider Trait。
- AI Request / Response。
- AI Message。
- Provider Factory。
- Mock Provider。
- llama.cpp Provider。
- AI Provider 限流控制。

AI 核心不需要知道底層使用哪個模型，只需要透過統一介面發出推理請求。

2. Conversation Engine

負責管理完整的對話處理生命週期。

主要職責：

- 接收標準化訊息。
- 建立 Conversation Context。
- 解析 Persona。
- 載入對話歷史。
- 載入相關 Memory。
- 組裝 AI 推理請求。
- 呼叫 AI Provider。
- 儲存生成結果。
- 建立 Outbox 訊息。

Conversation Engine 是 SCAS Core 的主要協調模組。

3. Memory Manager

負責管理對話記憶。

主要職責：

- 管理聊天室的記憶資料。
- 讀取與保存 Memory。
- 從對話內容擷取記憶資訊。
- 將 Memory 與 Conversation Context 關聯。
- 避免不同聊天室之間的記憶互相混用。

Memory 不直接綁定 Instagram 或其他特定平台。

4. Persona Manager

負責 Persona 的載入與管理。

主要職責：

- 載入 Persona 設定。
- 管理 Persona Profile。
- 提供身份與人格描述。
- 提供行為規則。
- 提供模型生成參數。
- 提供 AI 身份揭露規則。

Persona 的建立與管理不需要修改 Platform Adapter。

5. Persona Resolver

負責根據平台、帳號與系統設定解析實際使用的 Persona。

它讓同一套 SCAS Core 可以依照不同帳號使用不同 AI 身份。

6. Platform Registry

負責管理平台適配器的註冊與查找。

讓系統能夠使用統一的方式識別不同平台。

7. Sender Registry

負責根據平台選擇對應的訊息發送器。

例如：
```
platform = instagram
        │
        ▼
Sender Registry
        │
        ▼
InstagramSender
        │
        ▼
Instagram Graph API
```
這讓 Outbox Dispatcher 不需要直接依賴 Instagram 的 HTTP API 實作。

8. Outbox Dispatcher

負責背景訊息派送。

主要職責：

- Claim 待發送訊息。
- 管理訊息 Lease。
- 呼叫對應 Platform Sender。
- 更新派送狀態。
- 處理失敗與重試。
- 管理背景派送程序的生命週期。

9. Storage Module

負責資料持久化。

目前使用 SQLite，並透過不同 Storage 模組管理：

- Conversation Data。
- Message Data。
- Memory Data。
- Outbox Data。
- Event Deduplication Data。

10. Bootstrap Module

負責組裝整個 SCAS 系統。

它將 AI Provider、Conversation Engine、Persona Manager、Storage、Platform Adapter、Sender Registry 與 Server State 整合起來。

這讓各模組不需要在彼此內部直接建立大量具體實作依賴。

---

## 🔄 訊息處理流程

以 Instagram 為例，一則訊息進入 SCAS 後，會經過以下流程：
```
Instagram User
      │
      ▼
Instagram Webhook
      │
      ▼
Signature Verification
      │
      ▼
Webhook Payload Parsing
      │
      ▼
Instagram Adapter
      │
      ▼
Event Deduplication
      │
      ▼
Conversation Engine
      │
      ├── Resolve Conversation
      │
      ├── Resolve Persona
      │
      ├── Load Conversation History
      │
      ├── Load Memory
      │
      ▼
AI Provider
      │
      ▼
AI Response
      │
      ▼
Storage
      │
      ▼
Transactional Outbox
      │
      ▼
Outbox Dispatcher
      │
      ▼
Sender Registry
      │
      ▼
Instagram Sender
      │
      ▼
Instagram Graph API
      │
      ▼
Instagram User
```
流程說明

1. Instagram 將事件傳送至 SCAS Webhook。
2. 系統驗證請求簽章。
3. Webhook 解析平台 Payload。
4. Adapter 將平台資料轉換為系統內部格式。
5. 系統檢查事件是否已經處理。
6. Conversation Engine 建立或取得對應對話。
7. 系統解析 Persona 並載入對話歷史與 Memory。
8. AI Provider 產生回覆。
9. 系統保存對話結果並建立 Outbox 訊息。
10. Outbox Dispatcher 背景取得待發送訊息。
11. Sender Registry 選擇對應平台發送器。
12. 平台發送器呼叫平台 API。

目前 Instagram Webhook 的 AI 推理與 Outbox 建立是在 Webhook 請求處理期間同步完成，訊息實際發送則交由背景 Dispatcher 處理。

---

## 🔌 平台適配器架構

SCAS 不將核心邏輯綁定於任何單一社交平台。

每個平台只需要實作自己的接入邏輯，再透過統一介面與 SCAS Core 溝通。

Platform Adapter 的主要職責

1. 接收平台事件。
2. 驗證平台請求。
3. 解析平台專屬 Payload。
4. 將平台資料轉換為 SCAS 統一訊息格式。
5. 提供平台所需的設定與帳號資訊。
6. 配合平台發送器完成訊息派送。

Platform Sender

Adapter 與 Sender 負責不同方向的工作：

元件| 主要職責
Platform Adapter| 將外部平台事件接入 SCAS。
Platform Sender| 將 SCAS 生成的訊息發送至外部平台。

這種分離可以避免接收邏輯與發送邏輯互相耦合。

未來可擴充的平台

- Instagram
- Telegram
- Discord
- LINE
- Matrix
- WeChat
- 其他支援訊息整合的社交平台

上述為架構擴充方向，並非代表所有平台目前都已完成實作。

---

## 🤖 AI Provider 架構

SCAS 使用 AI Provider Abstraction 隔離底層 AI 推理實作。

Conversation Engine 不需要直接操作 llama.cpp，也不需要知道 GGUF 模型的內部細節。

它只需要呼叫統一的 AI Provider 介面。

目前已實作的 Provider

llama.cpp Provider

- 透過本地 HTTP API 與 llama.cpp Server 溝通。
- 支援使用 GGUF 模型。
- 將 SCAS AI Request 轉換為 Provider 所需的請求格式。
- 將推理結果轉換回 SCAS AI Response。

Mock Provider

- 用於開發與測試。
- 不需要真正啟動模型推理服務。
- 可以在沒有實際 AI Provider 的情況下測試核心流程。

Provider Abstraction

          Conversation Engine
                   │
                   ▼
             AI Provider
                Trait
                   │
          ┌────────┴────────┐
          │                 │
      llama.cpp           Mock
       Provider          Provider
          │                 │
          ▼                 ▼
     Local HTTP API      Test Response
          │
          ▼
      GGUF Model

未來擴充方向

未來可以新增：

- 其他本地模型服務。
- 自架 AI Inference Server。
- 雲端 AI API。
- 其他符合 Provider Interface 的推理服務。

新增 Provider 的目標是盡可能不修改 Conversation Engine。

---

## 🧠 Conversation 與 Memory 隔離

SCAS 使用多個識別資訊區分不同對話：

platform
account_id
conversation_id
persona_id

這些資訊共同組成 Conversation 的識別範圍。

Conversation Isolation

例如：
```
Instagram
  │
  ├── Account A
  │     │
  │     ├── Conversation 001
  │     │       └── Memory 001
  │     │
  │     └── Conversation 002
  │             └── Memory 002
  │
  └── Account B
        │
        └── Conversation 003
                └── Memory 003
```
不同聊天室具有各自的上下文與記憶範圍。

即使兩個聊天室使用相同 Persona，也不代表它們會共用對話記憶。

設計目的

- 避免不同聊天室的私人資訊互相混用。
- 避免不同平台帳號之間的對話混淆。
- 支援多平台、多帳號與多 Persona。
- 讓同一套 SCAS Core 管理不同的對話環境。

這是 SCAS 的重要隔離設計之一。

---

## 🎭 Persona System

SCAS 將 AI 身份、人格與平台帳號設定分離。

每個 Persona 可以獨立定義：

- 名稱與身份。
- 人格描述。
- 語言設定。
- 行為規則。
- AI 身份揭露設定。
- 禁止冒充帳號主人的規則。
- Temperature。
- Max Tokens。
- 初次接觸時的開場訊息。

Persona 與 Account Binding

Persona 定義 AI 是誰，而 Account Configuration 決定某個平台帳號使用哪個 Persona。

             Persona Manager
                    │
             ┌──────┴──────┐
             │             │
        Persona A      Persona B
             │             │
             ▼             ▼
        Instagram      Instagram
         Account A     Account B

例如：

帳號模式| Persona| 行為定位
Owner Account| personal-assistant| 代表帳號提供者的 AI 助理模式。
NOVA Account| nova| 擁有獨立身份與人格的 AI。

實際行為仍由 Persona 規則與帳號模式設定決定。

Persona Configuration

Persona 使用 TOML 設定。

例如：
```
[profiles.nova]
name = "NOVA"
mode = "independent"

identity = "你是 NOVA，一個獨立運作的 AI 助理。"

personality = "理性、好奇、友善，喜歡探索技術與知識。"

language = "繁體中文"

disclose_ai_identity = true
never_impersonate_owner = true

temperature = 0.8
max_tokens = 256

rules = [
    "保持自己的身份與人格一致。",
    "不冒充開發者或使用者。",
    "不虛構現實經歷或未具備的能力。",
    "不確定的資訊應坦白說明。"
]

Opening Message

SCAS 也支援 Persona 的初次接觸開場訊息。
```
例如：
```
[profiles.nova.opening]
enabled = true

message = "你好！我是 NOVA，一個獨立運作的 AI。很高興認識你！"
```
開場訊息由 Persona 設定管理，並透過 Outbox 派送。

目前開場訊息採 Best-effort 設計，開場訊息的失敗或等待不應阻擋一般 AI 回覆。

Account Configuration Separation

目前使用不同設定檔管理 Persona 與平台帳號：

設定檔| 職責
"personas.toml"| 定義 Persona 身份、人格與規則。
"instagram_accounts.toml"| 管理 Instagram 帳號、Token 環境變數、Persona 與模式。
"account_personas.toml"| 提供通用平台帳號與 Persona 綁定設定。

Instagram 帳號的 Persona 直接由 Instagram Account Configuration 提供，不需要在通用帳號綁定表中重複設定。
當然，本系統不限制帳號/Persona數量

---

## 📦 Transactional Outbox

SCAS 使用 Transactional Outbox 管理 AI 生成後等待發送的訊息。

傳統程式可能在 AI 生成回覆後，直接呼叫平台 API。

如果當時網路中斷、平台 API 發生錯誤，或程式遇到暫時性問題，訊息可能無法正常送達。

SCAS 將訊息生成與實際派送分離。

Outbox 工作流程
```
      AI Response
           │
           ▼
      SQLite Storage
           │
           ▼
      Outbox Record
           │
           ▼
     Outbox Dispatcher
           │
           ▼
      Claim Pending
           │
           ▼
      Acquire Lease
           │
           ▼
      Sender Registry
           │
           ▼
      Platform Sender
           │
      ┌────┴─────┐
      │          │
   Success     Failure
      │          │
      ▼          ▼
   Mark Sent   Retry
```
主要功能

- 持久化待發送訊息。
- 背景派送程序。
- Pending 訊息管理。
- Claim 機制。
- Lease 管理。
- 派送狀態追蹤。
- 失敗重試。
- 訊息派送錯誤紀錄。
- Opening Message Best-effort 處理。

Best-effort Opening

Persona 開場訊息屬於初次接觸體驗，不應成為一般 AI 回覆的依賴條件。

因此，SCAS 特別處理 Opening Outbox 與一般 Assistant Reply 之間的派送關係。

即使 Opening 訊息尚未成功派送，一般 Assistant Reply 仍可以繼續進行派送。

這降低了開場訊息失敗對正常對話的影響。

---

## 🔁 事件去重與可靠性

社交平台可能因網路問題或平台重送機制，多次傳送相同 Webhook Event。

如果系統沒有識別重複事件，就可能對同一則訊息重複執行 AI 推理。

SCAS 在 Conversation Engine 與 Storage 層實作 Incoming Event Deduplication。

Event Deduplication
```
       Incoming Event
              │
              ▼
       Event Identifier
              │
              ▼
       Storage Event Claim
              │
         ┌────┴─────┐
         │          │
       New        Duplicate
         │          │
         ▼          ▼
   Continue AI    Skip Event
   Processing
```
主要目的：

- 識別已經處理過的事件。
- 避免重複事件再次進入 AI 推理流程。
- 降低平台重送造成的重複回覆。
- 將事件處理狀態納入 Storage 管理。

這是事件層級的去重機制，不代表外部平台訊息發送具備絕對 exactly-once 保證。

---

## 💾 資料儲存架構

SCAS 目前使用 SQLite 作為主要持久化儲存系統。

透過 Storage 模組將資料操作與 Conversation Engine 分離。

Storage 職責

模組| 職責
SQLite| 資料庫連線與初始化。
Conversation Store| 管理對話相關資料。
Message Store| 保存對話訊息。
Memory Store| 保存與讀取對話記憶。
Outbox Store| 管理待發送訊息與派送狀態。
Storage Key| 管理資料識別與 Key 結構。

儲存設計目標

- 對話資料持久化。
- Memory 持久化。
- Outbox 狀態持久化。
- 事件去重資料管理。
- 將資料庫操作與上層 AI 邏輯分離。

SQLite 資料庫由 SCAS 初始化流程建立，不需要下載開發者自己的私人資料庫。

---

## ⚙️ 設定檔與環境變數

SCAS 使用 TOML 管理主要系統設定，並使用環境變數提供敏感憑證。

主要設定檔

檔案| 用途
"config/app.toml"| 應用程式基本設定。
"config/ai.toml"| AI Provider 與模型相關設定。
"config/personas.toml"| Persona 定義。
"config/account_personas.toml"| 通用帳號 Persona 綁定。
"config/instagram_accounts.example.toml"| Instagram 帳號設定範例。
"config/instagram_accounts.toml"| 本機實際 Instagram 帳號設定，不納入 Git。
".env.example"| 環境變數範例。
".env"| 本機實際憑證設定，不納入 Git。

環境變數

目前 ".env.example" 包含：
```
INSTAGRAM_API_VERSION=your_api_version

INSTAGRAM_APP_SECRET=your_meta_app_secret

INSTAGRAM_NOVA_ACCESS_TOKEN=your_nova_access_token

INSTAGRAM_OWNER_ACCESS_TOKEN=your_owner_access_token

INSTAGRAM_WEBHOOK_VERIFY_TOKEN=your_webhook_verify_token
```
實際環境變數名稱與設定方式以專案中的範例檔及程式設定為準。

# 請勿將真實 Token、App Secret 或其他憑證提交至 Git。

---

## 🛠️ 技術組成

技術| 用途
Rust| 系統核心與模組實作。
Tokio| 非同步執行環境。
Axum| HTTP Server 與 Webhook。
SQLite| 持久化資料儲存。
rusqlite| SQLite 存取。
reqwest| HTTP Client 與平台 API 通訊。
llama.cpp| 本地 AI 推理。
GGUF| 本地模型格式。
TOML| 系統與 Persona 設定。
Cloudflare Tunnel| 開發與測試期間的 Webhook 公開入口。

---

## 📁 專案結構
```
SCAS/
│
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
│   │
│   ├── ai/
│   │   ├── providers/
│   │   │   ├── llama_cpp.rs
│   │   │   └── mock.rs
│   │   ├── factory.rs
│   │   ├── limited.rs
│   │   ├── message.rs
│   │   ├── provider.rs
│   │   ├── request.rs
│   │   └── response.rs
│   │
│   ├── config/
│   │   ├── ai.rs
│   │   ├── app.rs
│   │   ├── dispatcher.rs
│   │   ├── server.rs
│   │   └── storage.rs
│   │
│   ├── core/
│   │   ├── engine/
│   │   │   ├── conversation.rs
│   │   │   └── tests.rs
│   │   │
│   │   ├── memory/
│   │   │   ├── extractor.rs
│   │   │   └── manager.rs
│   │   │
│   │   ├── persona/
│   │   │   ├── manager.rs
│   │   │   ├── profile.rs
│   │   │   └── resolver.rs
│   │   │
│   │   └── message.rs
│   │
│   ├── platforms/
│   │   ├── instagram/
│   │   │   ├── accounts/
│   │   │   ├── adapter.rs
│   │   │   ├── config.rs
│   │   │   ├── sender.rs
│   │   │   ├── signature.rs
│   │   │   └── webhook.rs
│   │   │
│   │   ├── mock/
│   │   ├── adapter.rs
│   │   ├── registry.rs
│   │   ├── sender.rs
│   │   └── sender_registry.rs
│   │
│   ├── server/
│   │   ├── outbox_dispatcher.rs
│   │   ├── routes.rs
│   │   ├── state.rs
│   │   └── mod.rs
│   │
│   ├── storage/
│   │   ├── key.rs
│   │   ├── memory.rs
│   │   ├── message.rs
│   │   ├── outbox.rs
│   │   ├── sqlite.rs
│   │   └── store.rs
│   │
│   ├── bootstrap.rs
│   └── main.rs
│
├── .env.example
├── .gitignore
├── Cargo.toml
├── Cargo.lock
├── LICENSE
└── README.md
```
以上為主要模組示意，實際檔案以 Repository 為準。

---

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

# 請勿將 ".env" 或任何真實憑證提交至 Git。

3. 準備 AI Provider

目前已實作 llama.cpp Provider。

請自行準備：

- llama.cpp 執行環境。
- 支援的 GGUF 模型。
- 可供 SCAS 存取的本地 HTTP API。

確認 "config/ai.toml" 中的 Provider 設定與本地 AI Server 相符。

如果只想進行不依賴真實模型的開發測試，也可以使用 Mock Provider。

4. 準備 Instagram 帳號設定

複製範例：
```
cp config/instagram_accounts.example.toml \
   config/instagram_accounts.toml
```
填入自己的 Instagram 帳號 ID、Persona 與模式設定。

# Access Token 應透過環境變數提供，不要直接寫入公開設定檔。

5. 準備 Meta Webhook

使用 Instagram API 時，需要依照目前 Meta 官方文件完成：

- Meta Developer App 設定。
- Instagram API 權限與帳號設定。
- Webhook Callback URL。
- Webhook Verify Token。
- App Secret。
- Access Token。
- Webhook Event Subscription。

Webhook 必須使用可由 Meta 存取的 HTTPS 入口。

開發與測試期間可以使用 Cloudflare Tunnel。

6. 建置與啟動
```
cargo build --release

cargo run --release
```
SCAS 會依照設定啟動 HTTP Server，並初始化所需的 SQLite 儲存結構與背景派送程序。

實際啟動條件仍取決於 AI Provider、Meta 憑證、Webhook 與平台設定。

---

## 🔧 新增平台與 Provider

SCAS 的設計目標之一，是讓其他開發者能在不重新打造整套 AI Bot 的情況下擴充系統。

新增社交平台

新增平台時，主要需要處理：

1. 平台事件接收。
2. 平台簽章或請求驗證。
3. Payload 解析。
4. 平台訊息轉換。
5. Platform Adapter 實作。
6. Platform Sender 實作。
7. 平台帳號與憑證設定。
8. Registry 註冊與系統整合。

新增平台不應要求重新實作 Conversation Engine、Memory Manager 或 Persona Manager。

新增 AI Provider

新增 AI Provider 時，主要需要：

1. 實作 AI Provider Trait。
2. 處理 AI Request。
3. 將底層模型回應轉換為 AI Response。
4. 實作 Provider 所需設定。
5. 在 Factory 中加入對應建立邏輯。

只要遵守統一介面，就能讓 Conversation Engine 使用新的推理服務。

新增 Persona

新增 Persona 不需要修改 AI Core。

只需要建立新的 Persona Profile，定義身份、人格、規則與模型參數，再透過對應帳號設定使用即可。

---

## 🌍 跨平台設計

SCAS 的核心使用 Rust 建構，並避免將對話邏輯綁定於特定作業系統。

目前的設計目標是讓 Core、AI Provider Interface、Storage Interface 與 Platform Adapter 能夠盡可能共用。

未來預計探索：

- Linux
- Windows
- macOS
- Android / Termux

不同執行環境可能需要各自的部署、程序管理、檔案路徑、網路權限與依賴處理。

SCAS 不將 Android 或 Termux 視為唯一執行環境。

---

## 🗺️ 開發狀態

以下區分目前已完成的實作與未來擴充方向。

項目| 狀態
Rust Core| ✅ 已實作
AI Provider Abstraction| ✅ 已實作
llama.cpp Provider| ✅ 已實作
Mock Provider| ✅ 已實作
AI Provider Factory| ✅ 已實作
AI Provider 限流| ✅ 已實作
Conversation Engine| ✅ 已實作
Conversation-scoped Memory| ✅ 已實作
Memory Manager| ✅ 已實作
Memory Extraction| ✅ 已實作
Persona Manager| ✅ 已實作
Persona Resolver| ✅ 已實作
Multi-account Persona Configuration| ✅ 已實作
Platform Adapter Interface| ✅ 已實作
Platform Registry| ✅ 已實作
Sender Registry| ✅ 已實作
SQLite Storage| ✅ 已實作
Conversation / Message Storage| ✅ 已實作
Memory Storage| ✅ 已實作
Transactional Outbox| ✅ 已實作
Outbox Dispatcher| ✅ 已實作
Claim / Lease Management| ✅ 已實作
Failed Message Retry| ✅ 已實作
Incoming Event Deduplication| ✅ 已實作
Opening Message Best-effort| ✅ 已實作
Axum HTTP Server| ✅ 已實作
Instagram Adapter| ✅ 已實作
Instagram Webhook| ✅ 已整合測試
Instagram Signature Verification| ✅ 已驗證
Instagram 真實訊息接收| ✅ 已驗證
Instagram 真實訊息發送| ✅ 已驗證
Mock Platform| ✅ 已實作
Telegram Adapter| 🔜 未來擴充
Discord Adapter| 🔜 未來擴充
LINE Adapter| 🔜 未來擴充
Matrix Adapter| 🔜 未來擴充
WeChat Adapter| 🔜 未來擴充
其他作業系統完整驗證| 🔜 未來工作

---

## ⚠️ 已知限制與注意事項

SCAS 仍在持續開發中，以下事項需要留意：

1. 平台支援範圍

目前已完成 Instagram 的實際整合。

其他平台仍需要各自實作 Adapter、Sender、認證與 API 整合，不能直接視為已支援。

2. Webhook 處理方式

目前 Instagram Webhook 在驗證與解析後，會於請求處理期間執行對話與 AI 推理，再建立 Outbox 訊息。

因此，AI Provider 的回應時間可能影響 Webhook 請求處理時間。

未來可考慮引入持久化 Incoming Queue，進一步將事件接收與 AI 推理解耦。

3. 訊息派送語意

Transactional Outbox 提供持久化待發送資料、派送狀態管理與失敗重試。

但外部平台可能發生請求已送達、回應卻未成功取得等情況，因此目前不能保證跨平台訊息發送絕對 exactly-once。

4. 執行環境

目前已完成的主要實作以現有 Rust 專案環境為基礎。

Linux、Windows、macOS 與 Android / Termux 的完整部署與相容性仍需分別驗證。

5. AI Provider 依賴

使用 llama.cpp Provider 時，需要自行準備模型、推理服務與對應設定。

SCAS 本身不會自動附帶大型 GGUF 模型。

---

## 🔐 安全注意事項

- 不要公開 ".env"。
- 不要公開 Instagram Access Token。
- 不要公開 Meta App Secret。
- 不要將私人 SQLite 資料庫提交至 Git。
- 不要將本機 AI 模型或建置產物誤加入公開 Repository。
- 對外公開 Webhook 時，應使用 HTTPS。
- 必須驗證平台 Webhook 簽章。
- Token 應透過環境變數或適當的秘密管理方式提供。
- 正式部署前，應依照平台官方文件確認 API 權限、版本與使用限制。
- 建議使用獨立 Persona，清楚揭露 AI 身份。
- 不應讓 AI 冒充帳號主人或虛構自身能力。

---

## 🔭 未來方向

SCAS 的長期目標是建立一套可由不同開發者擴充的平台型 Social AI Agent Framework。

未來可能探索：

- 更多社交平台 Adapter。
- 更多本地與雲端 AI Provider。
- 更完整的 Incoming Event Queue。
- 更進階的 Memory 管理。
- 更完整的 Persona 管理能力。
- 更多資料庫與 Storage Backend。
- 不同作業系統的部署支援。
- 更完整的部署與監控工具。
- 更完善的錯誤處理與可靠性測試。

這些都是未來擴充方向，不代表目前已經全部實作。

---

## 📜 授權條款

本專案採用 Apache License 2.0。

詳細條款請參閱 "LICENSE" (LICENSE)。

---

## ⭐ 參與與擴充

如果你對以下領域有興趣，歡迎探索 SCAS：

- Rust 系統開發。
- AI Agent 架構。
- 本地 AI 與 GGUF 模型。
- 社交平台 API 整合。
- Webhook 系統。
- 對話記憶與 Persona。
- 模組化系統架構。
- 開源軟體開發。

歡迎依照專案授權探索、使用與擴充。

---


## 🏆 Ecosystem & Showcase — 生態合作與展示 ✨ 官方特邀入駐 / Featured Showcase

- 本專進駐由 熾光時代、香港科技大學（廣州）、紫金山實驗室、國際AI算力協會 等機構協辦的 Agent2048 全球智能體大賽平台。

- 官方網站：https://agent2048.com/zh

- 專案網址：https://agent2048.com/zh/projects/uvassb1qvrk6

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

Human-directed Development · AI-assisted Engineering
