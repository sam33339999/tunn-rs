# Product Requirements Document (PRD)
## Rust SSH Tunnel Service

**版本**: 2.0  
**日期**: 2026-02-10  
**負責人**: Ya-Hsin  

---

## 📋 目錄

1. [產品概述](#1-產品概述)
2. [目標用戶](#2-目標用戶)
3. [核心功能](#3-核心功能)
4. [技術架構](#4-技術架構)
5. [Tunnel 運行時模型](#5-tunnel-運行時模型)
6. [安全機制](#6-安全機制)
7. [資料庫設計](#7-資料庫設計)
8. [API 規格](#8-api-規格)
9. [用戶流程](#9-用戶流程)
10. [非功能需求](#10-非功能需求)
11. [開發階段](#11-開發階段)
12. [成功指標](#12-成功指標)

---

## 1. 產品概述

### 1.1 產品簡介

一個使用 Rust 開發的 SSH Tunnel 服務，讓開發者可以將本地開發環境安全地暴露到公網，類似 ngrok、Tunnl.gg 等服務。

### 1.2 核心價值主張

- **安全性優先**: Token + SSH Key 雙重驗證 + 多層速率限制 + 釣魚攔截
- **高性能**: Rust 實作 + LRU Cache + Token Bucket 速率控制，低延遲轉發
- **自定義域名**: 支援指定或隨機產生 subdomain，自動 SSL/HTTPS
- **團隊協作**: 多 SSH Key 授權機制
- **WebSocket 原生支援**: 自動偵測並升級 WebSocket 連線
- **內建監控**: JSON 格式即時統計，無需額外部署
- **開源友善**: 純 Rust 生態，易於自架部署

### 1.3 產品定位

**目標**: 成為開發者友善、高性能、可自架的 SSH Tunnel 解決方案

**競品對比**:

| 特性 | 本產品 | ngrok | Tunnl.gg | Cloudflare Tunnel |
|------|--------|-------|----------|-------------------|
| 自定義域名 | ✅ | 付費 | ✅ | ✅ |
| 多 Key 支援 | ✅ | ❌ | ❌ | ❌ |
| 自架部署 | ✅ | ❌ | ❌ | ❌ |
| 開源 | ✅ | ❌ | ❌ | ❌ |
| 自動 SSL | ✅ (Let's Encrypt 萬用證書) | ✅ | ✅ | ✅ |
| WebSocket | ✅ (自動偵測) | ✅ | ✅ | ✅ |
| 內建監控 | ✅ (JSON API) | 付費 | ❌ | ✅ |
| 速率限制 (可配置) | ✅ (每 subdomain 可調) | 付費 | ❌ | ✅ |
| 釣魚防護 | ✅ (攔截頁面) | ❌ | ❌ | ❌ |
| 價格 | 免費/自架 | 付費 | 免費 | 免費 |

---

## 2. 目標用戶

### 2.1 主要用戶群

#### Persona 1: 全端開發者 Alex
- **背景**: 3 年經驗，經常需要展示本地開發環境給客戶
- **痛點**: ngrok 免費版 URL 每次都變，付費版太貴
- **需求**: 固定 subdomain + 便宜/免費
- **使用場景**: 展示 MVP 給客戶、Webhook 測試（LINE, Stripe）、暫時分享開發環境

#### Persona 2: DevOps 工程師 Sarah
- **背景**: 5 年經驗，管理多個團隊的開發環境
- **痛點**: 需要為每個專案建立 tunnel，管理困難
- **需求**: 團隊共享、權限管理、穩定性、監控
- **使用場景**: CI/CD pipeline 測試、多環境部署（dev/staging）、團隊協作開發

#### Persona 3: 獨立開發者 Chen
- **背景**: Side project 創業者
- **痛點**: 預算有限，不想依賴第三方服務
- **需求**: 可自架、成本低、掌控性高
- **使用場景**: 自架服務降低成本、完全掌控資料、客製化需求

### 2.2 非目標用戶

- 企業級用戶（需要 SLA、24/7 support）
- 長期生產環境使用（tunnel 應該是開發/測試用）
- 大流量場景（>10Gbps）

---

## 3. 核心功能

### 3.1 功能總覽

#### P0 功能（MVP 必備）

| 編號 | 功能 | 描述 |
|------|------|------|
| F1 | SSH Tunnel 管理 | 建立/刪除 tunnel，自定義或隨機 subdomain |
| F2 | SSH Key 認證 | 使用者自行提供 SSH Public Key，服務僅做授權驗證 |
| F3 | Token 驗證 | 每個 tunnel 唯一 secret token，SSH 連線時透過 username 傳遞 |
| F4 | 流量轉發 | HTTP/HTTPS 請求透過 SSH tunnel 轉發到本地服務 |
| F5 | WebSocket 支援 | 自動偵測 `Upgrade: websocket` 標頭並升級連線 |
| F6 | 自動 SSL/HTTPS | Let's Encrypt 萬用證書，所有流量走 HTTPS |
| F7 | 速率限制 | Token Bucket 演算法，每 subdomain 可配置 req/s |
| F8 | 安全防護 | IP 封鎖、連線限制、安全標頭、釣魚攔截頁面 |
| F9 | 持久化儲存 | PostgreSQL 儲存 tunnel 配置，LRU Cache 加速查詢 |
| F10 | 自動清理 | 閒置超時 / 最大存活時間自動銷毀 tunnel |

#### P1 功能（V1.1）

| 編號 | 功能 | 描述 |
|------|------|------|
| F11 | 多 Key 授權 | 一個 tunnel 可授權多把 SSH Key，團隊成員各自使用自己的 Key |
| F12 | 內建監控統計 | JSON 格式即時統計（連線數、流量、錯誤率） |
| F13 | Web UI | Dashboard 顯示所有 tunnel，視覺化管理 |
| F14 | Token 輪換 | 支援 rotate token，舊 token 立即失效 |

#### P2 功能（V1.2+）

| 編號 | 功能 | 描述 |
|------|------|------|
| F15 | 自定義域名 (CNAME) | 使用者自己的域名指向 tunnel |
| F16 | 進階監控 | Real-time 流量圖表、錯誤率監控、Webhook 通知 |
| F17 | CLI 工具 | 命令列管理 tunnel、快速連線指令 |

---

### 3.2 功能詳述

#### F1: SSH Tunnel 管理

建立/刪除 tunnel，支援：
- **自定義 subdomain**: 例如 `api.yourdomain.com`
- **隨機產生 subdomain**: 格式 `{adjective}-{noun}-{8位hex}`，例如 `happy-tiger-a1b2c3d4`

隨機 subdomain 的組合空間：32 個形容詞 × 32 個名詞 × 2³² hex 組合 ≈ **4.4 兆種可能**，極低碰撞率。

所有 subdomain 輸入均經過白名單正則驗證，防止注入攻擊。

#### F5: WebSocket 支援

伺服器自動偵測 HTTP 請求中的 `Upgrade: websocket` 標頭，透明地將連線升級為 WebSocket 並在 tunnel 中雙向轉發。開發者無需額外配置。

```
Client WebSocket → Reverse Proxy → SSH Tunnel → Local WebSocket Server
          ↕              ↕              ↕                ↕
      (wss://)      (SSL term)    (binary relay)    (ws://localhost)
```

#### F6: 自動 SSL/HTTPS

使用 Let's Encrypt 的萬用證書（`*.yourdomain.com`）：
- 所有 subdomain 自動獲得 HTTPS
- SSL termination 在 Reverse Proxy 層完成（Caddy 2 內建支援）
- 證書自動續期，零維護

#### F7: 速率限制（Token Bucket）

每個 tunnel 獨立的速率限制器，使用 Token Bucket 演算法：

```
預設配額: 10 requests/second (可覆寫)

Token Bucket 運作方式:
├─ 桶容量 (burst): 預設 20 tokens
├─ 補充速率 (rate): 預設 10 tokens/second
├─ 每次請求消耗 1 token
├─ 桶空時: 回傳 429 Too Many Requests
└─ 可依 subdomain 個別設定覆寫
```

**Per-Subdomain 速率覆寫**: 特定 subdomain 可設定高於預設的速率上限，適用於高流量展示或壓力測試場景。透過 API 或設定檔指定：

```json
{
  "subdomain": "api-demo",
  "rate_limit": {
    "requests_per_second": 100,
    "burst": 200
  }
}
```

#### F8: 安全防護（多層）

詳見 [§6 安全機制](#6-安全機制)。

#### F10: 自動清理

Tunnel 生命週期管理：
- **閒置超時**: 無流量超過 2 小時 → 自動銷毀
- **最大存活時間**: 建立後超過 24 小時 → 自動銷毀
- **清理流程**: 斷開 SSH 連線 → 釋放內部 TCP listener → 從 map 移除 → 更新 DB 狀態

---

## 4. 技術架構

### 4.1 系統架構圖

```
┌─────────────────────────────────────────────────────────────────┐
│                          Internet                               │
└──────────────────┬──────────────────────────────────────────────┘
                   │ HTTPS (wss:// 自動升級)
                   ▼
┌─────────────────────────────────────────────────────────────────┐
│            Reverse Proxy (Caddy 2)                              │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  • SSL Termination (Let's Encrypt wildcard *.domain.com)  │  │
│  │  • *.yourdomain.com → SSH Server                          │  │
│  │  • api.yourdomain.com → Web API                           │  │
│  │  • 安全標頭注入 (HSTS, CSP, X-Frame-Options, etc.)        │  │
│  └───────────────────────────────────────────────────────────┘  │
└──────────────────┬──────────────────────────────────────────────┘
                   │
          ┌────────┼────────────────┐
          │        │                │
          ▼        ▼                ▼
┌──────────────┐ ┌──────────────┐ ┌──────────────┐
│   Web API    │ │  SSH Server  │ │  Admin UI    │
│   (Axum)     │ │  (Russh)     │ │  (HTMX)     │
│   :3000      │ │  :2222       │ │  :3000      │
└──────┬───────┘ └──────┬───────┘ └──────────────┘
       │                │
       ▼                ▼
┌─────────────────────────────────────────────────────────────────┐
│                    Application Layer                             │
│                                                                 │
│  ┌──────────────┐  ┌──────────────┐  ┌───────────────────────┐ │
│  │ Tunnel Mgr   │  │  Auth Layer  │  │ Rate Limit Engine     │ │
│  │              │  │              │  │ (Token Bucket / IP)   │ │
│  └──────┬───────┘  └──────┬───────┘  └───────────┬───────────┘ │
│         │                 │                      │             │
│  ┌──────▼─────────────────▼──────────────────────▼───────────┐ │
│  │          Thread-Safe Tunnel Registry                       │ │
│  │          Arc<RwLock<HashMap<String, Tunnel>>>               │ │
│  │                                                            │ │
│  │  每個 Tunnel 物件包含:                                      │ │
│  │  ├─ 內部 TCP Listener (127.0.0.1:隨機port)                 │ │
│  │  ├─ 速率限制器 (Token Bucket, 可覆寫 req/s)                 │ │
│  │  ├─ 活動追蹤 (last_activity, created_at)                   │ │
│  │  └─ SSH 連線參考 (用於強制斷開)                              │ │
│  └──────┬─────────────────────────────────────────────────────┘ │
│         │                                                       │
│  ┌──────▼─────────────────────────────────────────────────────┐ │
│  │          LRU Cache (Moka)                                  │ │
│  │  • Tunnel configs         10K entries, 5min TTL            │ │
│  │  • SSH Key fingerprints                                    │ │
│  │  • Rate limit overrides                                    │ │
│  └──────┬─────────────────────────────────────────────────────┘ │
└─────────┼───────────────────────────────────────────────────────┘
          │
          ▼
┌─────────────────────────────────────────────────────────────────┐
│                    PostgreSQL 14+                                │
│  users │ tunnels │ tunnel_authorized_keys                       │
│  connection_logs │ traffic_stats │ rate_limit_overrides          │
└─────────────────────────────────────────────────────────────────┘
```

### 4.2 技術棧

**Backend**

| 層級 | 技術 | 說明 |
|------|------|------|
| 語言 | Rust 1.75+ | 系統語言，記憶體安全 |
| Runtime | Tokio | Async runtime |
| Web Framework | Axum 0.7 | 高性能 HTTP 框架 |
| SSH Server | Russh 0.45 | 純 Rust SSH 實作 |
| Database | PostgreSQL 14+ | 主要持久化儲存 |
| ORM | SQLx 0.8 | 編譯時 SQL 檢查 |
| Cache | Moka 0.12 | In-memory LRU，thread-safe |
| SSL | Caddy 2 / Let's Encrypt | 自動萬用證書 |
| 速率限制 | governor 0.6 | Token Bucket 實作 |

**Frontend (P1)**

| 技術 | 說明 |
|------|------|
| HTML + HTMX | 伺服器驅動 UI |
| Tailwind CSS | 樣式框架 |
| Lucide Icons | 圖示庫 |

**Infrastructure**

| 技術 | 說明 |
|------|------|
| Docker + Docker Compose | 容器化部署 |
| Caddy 2 | Reverse Proxy + 自動 SSL |
| Prometheus + Grafana (P2) | 監控可視化 |

### 4.3 核心模組結構

```
tunnel-service/
├── src/
│   ├── main.rs                  // 啟動 SSH + Web server
│   ├── config.rs                // 配置管理（含 rate limit defaults）
│   ├── error.rs                 // 統一錯誤定義
│   │
│   ├── db/
│   │   ├── mod.rs
│   │   ├── models.rs            // Tunnel, User, AuthorizedKey, RateLimitOverride
│   │   ├── queries.rs           // CRUD operations
│   │   └── migrations/          // SQLx migrations
│   │
│   ├── cache/
│   │   ├── mod.rs
│   │   └── tunnel_cache.rs      // Moka LRU cache
│   │
│   ├── tunnel/
│   │   ├── mod.rs
│   │   ├── registry.rs          // Thread-safe HashMap<String, Tunnel>
│   │   ├── model.rs             // Tunnel 物件定義（listener, rate limiter, activity）
│   │   └── cleaner.rs           // 超時清理 background task
│   │
│   ├── ratelimit/
│   │   ├── mod.rs
│   │   ├── token_bucket.rs      // Per-tunnel Token Bucket
│   │   ├── ip_blocker.rs        // IP 違規封鎖
│   │   └── overrides.rs         // Per-subdomain 速率覆寫
│   │
│   ├── ssh/
│   │   ├── mod.rs
│   │   ├── server.rs            // Russh server setup
│   │   ├── handler.rs           // Auth + forward logic
│   │   ├── tunnel.rs            // Reverse tunnel (tcpip_forward)
│   │   └── websocket.rs         // WebSocket 偵測 & 升級
│   │
│   ├── web/
│   │   ├── mod.rs
│   │   ├── routes.rs            // Axum routes
│   │   ├── handlers/
│   │   │   ├── tunnels.rs       // CRUD endpoints
│   │   │   ├── keys.rs          // Key management
│   │   │   ├── auth.rs          // User auth
│   │   │   ├── stats.rs         // 監控統計 endpoints
│   │   │   └── rate_limits.rs   // 速率覆寫管理
│   │   ├── middleware/
│   │   │   ├── auth.rs          // JWT auth
│   │   │   ├── security.rs      // 安全標頭注入
│   │   │   └── phishing.rs      // 釣魚攔截頁面
│   │   └── interstitial/
│   │       └── warning.html     // 首次訪問警告頁面模板
│   │
│   └── services/
│       ├── mod.rs
│       ├── tunnel_service.rs
│       ├── key_service.rs
│       └── stats_service.rs     // 統計資料收集 & 聚合
```

---

## 5. Tunnel 運行時模型

### 5.1 Tunnel Registry

伺服器維護一個 thread-safe 的 Tunnel Registry，將子網域對應到運行中的 Tunnel 物件：

```rust
/// 全域 Tunnel 註冊表
pub struct TunnelRegistry {
    inner: Arc<RwLock<HashMap<String, Arc<Tunnel>>>>,
    max_tunnels: u32, // 全域上限, 預設 1000
}

/// 單一 Tunnel 物件
pub struct Tunnel {
    // === 基本資訊 ===
    pub subdomain: String,
    pub secret_token: String,

    // === 內部 TCP Listener ===
    /// 綁定在 127.0.0.1:隨機port，接收 Reverse Proxy 轉發的流量
    pub local_listener: TcpListener,
    pub local_port: u16,

    // === 速率限制器 ===
    /// Token Bucket 演算法，預設 10 req/s, burst 20
    /// 可透過 rate_limit_overrides 表覆寫
    pub rate_limiter: RateLimiter,

    // === 活動追蹤 ===
    pub created_at: Instant,
    pub last_activity: Arc<AtomicInstant>, // 原子操作，無鎖更新

    // === SSH 連線參考 ===
    /// 用於強制斷開（key revoke 或超時清理時）
    pub ssh_handle: Option<Arc<SshConnectionHandle>>,

    // === 統計 ===
    pub stats: Arc<TunnelStats>,
}

/// 即時統計
pub struct TunnelStats {
    pub total_requests: AtomicU64,
    pub total_bytes_in: AtomicU64,
    pub total_bytes_out: AtomicU64,
    pub active_connections: AtomicU32,
    pub error_count: AtomicU64,
    pub websocket_upgrades: AtomicU64,
}
```

### 5.2 Tunnel 生命週期

```
建立 (Create)
    │
    ▼
┌──────────────────────────────────────────────────────┐
│  1. 驗證 subdomain 可用性                              │
│  2. 產生 secret_token (64 chars hex)                  │
│  3. 寫入 PostgreSQL                                    │
│  4. 初始化 Token Bucket 速率限制器                      │
│  5. 載入速率覆寫設定 (如有)                             │
│  6. 註冊到 TunnelRegistry                              │
│  7. 更新 Reverse Proxy 路由 (Caddy API)                │
└──────────────────────────────────────────────────────┘
    │
    ▼
運行中 (Active) ← SSH 連線建立
    │
    ├─ 每次請求: 更新 last_activity, 累加 stats
    ├─ Token Bucket 消耗 token → 超限回傳 429
    │
    ▼
銷毀觸發條件 (任一):
    ├─ 使用者主動刪除
    ├─ 閒置超時 (last_activity > 2 小時前)
    ├─ 最大存活超時 (created_at > 24 小時前)
    └─ 管理員強制移除
    │
    ▼
┌──────────────────────────────────────────────────────┐
│  1. 斷開 SSH 連線 (透過 ssh_handle)                    │
│  2. 關閉內部 TCP Listener                              │
│  3. 從 TunnelRegistry 移除                             │
│  4. 更新 DB 狀態為 deleted                             │
│  5. 寫入連線日誌                                       │
│  6. Invalidate cache                                  │
└──────────────────────────────────────────────────────┘
```

### 5.3 清理排程

```rust
/// 背景清理任務，每 60 秒掃描一次
async fn cleanup_loop(registry: TunnelRegistry) {
    let mut interval = tokio::time::interval(Duration::from_secs(60));
    loop {
        interval.tick().await;
        let now = Instant::now();
        let to_remove: Vec<String> = registry.read().iter()
            .filter(|(_, t)| {
                let idle = now - t.last_activity.load() > Duration::from_secs(7200);  // 2hr
                let expired = now - t.created_at > Duration::from_secs(86400);         // 24hr
                idle || expired
            })
            .map(|(subdomain, _)| subdomain.clone())
            .collect();

        for subdomain in to_remove {
            registry.remove(&subdomain).await; // 觸發完整銷毀流程
        }
    }
}
```

---

## 6. 安全機制

### 6.1 認證：三層驗證

```
Layer 1: SSH Public Key Authentication
├─ Client 必須持有對應的 Private Key
├─ Server 驗證 Public Key Fingerprint
└─ 防止未授權 SSH 連線

Layer 2: Token Verification
├─ Username 必須包含正確的 secret_token
├─ Format: subdomain:token
└─ 防止佔用他人 subdomain

Layer 3: Authorization Check
├─ Fingerprint 必須在 authorized_keys 列表中
├─ 關聯到正確的 tunnel_id
└─ 防止竊取 token 後的濫用
```

### 6.2 防護：多層安全策略

| 防護機制 | 實作方式 | 預設值 |
|----------|----------|--------|
| **速率限制** | Token Bucket 演算法，每 tunnel 獨立 | 10 req/s, burst 20 |
| **速率覆寫** | 指定 subdomain 可設定更高 req/s | 由管理員/owner 設定 |
| **IP 封鎖** | 違規計數器，超過閾值自動封鎖 | 10 次違規 → 封鎖 1 小時 |
| **連線限制 (Per-IP)** | 同一 IP 最多建立的 tunnel 數 | 3 個 tunnel |
| **連線限制 (Per-IP/min)** | 同一 IP 每分鐘最多新連線數 | 10 個新連線 |
| **全域限制** | 伺服器最多承載的 tunnel 總數 | 1000 個 tunnel |
| **釣魚攔截** | 瀏覽器首次訪問 subdomain 時顯示警告頁面 | 啟用（可配置） |
| **閒置超時** | 無流量自動銷毀 tunnel | 2 小時 |
| **最大存活** | 超過最大存活時間自動銷毀 | 24 小時 |
| **安全標頭** | 所有回應注入安全 HTTP 標頭 | 見下方 |

### 6.3 安全標頭

所有經由 tunnel 轉發的回應，在 Reverse Proxy 層注入以下安全標頭：

```
Strict-Transport-Security: max-age=63072000; includeSubDomains; preload
X-Content-Type-Options: nosniff
X-Frame-Options: SAMEORIGIN
X-XSS-Protection: 1; mode=block
Referrer-Policy: strict-origin-when-cross-origin
Content-Security-Policy: default-src 'self'
Permissions-Policy: camera=(), microphone=(), geolocation=()
```

> 注意：CSP 標頭可能與使用者本地服務衝突，可在 tunnel 設定中關閉或自訂（P1 功能）。

### 6.4 釣魚攔截頁面

當瀏覽器首次訪問某個 subdomain 時（透過 cookie 判斷是否首次），顯示警告攔截頁面：

```
┌─────────────────────────────────────────────┐
│  ⚠️  安全提醒                                │
│                                             │
│  你即將訪問由開發者建立的 tunnel:              │
│  https://api-demo.yourdomain.com            │
│                                             │
│  此服務由第三方開發者提供，                    │
│  請勿在此輸入任何敏感資訊。                    │
│                                             │
│        [ 我了解，繼續訪問 ]                   │
│                                             │
│  Powered by YourTunnelService               │
└─────────────────────────────────────────────┘
```

用戶確認後設定 cookie（有效期與 tunnel 相同），後續訪問不再顯示。

### 6.5 速率限制：Token Bucket 詳解

```rust
use governor::{Quota, RateLimiter as Governor, clock::DefaultClock, state::keyed::DefaultKeyedStateStore};

/// 每個 Tunnel 獨立的速率限制器
pub struct TunnelRateLimiter {
    /// 預設配額
    default_quota: Quota,
    /// Per-subdomain 覆寫配額
    overrides: Arc<RwLock<HashMap<String, Quota>>>,
    /// IP 級別速率限制
    ip_limiter: Governor<String, DefaultKeyedStateStore<String>, DefaultClock>,
}

impl TunnelRateLimiter {
    /// 檢查請求是否允許通過
    pub fn check(&self, subdomain: &str, client_ip: &str) -> RateLimitResult {
        // 1. 檢查 IP 是否被封鎖
        if self.is_ip_blocked(client_ip) {
            return RateLimitResult::Blocked { retry_after: self.block_remaining(client_ip) };
        }

        // 2. 取得該 subdomain 的配額 (覆寫 or 預設)
        let quota = self.overrides.read()
            .get(subdomain)
            .cloned()
            .unwrap_or(self.default_quota);

        // 3. Token Bucket 檢查
        match self.consume_token(subdomain, &quota) {
            Ok(()) => RateLimitResult::Allowed,
            Err(wait) => {
                self.record_violation(client_ip);
                RateLimitResult::Limited { retry_after: wait }
            }
        }
    }
}
```

**429 回應格式**:
```json
{
  "error": {
    "code": "RATE_LIMITED",
    "message": "Too many requests",
    "retry_after_ms": 150,
    "limit": {
      "requests_per_second": 10,
      "burst": 20
    }
  }
}
```

### 6.6 攻擊防護場景

#### 場景 1: 暴力破解 Token

Token 長度 64 chars hex（256 bits entropy），2²⁵⁶ 種可能性，暴力破解不可行。加上 IP 級速率限制（10 次失敗 → 封鎖 1 小時），有效阻止嘗試。

#### 場景 2: Token 洩漏

提供 Token Rotation API（P1），立即失效舊 token、產生新 token。建議使用者將 token 存放在環境變數，避免 commit 到版本控制。

#### 場景 3: DDoS

多層防護：Caddy 層 rate limiting → IP 封鎖 → Per-tunnel Token Bucket → 全域 tunnel 數量上限。Infrastructure 層可加掛 Cloudflare 等 CDN 防護。

#### 場景 4: SSH Key 管理安全

- Server 僅儲存 Public Key 與 Fingerprint，不儲存使用者 Private Key
- 使用者自行管理本地 private key（建議使用既有 `~/.ssh/id_ed25519`）
- 授權變更透過 `POST /tunnels/:subdomain/keys` / `DELETE /tunnels/:subdomain/keys/:key_id`
- 日誌脫敏：token 僅記錄前 8 字元

---

## 7. 資料庫設計

### 7.1 Schema 定義

```sql
-- =========================================
-- 用戶表
-- =========================================
CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email VARCHAR(255) UNIQUE NOT NULL,
    username VARCHAR(100) UNIQUE NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW()
);

-- =========================================
-- Tunnel 表
-- =========================================
CREATE TABLE tunnels (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    subdomain VARCHAR(255) UNIQUE NOT NULL,
    secret_token VARCHAR(64) NOT NULL,
    status VARCHAR(20) DEFAULT 'active',  -- active, paused, deleted

    -- 速率限制設定 (NULL = 使用全域預設)
    rate_limit_rps INTEGER,         -- 覆寫 requests_per_second
    rate_limit_burst INTEGER,       -- 覆寫 burst size

    -- 清理設定 (NULL = 使用全域預設)
    idle_timeout_secs INTEGER,      -- 覆寫閒置超時 (預設 7200)
    max_lifetime_secs INTEGER,      -- 覆寫最大存活 (預設 86400)

    created_at TIMESTAMPTZ DEFAULT NOW(),
    updated_at TIMESTAMPTZ DEFAULT NOW(),
    last_connected_at TIMESTAMPTZ,

    CONSTRAINT subdomain_format CHECK (
        subdomain ~* '^[a-z0-9]([a-z0-9-]*[a-z0-9])?$'
    ),
    CONSTRAINT subdomain_length CHECK (
        length(subdomain) BETWEEN 3 AND 63
    ),
    CONSTRAINT token_length CHECK (length(secret_token) = 64),
    CONSTRAINT rate_limit_positive CHECK (
        (rate_limit_rps IS NULL OR rate_limit_rps > 0) AND
        (rate_limit_burst IS NULL OR rate_limit_burst > 0)
    )
);

-- =========================================
-- 授權的 SSH Keys
-- =========================================
CREATE TABLE tunnel_authorized_keys (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tunnel_id UUID NOT NULL REFERENCES tunnels(id) ON DELETE CASCADE,
    key_name VARCHAR(100) NOT NULL,
    ssh_public_key TEXT NOT NULL,
    fingerprint VARCHAR(64) NOT NULL,
    is_owner BOOLEAN DEFAULT false,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    last_used_at TIMESTAMPTZ,

    UNIQUE(tunnel_id, fingerprint),
    CONSTRAINT key_name_length CHECK (length(key_name) BETWEEN 1 AND 100)
);

-- =========================================
-- 連線日誌
-- =========================================
CREATE TABLE connection_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tunnel_id UUID NOT NULL REFERENCES tunnels(id) ON DELETE CASCADE,
    key_fingerprint VARCHAR(64) NOT NULL,
    connected_at TIMESTAMPTZ DEFAULT NOW(),
    disconnected_at TIMESTAMPTZ,
    client_ip INET,
    bytes_sent BIGINT DEFAULT 0,
    bytes_received BIGINT DEFAULT 0
);

-- =========================================
-- 流量統計 (每日聚合)
-- =========================================
CREATE TABLE traffic_stats (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tunnel_id UUID NOT NULL REFERENCES tunnels(id) ON DELETE CASCADE,
    date DATE NOT NULL,
    request_count BIGINT DEFAULT 0,
    bytes_transferred BIGINT DEFAULT 0,
    error_count BIGINT DEFAULT 0,
    websocket_upgrades BIGINT DEFAULT 0,
    unique_ips JSONB DEFAULT '[]',

    UNIQUE(tunnel_id, date)
);

-- =========================================
-- IP 封鎖記錄
-- =========================================
CREATE TABLE ip_blocks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    ip_address INET NOT NULL,
    reason VARCHAR(255) NOT NULL,
    violation_count INTEGER DEFAULT 0,
    blocked_at TIMESTAMPTZ DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT unique_active_block UNIQUE (ip_address)
);

-- =========================================
-- Subdomain 保留字
-- =========================================
CREATE TABLE reserved_subdomains (
    subdomain VARCHAR(255) PRIMARY KEY,
    reason VARCHAR(255) NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- 預設保留字
INSERT INTO reserved_subdomains (subdomain, reason) VALUES
    ('api', 'system'),
    ('www', 'system'),
    ('admin', 'system'),
    ('dashboard', 'system'),
    ('status', 'system'),
    ('health', 'system'),
    ('metrics', 'system'),
    ('stats', 'system');

-- =========================================
-- Indexes
-- =========================================
CREATE INDEX idx_tunnels_owner ON tunnels(owner_id);
CREATE INDEX idx_tunnels_subdomain ON tunnels(subdomain) WHERE status = 'active';
CREATE INDEX idx_tunnels_status ON tunnels(status);
CREATE INDEX idx_authorized_keys_tunnel ON tunnel_authorized_keys(tunnel_id);
CREATE INDEX idx_authorized_keys_fingerprint ON tunnel_authorized_keys(fingerprint);
CREATE INDEX idx_connection_logs_tunnel_time ON connection_logs(tunnel_id, connected_at DESC);
CREATE INDEX idx_traffic_stats_tunnel_date ON traffic_stats(tunnel_id, date DESC);
CREATE INDEX idx_ip_blocks_expires ON ip_blocks(expires_at) WHERE expires_at > NOW();
```

### 7.2 資料關係圖

```
users (1) ──────── (N) tunnels
                        │
                   ┌────┴─────┐
                   │          │
              (N)  │     (N)  │
  tunnel_authorized_keys   connection_logs
                              │
                         (N)  │
                        traffic_stats

ip_blocks (獨立表，不關聯 tunnel)
reserved_subdomains (獨立表)
```

---

## 8. API 規格

### 8.1 RESTful API

**Base URL**: `https://api.yourdomain.com/v1`

#### 認證

所有 API 需要 JWT token（除了註冊/登入）：

```http
Authorization: Bearer <jwt_token>
```

---

#### Auth Endpoints

**POST /auth/register** — 註冊新用戶

Request:
```json
{
  "email": "user@example.com",
  "username": "developer",
  "password": "SecurePass123!"
}
```

Response `201 Created`:
```json
{
  "id": "550e8400-e29b-41d4-a716-446655440000",
  "email": "user@example.com",
  "username": "developer",
  "token": "eyJhbGciOiJIUzI1NiIs..."
}
```

---

**POST /auth/login** — 用戶登入

Request:
```json
{
  "email": "user@example.com",
  "password": "SecurePass123!"
}
```

Response `200 OK`:
```json
{
  "token": "eyJhbGciOiJIUzI1NiIs...",
  "user": {
    "id": "550e8400-e29b-41d4-a716-446655440000",
    "email": "user@example.com",
    "username": "developer"
  }
}
```

---

#### Tunnel Endpoints

**POST /tunnels** — 建立新 tunnel

Request:
```json
{
  "subdomain": "api-demo",       // optional, 留空則隨機產生
  "rate_limit": {                 // optional, 覆寫預設速率限制
    "requests_per_second": 50,
    "burst": 100
  },
  "idle_timeout_secs": 14400,    // optional, 覆寫閒置超時 (4hr)
  "max_lifetime_secs": 172800    // optional, 覆寫最大存活 (48hr)
}
```

Response `201 Created`:
```json
{
  "tunnel": {
    "id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
    "subdomain": "api-demo",
    "url": "https://api-demo.yourdomain.com",
    "status": "active",
    "rate_limit": {
      "requests_per_second": 50,
      "burst": 100
    },
    "idle_timeout_secs": 14400,
    "max_lifetime_secs": 172800,
    "created_at": "2026-02-10T10:30:00Z"
  },
  "credentials": {
    "token": "abc123def456...",
    "ssh_command": "ssh -i ~/.ssh/id_ed25519 -R 0:localhost:3000 api-demo:abc123def456@tunnel.yourdomain.com -p 2222",
    "note": "請先呼叫 POST /tunnels/:subdomain/keys 上傳你的 public key，再進行 SSH 連線"
  }
}
```

---

**GET /tunnels** — 列出所有 tunnels

Response `200 OK`:
```json
{
  "tunnels": [
    {
      "id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
      "subdomain": "api-demo",
      "url": "https://api-demo.yourdomain.com",
      "status": "active",
      "rate_limit": {
        "requests_per_second": 50,
        "burst": 100
      },
      "last_connected_at": "2026-02-10T12:45:00Z",
      "created_at": "2026-02-10T10:30:00Z"
    }
  ],
  "total": 1
}
```

---

**GET /tunnels/:subdomain** — 取得 tunnel 詳細資訊

Response `200 OK`:
```json
{
  "id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
  "subdomain": "api-demo",
  "url": "https://api-demo.yourdomain.com",
  "status": "active",
  "secret_token": "abc123def456...",
  "rate_limit": {
    "requests_per_second": 50,
    "burst": 100,
    "is_override": true
  },
  "idle_timeout_secs": 14400,
  "max_lifetime_secs": 172800,
  "authorized_keys": [
    {
      "id": "key-1",
      "key_name": "My Laptop",
      "fingerprint": "SHA256:abcd1234...",
      "is_owner": true,
      "created_at": "2026-02-10T10:30:00Z",
      "last_used_at": "2026-02-10T12:45:00Z"
    }
  ],
  "created_at": "2026-02-10T10:30:00Z",
  "last_connected_at": "2026-02-10T12:45:00Z"
}
```

---

**PATCH /tunnels/:subdomain** — 更新 tunnel 設定

Request:
```json
{
  "rate_limit": {
    "requests_per_second": 100,
    "burst": 200
  },
  "idle_timeout_secs": 28800
}
```

Response `200 OK`: 回傳更新後的完整 tunnel 物件。

---

**DELETE /tunnels/:subdomain** — 刪除 tunnel

Response `204 No Content`

---

**POST /tunnels/:subdomain/rotate-token** (P1) — 輪換 secret token

Response `200 OK`:
```json
{
  "new_token": "xyz789...",
  "ssh_command": "ssh -i ~/.ssh/id_ed25519 -R 0:localhost:3000 api-demo:xyz789@tunnel.yourdomain.com -p 2222",
  "previous_token_revoked_at": "2026-02-10T15:00:00Z"
}
```

---

#### Key Management Endpoints (P1)

**POST /tunnels/:subdomain/keys** — 新增授權 key

Request:
```json
{
  "key_name": "CI/CD Server",
  "ssh_public_key": "ssh-rsa AAAAB3NzaC1yc2EAAA..."
}
```

Response `201 Created`:
```json
{
  "id": "key-2",
  "key_name": "CI/CD Server",
  "fingerprint": "SHA256:xyz789...",
  "is_owner": false,
  "created_at": "2026-02-10T14:00:00Z"
}
```

---

**DELETE /tunnels/:subdomain/keys/:key_id** — 移除授權 key

Response `204 No Content`

如果該 key 正在使用中，SSH 連線會被立即斷開。

---

#### 監控統計 Endpoints

**GET /tunnels/:subdomain/stats** — 即時統計 (JSON)

Response `200 OK`:
```json
{
  "subdomain": "api-demo",
  "realtime": {
    "active_connections": 2,
    "requests_per_second": 4.7,
    "bytes_in_per_second": 12480,
    "bytes_out_per_second": 89600,
    "uptime_seconds": 3600,
    "websocket_connections": 1
  },
  "totals": {
    "total_requests": 16920,
    "total_bytes_in": 44928000,
    "total_bytes_out": 322560000,
    "total_errors": 12,
    "total_websocket_upgrades": 45
  },
  "rate_limit": {
    "requests_per_second": 50,
    "burst": 100,
    "tokens_remaining": 47,
    "is_override": true
  }
}
```

---

**GET /tunnels/:subdomain/stats/history** (P1) — 歷史統計

Query Parameters:
- `from`: ISO8601 date（預設 7 天前）
- `to`: ISO8601 date（預設今天）

Response `200 OK`:
```json
{
  "subdomain": "api-demo",
  "period": { "from": "2026-02-03", "to": "2026-02-10" },
  "daily": [
    {
      "date": "2026-02-10",
      "request_count": 1250,
      "bytes_transferred": 52428800,
      "error_count": 3,
      "websocket_upgrades": 8,
      "unique_ips": 45
    }
  ],
  "summary": {
    "total_requests": 8750,
    "total_bytes": 367001600,
    "avg_daily_requests": 1250,
    "total_errors": 21,
    "error_rate_percent": 0.24
  }
}
```

---

**GET /stats/server** — 伺服器全域統計 (Admin)

Response `200 OK`:
```json
{
  "server": {
    "active_tunnels": 47,
    "max_tunnels": 1000,
    "total_connections": 89,
    "uptime_seconds": 864000,
    "memory_usage_mb": 256,
    "cache_hit_ratio": 0.967
  },
  "rate_limits": {
    "blocked_ips": 3,
    "rate_limited_requests_1h": 127
  },
  "tunnels_by_status": {
    "active": 47,
    "paused": 5,
    "deleted": 320
  }
}
```

---

### 8.2 錯誤回應格式

```json
{
  "error": {
    "code": "SUBDOMAIN_TAKEN",
    "message": "Subdomain 'api-demo' is already taken",
    "details": {
      "subdomain": "api-demo",
      "available_alternatives": ["api-demo-1", "api-demo-2"]
    }
  }
}
```

**錯誤代碼**:

| Code | HTTP Status | 說明 |
|------|-------------|------|
| `SUBDOMAIN_TAKEN` | 409 | subdomain 已被使用 |
| `SUBDOMAIN_RESERVED` | 409 | subdomain 是系統保留字 |
| `INVALID_SUBDOMAIN` | 400 | subdomain 格式錯誤 |
| `UNAUTHORIZED` | 401 | JWT token 無效或過期 |
| `TUNNEL_NOT_FOUND` | 404 | tunnel 不存在 |
| `KEY_NOT_FOUND` | 404 | SSH key 不存在 |
| `PERMISSION_DENIED` | 403 | 無權限操作 |
| `RATE_LIMITED` | 429 | 超過速率限制 |
| `IP_BLOCKED` | 403 | IP 被封鎖 |
| `MAX_TUNNELS_REACHED` | 429 | 已達 tunnel 數量上限 |
| `MAX_KEYS_REACHED` | 429 | 已達 key 數量上限 |
| `INVALID_RATE_LIMIT` | 400 | 速率設定值無效 |

---

## 9. 用戶流程

### 9.1 核心流程：建立並使用 Tunnel

```
1. 註冊/登入
   POST /auth/register → JWT token

2. 建立 Tunnel
   POST /tunnels { subdomain: "api-demo" }
   → tunnel info + secret_token + ssh_command

3. 上傳使用者自己的 Public Key
   POST /tunnels/api-demo/keys
   { "key_name": "My Laptop", "ssh_public_key": "ssh-ed25519 AAAA..." }

4. SSH 連線
   $ ssh -i ~/.ssh/id_ed25519 \
         -R 0:localhost:3000 \
         api-demo:<token>@tunnel.yourdomain.com -p 2222

5. 伺服器端驗證 (自動)
   ├─ Parse username → subdomain="api-demo", token="<token>"
   ├─ Cache/DB 查詢:
   │   ├─ subdomain 存在且 active?
   │   ├─ token 匹配?
   │   └─ public key fingerprint 在 authorized_keys 中?
   └─ Accept / Reject

6. Tunnel 建立完成
   ├─ 建立 reverse tunnel
   ├─ 綁定內部 TCP listener
   └─ 開始轉發流量

7. 外部訪問
   Browser → https://api-demo.yourdomain.com
   ├─ [首次] 顯示釣魚攔截頁面 → 用戶確認 → 設定 cookie
   ├─ Caddy 路由 → SSH Server
   ├─ Token Bucket 檢查 (未超限 → 放行)
   ├─ SSH tunnel 轉發
   └─ localhost:3000 收到請求

8. WebSocket (自動)
   Browser → wss://api-demo.yourdomain.com/ws
   ├─ 偵測 Upgrade: websocket 標頭
   ├─ 透明升級連線
   └─ 雙向轉發 WebSocket frames
```

### 9.2 調整速率限制

```
場景: api-demo 需要更高的流量上限 (壓力測試用)

1. Owner 調整設定
   PATCH /tunnels/api-demo
   { "rate_limit": { "requests_per_second": 100, "burst": 200 } }

2. 伺服器端
   ├─ 更新 DB
   ├─ 更新 TunnelRegistry 中的 rate_limiter
   ├─ Invalidate cache
   └─ 立即生效（無需重新連線）

3. 查看當前狀態
   GET /tunnels/api-demo/stats
   → rate_limit.tokens_remaining: 198
   → rate_limit.is_override: true
```

### 9.3 團隊協作 (P1)

```
1. Owner 建立 Tunnel (同 §9.1)

2. Owner 新增團隊成員 Key
   POST /tunnels/api-demo/keys
   { "key_name": "CI/CD Server", "ssh_public_key": "ssh-rsa AAAA..." }

3. 團隊成員使用自己的 Key 連線
   $ ssh -i team_member_key.pem \
         -R 0:localhost:4000 \
         api-demo:<same_token>@tunnel.yourdomain.com -p 2222
   # 相同 token, 不同 private key

4. Owner 移除成員 Key
   DELETE /tunnels/api-demo/keys/:key_id
   → 如果該成員正在連線，立即斷開
```

---

## 10. 非功能需求

### 10.1 性能需求

| 指標 | MVP 目標 | V1.1 目標 | 說明 |
|------|----------|-----------|------|
| 連線建立延遲 | < 200ms | < 150ms | SSH 握手 + 三層驗證 |
| 流量轉發延遲 | < 10ms | < 5ms | Tunnel overhead |
| 並發 tunnel 數 | 500+ | 1,000+ | 全域上限可配置 |
| 單 tunnel 頻寬 | 100 Mbps | 100 Mbps | 可配置 |
| Cache 命中率 | > 90% | > 95% | Moka LRU |
| API P95 延遲 | < 200ms | < 100ms | |
| DB 查詢 P95 | < 50ms | < 30ms | |
| WebSocket 延遲 | < 5ms | < 3ms | Frame relay overhead |

### 10.2 可靠性需求

| 指標 | 目標 |
|------|------|
| 系統可用性 | 99.9% (3 nines) |
| 資料持久性 | 99.999% |
| Tunnel 斷線重連 | 自動重連，3 次失敗後告警 |
| Graceful shutdown | 30 秒內完成，不丟失進行中的請求 |
| 清理排程 | 每 60 秒掃描，保證過期 tunnel 在 2 分鐘內清除 |

### 10.3 可擴展性

```
                Load Balancer (HAProxy)
                        │
           ┌────────────┼────────────┐
           ▼            ▼            ▼
     SSH Server 1  SSH Server 2  SSH Server 3
     (Stateless)   (Stateless)   (Stateless)
           │            │            │
           └────────────┼────────────┘
                        ▼
              PostgreSQL (Primary)
                     ↓
              PostgreSQL (Replica)
```

設計原則：
- SSH Server 完全 stateless（tunnel state 在 TunnelRegistry，可透過 DB 重建）
- Session 資訊可選擇性存入 Redis（P2）
- Database 讀寫分離
- 每個 Server 獨立維護自己的 TunnelRegistry 和 rate limiter

### 10.4 監控與告警

**Prometheus Metrics**:

```
# Tunnel metrics
tunnel_active_count                          # 活躍 tunnel 數
tunnel_total_requests{subdomain}             # 每 subdomain 請求總數
tunnel_traffic_bytes_total{subdomain,dir}    # 流量 (in/out)
tunnel_websocket_active{subdomain}           # 活躍 WebSocket 連線

# Rate limit metrics
ratelimit_allowed_total{subdomain}           # 放行請求數
ratelimit_rejected_total{subdomain}          # 被限流請求數
ratelimit_tokens_remaining{subdomain}        # 剩餘 tokens
ip_blocks_active_count                       # 被封鎖 IP 數

# SSH metrics
ssh_active_connections                       # 活躍 SSH 連線
ssh_connection_duration_seconds              # 連線持續時間
ssh_auth_failures_total{reason}              # 驗證失敗 (by reason)

# System metrics
http_request_duration_seconds{endpoint}      # API 回應時間
cache_hit_ratio                              # Cache 命中率
db_query_duration_seconds{query}             # DB 查詢時間
cleanup_tunnels_removed_total{reason}        # 清理移除的 tunnel (by reason)
```

**告警規則**:

| 條件 | 嚴重度 | 動作 |
|------|--------|------|
| active_tunnels > 900 (90% capacity) | Warning | 通知 |
| active_tunnels > 950 (95% capacity) | Critical | 通知 + 限制新建 |
| ssh_auth_failure_rate > 10% | Warning | 通知 |
| cache_hit_ratio < 80% | Warning | 檢查 cache 配置 |
| db_query_p95 > 100ms | Warning | 檢查 DB 效能 |
| ip_blocks_active > 50 | Warning | 可能遭受攻擊 |

### 10.5 日誌

使用 `tracing` crate 結構化日誌，所有日誌包含 `subdomain`, `request_id`：

```rust
// Token/key 等敏感資訊只記錄前 8 字元
info!(subdomain = %sub, fingerprint = %fp, client_ip = %ip,
      "SSH connection established");

warn!(subdomain = %sub, reason = "invalid_token", token_prefix = &token[..8],
      "Authentication failed");

info!(subdomain = %sub, reason = "idle_timeout", idle_secs = elapsed,
      "Tunnel auto-cleaned");
```

---

## 11. 開發階段

### Phase 0: 準備 (1 週)

環境設定與技術驗證。

- [ ] Cargo workspace 初始化
- [ ] Docker Compose 開發環境（PostgreSQL, Caddy）
- [ ] Database migrations (v1)
- [ ] POC：Russh 基本 SSH server + Axum API + SQLx 連線
- [ ] CI/CD (GitHub Actions): rustfmt, clippy, test
- [ ] Let's Encrypt 萬用證書設定驗證

**交付**: 可運行的開發環境 + CI pipeline

### Phase 1: MVP (4 週)

#### Week 1: Database + Auth + 基礎安全
- [ ] User registration/login + JWT
- [ ] Database models & queries
- [ ] Subdomain 驗證（格式 + 保留字 + 白名單）
- [ ] IP 封鎖基礎建設

#### Week 2: Tunnel Management + Rate Limiting
- [ ] Create/Delete tunnel API
- [ ] Secret Token 產生 + 使用者 Public Key 授權流程
- [ ] Token Bucket 速率限制器
- [ ] Per-subdomain 速率覆寫
- [ ] LRU Cache 整合
- [ ] TunnelRegistry (thread-safe map)

#### Week 3: SSH Server + 安全防護
- [ ] Russh server：Public Key 驗證 + Token 驗證
- [ ] Username parsing (`subdomain:token`)
- [ ] Cache-first verification flow
- [ ] 安全標頭中介層
- [ ] 釣魚攔截頁面

#### Week 4: Reverse Tunnel + WebSocket + 清理
- [ ] `tcpip_forward` 實作
- [ ] HTTP 流量轉發
- [ ] WebSocket 偵測 & 升級
- [ ] Connection pool management
- [ ] 自動清理排程 (idle timeout + max lifetime)
- [ ] Graceful shutdown

**Phase 1 驗收標準**:
- 使用者可註冊、登入、建立/刪除 tunnel
- SSH 連線三層驗證完整運作
- HTTP + WebSocket 流量正確轉發
- 速率限制生效，可 per-subdomain 覆寫
- 釣魚攔截頁面正常顯示
- 閒置/過期 tunnel 自動清理
- 所有流量走 HTTPS

### Phase 2: 監控 + 優化 (2 週)

#### Week 5: 監控統計
- [ ] TunnelStats 即時統計
- [ ] `/stats` JSON API endpoints
- [ ] Server 全域統計 endpoint
- [ ] Prometheus metrics 匯出
- [ ] 結構化日誌

#### Week 6: 效能優化
- [ ] Cache tuning + 命中率監控
- [ ] Connection pooling 優化
- [ ] Load testing (k6): 1000 並發 tunnel
- [ ] 記憶體 profiling

**Phase 2 驗收標準**: JSON 監控 API 可用 + 支援 1000+ 並發 + P95 < 10ms

### Phase 3: Web UI (2 週)

- [ ] Login/Register pages
- [ ] Tunnel list + creation form + credential download
- [ ] Tunnel detail: settings, rate limit 設定, stats 圖表
- [ ] 響應式設計 (mobile friendly)

### Phase 4: 團隊協作 + 進階 (3 週)

- [ ] Multi-key: Add/Remove key API + UI
- [ ] Token rotation API
- [ ] Historical stats + charts
- [ ] Grafana dashboard 模板

---

## 12. 成功指標

### 12.1 技術指標

| 指標 | MVP 目標 | V1.1 目標 |
|------|----------|-----------|
| 連線成功率 | > 99% | > 99.5% |
| Cache 命中率 | > 90% | > 95% |
| API P95 延遲 | < 200ms | < 100ms |
| Tunnel 轉發延遲 | < 20ms | < 10ms |
| 並發 tunnel 數 | 500+ | 1000+ |
| Code Coverage | > 60% | > 80% |
| 速率限制準確度 | > 95% | > 99% |

### 12.2 使用者指標

| 指標 | MVP 目標 | V1.1 目標 |
|------|----------|-----------|
| 註冊轉化率 | > 20% | > 30% |
| Daily Active Tunnels | 50+ | 200+ |
| 平均 Tunnel 數/用戶 | 1.5 | 2.5 |
| 7 天留存 | > 40% | > 60% |

### 12.3 產品指標

| 指標 | 目標 |
|------|------|
| MVP 完成 | 6 週 |
| V1.1 完成 | 12 週 |
| Bug rate (MVP 後) | < 5 bugs/week |
| API documentation | 100% endpoints |

---

## 附錄

### A. Subdomain 命名規則

**自定義 subdomain**:
```regex
^[a-z0-9]([a-z0-9-]*[a-z0-9])?$
```
- 長度: 3–63 字元
- 只能包含小寫字母、數字、連字號
- 不能以連字號開始或結束
- 所有輸入經白名單正則驗證

**隨機產生 subdomain**:
```
格式: {adjective}-{noun}-{8位hex}
範例: happy-tiger-a1b2c3d4, swift-falcon-9e8f7d6c

組合空間: 32 adj × 32 noun × 2³² hex ≈ 4.4 兆種
碰撞率: 極低 (birthday problem: 需 ~200萬個才有 50% 碰撞機率)
```

**保留字**: `api`, `www`, `admin`, `dashboard`, `status`, `health`, `metrics`, `stats`（儲存在 `reserved_subdomains` 表，可動態管理）

---

### B. 環境變數配置

```bash
# .env.example

# === Database ===
DATABASE_URL=postgresql://user:password@localhost:5432/tunnel_service

# === Server ===
SSH_BIND_ADDRESS=0.0.0.0
SSH_PORT=2222
WEB_PORT=3000
BASE_DOMAIN=yourdomain.com

# === SSL (Caddy) ===
ACME_EMAIL=admin@yourdomain.com        # Let's Encrypt 通知信箱

# === JWT ===
JWT_SECRET=your-secret-key-change-this  # 至少 32 字元
JWT_EXPIRATION=86400                    # 24 hours

# === Cache ===
CACHE_SIZE=10000
CACHE_TTL_SECS=300                     # 5 minutes

# === Rate Limiting (全域預設) ===
DEFAULT_RATE_LIMIT_RPS=10              # 預設 requests/second
DEFAULT_RATE_LIMIT_BURST=20            # 預設 burst size
IP_BLOCK_THRESHOLD=10                  # 違規次數閾值
IP_BLOCK_DURATION_SECS=3600            # 封鎖時長 (1 小時)

# === Connection Limits ===
MAX_TUNNELS_PER_USER=10
MAX_TUNNELS_PER_IP=3
MAX_NEW_CONNECTIONS_PER_IP_PER_MIN=10
MAX_TUNNELS_GLOBAL=1000
MAX_KEYS_PER_TUNNEL=10

# === Tunnel Lifecycle ===
DEFAULT_IDLE_TIMEOUT_SECS=7200         # 2 hours
DEFAULT_MAX_LIFETIME_SECS=86400        # 24 hours
CLEANUP_INTERVAL_SECS=60              # 清理掃描間隔

# === Security ===
ENABLE_PHISHING_INTERSTITIAL=true      # 釣魚攔截頁面
ENABLE_SECURITY_HEADERS=true           # 安全標頭注入

# === Logging ===
RUST_LOG=info,sqlx=warn,russh=info

# === Optional: Redis (Phase 2) ===
# REDIS_URL=redis://localhost:6379
```

---

### C. 部署檢查清單

**Production Readiness**:

- [ ] 所有環境變數已設定（尤其 `JWT_SECRET`, `DATABASE_URL`）
- [ ] Database migrations 已執行
- [ ] Let's Encrypt 萬用證書已取得 (`*.yourdomain.com`)
- [ ] Caddy reverse proxy 配置正確（含 WebSocket 升級支援）
- [ ] Firewall: 只開放 80, 443, 2222
- [ ] 釣魚攔截頁面模板已部署
- [ ] 安全標頭配置已驗證
- [ ] Monitoring endpoints 已啟用
- [ ] 日誌 rotation 已配置
- [ ] DB backup 策略已設定（每日）
- [ ] Load testing 已完成（k6, 1000 並發）
- [ ] Security audit 已執行

**Performance Tuning**:

- [ ] PostgreSQL connection pool size (建議 20-50)
- [ ] Moka cache size (建議 10K entries)
- [ ] Rate limit defaults 確認
- [ ] Timeout 設定確認
- [ ] Caddy worker 數量

---

### D. 相關資源

**Core Dependencies**:
- Russh: https://github.com/warp-tech/russh
- Axum: https://docs.rs/axum
- SQLx: https://github.com/launchbadge/sqlx
- Moka: https://github.com/moka-rs/moka
- Governor (rate limiting): https://github.com/burstsort/governor

**類似專案**:
- ngrok: https://ngrok.com/
- Tunnl.gg: https://tunnl.gg/
- Cloudflare Tunnel: https://developers.cloudflare.com/cloudflare-one/connections/connect-apps/

**Security References**:
- SSH Protocol: RFC 4253
- JWT Best Practices: RFC 8725
- Token Bucket Algorithm: https://en.wikipedia.org/wiki/Token_bucket

---

## 變更記錄

| 版本 | 日期 | 修改內容 | 作者 |
|------|------|----------|------|
| 1.0 | 2026-02-10 | 初始版本 | Ya-Hsin |
| 2.0 | 2026-02-10 | 新增: Tunnel 運行時模型、Token Bucket 速率限制（含 per-subdomain 覆寫）、IP 封鎖、釣魚攔截頁面、安全標頭、WebSocket 支援、自動 SSL、自動清理、JSON 監控統計 API、伺服器全域統計 | Ya-Hsin |
