# tunn-rs 開發計畫

基於 `prd.md` v2.0 規劃，涵蓋 MVP 全部功能（F1–F10）及部分 P1 功能。每個模組皆包含單元測試。

---

## 依賴關係圖

```
Layer 0 ─── #1 專案結構 ──────────────────────────────────────┐
            #23 Docker Compose                                 │
                                                               │
Layer 1 ─── #2 Config ─────────┐                               │
            #3 Error types ────┤                               │
            #4 DB models ──────┤                               │
            #10 SSH Key 生成 ──┘                               │
                                                               │
Layer 2 ─── #5 DB queries (←#4)                                │
            #6 LRU Cache (←#2)                                 │
            #7 Subdomain 驗證 (←#3)                            │
            #8 Rate limiter (←#2,#3)                           │
            #17 安全標頭 (←#2)                                  │
            #18 釣魚攔截 (←#2)                                  │
            #22 結構化日誌 (←#2)                                │
                                                               │
Layer 3 ─── #9 User Auth + JWT (←#5)                           │
            #12 TunnelRegistry (←#2,#3,#8)                     │
                                                               │
Layer 4 ─── #11 Tunnel CRUD API (←#5,#7,#9,#10)               │
            #13 Tunnel 自動清理 (←#12,#6)                       │
            #14 SSH Server + Auth (←#5,#6,#8,#10)              │
            #19 Key 管理 API (←#5,#9,#10)                      │
            #20 監控統計 API (←#12,#6,#8)                       │
                                                               │
Layer 5 ─── #15 Reverse Tunnel 轉發 (←#12,#14)                │
                                                               │
Layer 6 ─── #16 WebSocket 支援 (←#15)                          │
                                                               │
Layer 7 ─── #21 Router 組裝 + 啟動 + 整合測試 (←所有 handler)   │
```

---

## Task #1: 專案結構與依賴

**目標**: 初始化 Cargo workspace，建立模組目錄骨架。

**依賴**: 無

**實作內容**:

Cargo.toml 加入所有依賴:

| 用途 | Crate |
|------|-------|
| Async runtime | `tokio` (full features) |
| HTTP 框架 | `axum` 0.7 |
| SSH Server | `russh` 0.45 |
| 資料庫 | `sqlx` 0.8 (postgres, runtime-tokio, tls-rustls) |
| 快取 | `moka` 0.12 (future) |
| 速率限制 | `governor` 0.6 |
| 日誌 | `tracing`, `tracing-subscriber` |
| 序列化 | `serde`, `serde_json` |
| JWT | `jsonwebtoken` |
| UUID | `uuid` (v4, serde) |
| 時間 | `chrono` (serde) |
| 隨機 | `rand` |
| 錯誤處理 | `thiserror`, `anyhow` |
| 環境變數 | `dotenvy` |
| HTTP middleware | `tower`, `tower-http` |
| 密碼雜湊 | `argon2` |
| SSH Key | `ssh-key` |

建立目錄結構:

```
src/
├── main.rs
├── config.rs
├── error.rs
├── db/
│   ├── mod.rs
│   ├── models.rs
│   └── queries.rs
├── cache/
│   ├── mod.rs
│   └── tunnel_cache.rs
├── tunnel/
│   ├── mod.rs
│   ├── registry.rs
│   ├── model.rs
│   └── cleaner.rs
├── ratelimit/
│   ├── mod.rs
│   ├── token_bucket.rs
│   ├── ip_blocker.rs
│   └── overrides.rs
├── ssh/
│   ├── mod.rs
│   ├── server.rs
│   ├── handler.rs
│   ├── tunnel.rs
│   └── websocket.rs
├── web/
│   ├── mod.rs
│   ├── routes.rs
│   ├── handlers/
│   │   ├── mod.rs
│   │   ├── tunnels.rs
│   │   ├── keys.rs
│   │   ├── auth.rs
│   │   ├── stats.rs
│   │   └── rate_limits.rs
│   ├── middleware/
│   │   ├── mod.rs
│   │   ├── auth.rs
│   │   ├── security.rs
│   │   └── phishing.rs
│   └── interstitial/
│       └── warning.html
└── services/
    ├── mod.rs
    ├── tunnel_service.rs
    ├── key_service.rs
    └── stats_service.rs
```

---

## Task #2: Config 模組 (`config.rs`)

**目標**: 從環境變數載入全域設定。

**依賴**: #1

**實作內容**:

`AppConfig` struct，對應 PRD 附錄 B 所有環境變數:

```rust
pub struct AppConfig {
    // Database
    pub database_url: String,
    // Server
    pub ssh_bind_address: String,   // 預設 "0.0.0.0"
    pub ssh_port: u16,              // 預設 2222
    pub web_port: u16,              // 預設 3000
    pub base_domain: String,
    // JWT
    pub jwt_secret: String,
    pub jwt_expiration: u64,        // 預設 86400
    // Cache
    pub cache_size: u64,            // 預設 10000
    pub cache_ttl_secs: u64,       // 預設 300
    // Rate Limiting
    pub default_rate_limit_rps: u32,   // 預設 10
    pub default_rate_limit_burst: u32, // 預設 20
    pub ip_block_threshold: u32,       // 預設 10
    pub ip_block_duration_secs: u64,   // 預設 3600
    // Connection Limits
    pub max_tunnels_per_user: u32,     // 預設 10
    pub max_tunnels_per_ip: u32,       // 預設 3
    pub max_new_connections_per_ip_per_min: u32, // 預設 10
    pub max_tunnels_global: u32,       // 預設 1000
    pub max_keys_per_tunnel: u32,      // 預設 10
    // Tunnel Lifecycle
    pub default_idle_timeout_secs: u64,   // 預設 7200
    pub default_max_lifetime_secs: u64,   // 預設 86400
    pub cleanup_interval_secs: u64,       // 預設 60
    // Security
    pub enable_phishing_interstitial: bool, // 預設 true
    pub enable_security_headers: bool,      // 預設 true
}
```

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_default_config` | 所有預設值符合 PRD 定義 |
| `test_config_from_env` | 設定環境變數後正確解析 |
| `test_config_validation_empty_jwt` | 空 `jwt_secret` 回傳錯誤 |
| `test_config_validation_invalid_port` | port=0 或 port>65535 回傳錯誤 |

---

## Task #3: 統一錯誤型別 (`error.rs`)

**目標**: 定義 `AppError` enum，統一 HTTP 錯誤回應格式。

**依賴**: #1

**實作內容**:

```rust
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Subdomain '{0}' is already taken")]
    SubdomainTaken(String),         // 409
    #[error("Subdomain '{0}' is reserved")]
    SubdomainReserved(String),      // 409
    #[error("Invalid subdomain format")]
    InvalidSubdomain(String),       // 400
    #[error("Unauthorized")]
    Unauthorized,                   // 401
    #[error("Permission denied")]
    PermissionDenied,               // 403
    #[error("Tunnel not found")]
    TunnelNotFound,                 // 404
    #[error("Key not found")]
    KeyNotFound,                    // 404
    #[error("Rate limited")]
    RateLimited { retry_after_ms: u64 }, // 429
    #[error("IP blocked")]
    IpBlocked,                      // 403
    #[error("Max tunnels reached")]
    MaxTunnelsReached,              // 429
    #[error("Max keys reached")]
    MaxKeysReached,                 // 429
    #[error("Invalid rate limit")]
    InvalidRateLimit(String),       // 400
    #[error("Internal error")]
    Internal(#[from] anyhow::Error), // 500
}
```

JSON 回應格式:
```json
{ "error": { "code": "SUBDOMAIN_TAKEN", "message": "...", "details": {...} } }
```

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_error_to_http_status` | 每個 variant 對應正確 HTTP status code |
| `test_error_json_format` | 序列化輸出符合 PRD §8.2 格式 |
| `test_error_display` | Display trait 輸出可讀訊息 |
| `test_error_code_string` | SubdomainTaken → `"SUBDOMAIN_TAKEN"` 等 |

---

## Task #4: 資料庫模型與 Migrations (`db/`)

**目標**: 建立 PostgreSQL schema 及對應 Rust 結構。

**依賴**: #1

**實作內容**:

SQLx migrations (對應 PRD §7.1 完整 schema):

- `users` — UUID PK, email UNIQUE, username UNIQUE, password_hash, timestamps
- `tunnels` — UUID PK, owner_id FK, subdomain UNIQUE, secret_token(64), status, rate_limit_rps/burst, idle/max timeout, constraints (format/length/positive)
- `tunnel_authorized_keys` — UUID PK, tunnel_id FK, key_name, ssh_public_key, fingerprint, is_owner, UNIQUE(tunnel_id, fingerprint)
- `connection_logs` — UUID PK, tunnel_id FK, key_fingerprint, timestamps, client_ip, bytes
- `traffic_stats` — UUID PK, tunnel_id FK, date, counters, UNIQUE(tunnel_id, date)
- `ip_blocks` — UUID PK, ip_address UNIQUE, reason, violation_count, timestamps
- `reserved_subdomains` — subdomain PK, reason + seed data (api, www, admin, dashboard, status, health, metrics, stats)
- 所有 indexes

Rust model structs (sqlx::FromRow):
- `User`, `Tunnel`, `AuthorizedKey`, `ConnectionLog`, `TrafficStat`, `IpBlock`, `ReservedSubdomain`

**單元測試** (sqlx::test):

| 測試名稱 | 場景 |
|----------|------|
| `test_create_user` | 插入並讀取 user |
| `test_subdomain_uniqueness` | 重複 subdomain 回傳 DB error |
| `test_subdomain_format_constraint` | 無效格式被 DB CHECK 拒絕 |
| `test_token_length_constraint` | 非 64 字元 token 被拒絕 |
| `test_rate_limit_positive_constraint` | 負數 rps/burst 被拒絕 |
| `test_cascade_delete_user` | 刪除 user 連帶刪除 tunnels 和 keys |
| `test_authorized_key_uniqueness` | 重複 (tunnel_id, fingerprint) 被拒絕 |
| `test_reserved_subdomain_seed` | 8 筆保留字存在 |

---

## Task #5: 資料庫查詢 (`db/queries.rs`)

**目標**: 所有表的 CRUD 操作。

**依賴**: #4

**實作內容**:

| 模組 | 方法 |
|------|------|
| Users | `create_user`, `find_user_by_email`, `find_user_by_id` |
| Tunnels | `create_tunnel`, `find_tunnel_by_subdomain`, `find_active_tunnel_by_subdomain`, `list_tunnels_by_owner`, `update_tunnel`, `delete_tunnel` (soft delete → status='deleted') |
| AuthorizedKeys | `add_key`, `remove_key`, `list_keys_by_tunnel`, `find_key_by_fingerprint_and_tunnel` |
| ConnectionLogs | `create_log`, `update_disconnect`, `list_logs_by_tunnel` |
| TrafficStats | `upsert_daily_stats`, `get_stats_by_date_range` |
| IpBlocks | `block_ip`, `unblock_ip`, `is_ip_blocked`, `cleanup_expired_blocks` |
| ReservedSubdomains | `is_reserved`, `add_reserved`, `remove_reserved` |

**單元測試** (sqlx::test):

| 測試名稱 | 場景 |
|----------|------|
| `test_user_crud` | 建立 → 查詢 → 驗證欄位 |
| `test_tunnel_crud` | 建立 → 讀取 → 更新 rate_limit → soft delete |
| `test_tunnel_find_active_only` | deleted 狀態的 tunnel 不被 `find_active` 回傳 |
| `test_authorized_key_crud` | 新增 → 列出 → 移除 |
| `test_ip_block_lifecycle` | 封鎖 → 檢查 → 過期清理 |
| `test_traffic_stats_upsert` | 同天 upsert 累加計數器 |
| `test_reserved_subdomain_check` | 保留字回傳 true，非保留字回傳 false |

---

## Task #6: LRU 快取層 (`cache/`)

**目標**: 使用 Moka 實作多層快取，減少 DB 查詢。

**依賴**: #2

**實作內容**:

```rust
pub struct TunnelCache {
    tunnel_configs: Cache<String, CachedTunnel>,    // subdomain → config
    fingerprints: Cache<(Uuid, String), bool>,      // (tunnel_id, fp) → authorized
    rate_overrides: Cache<String, RateConfig>,       // subdomain → override
}

pub struct CachedTunnel {
    pub subdomain: String,
    pub secret_token: String,
    pub local_port: u16,
    pub status: String,
    pub rate_limit_rps: Option<u32>,
    pub rate_limit_burst: Option<u32>,
}
```

配置: 容量 10K entries, TTL 5 分鐘 (皆可由 AppConfig 覆寫)。

方法: `get_tunnel`, `put_tunnel`, `get_fingerprint`, `put_fingerprint`, `get_rate_override`, `put_rate_override`, `invalidate_tunnel`, `invalidate_all`, `hit_ratio`, `entry_count`。

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_cache_put_get` | 寫入後讀取成功 |
| `test_cache_miss` | 不存在的 key 回傳 None |
| `test_cache_invalidation` | invalidate 後讀取回傳 None |
| `test_cache_ttl_expiry` | 短 TTL 過期後讀取回傳 None |
| `test_cache_max_size` | 超過容量時最舊條目被淘汰 |
| `test_cache_hit_ratio` | 命中/未命中後比率正確 |
| `test_cache_invalidate_all` | 清空所有條目 |

---

## Task #7: Subdomain 生成與驗證

**目標**: 驗證自定義 subdomain 格式，支援隨機生成。

**依賴**: #3

**實作內容**:

驗證規則 (PRD 附錄 A):
- 正則: `^[a-z0-9]([a-z0-9-]*[a-z0-9])?$`
- 長度: 3–63 字元
- 不能是保留字

隨機生成:
- 格式: `{adjective}-{noun}-{8位hex}`
- 32 個形容詞 + 32 個名詞的詞庫
- 組合空間: ~4.4 兆種

```rust
pub fn validate_subdomain(subdomain: &str) -> Result<(), AppError>;
pub fn generate_random_subdomain() -> String;
```

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_valid_subdomains` | `"api-demo"`, `"my-app-123"`, `"abc"` 通過 |
| `test_invalid_format_dash_start` | `"-start"` 拒絕 |
| `test_invalid_format_dash_end` | `"end-"` 拒絕 |
| `test_invalid_format_uppercase` | `"UPPER"` 拒絕 |
| `test_invalid_format_special_char` | `"special!char"` 拒絕 |
| `test_invalid_too_short` | `"ab"` (2 字元) 拒絕 |
| `test_invalid_too_long` | 64 字元字串拒絕 |
| `test_reserved_subdomain_rejected` | `"api"`, `"www"`, `"admin"` 拒絕 |
| `test_random_format` | 生成結果符合 `adj-noun-hex8` 格式 |
| `test_random_uniqueness` | 生成 1000 個皆不重複 |
| `test_random_passes_validation` | 生成結果通過 `validate_subdomain` |

---

## Task #8: Token Bucket 速率限制器 (`ratelimit/`)

**目標**: 使用 governor 實作 per-tunnel 速率限制 + IP 封鎖。

**依賴**: #2, #3

**實作內容**:

### token_bucket.rs

```rust
pub struct TunnelRateLimiter {
    default_quota: Quota,                              // 10 req/s, burst 20
    overrides: Arc<RwLock<HashMap<String, Quota>>>,    // per-subdomain 覆寫
    ip_limiter: Governor<String, ...>,                 // per-IP 限制
}

pub enum RateLimitResult {
    Allowed,
    Limited { retry_after_ms: u64 },
    Blocked { retry_after_ms: u64 },
}
```

方法: `check(subdomain, client_ip)`, `set_override(subdomain, rps, burst)`, `remove_override(subdomain)`

### ip_blocker.rs

```rust
pub struct IpBlocker {
    violations: DashMap<String, u32>,
    blocks: DashMap<String, Instant>,  // IP → 解封時間
    threshold: u32,                    // 預設 10
    block_duration: Duration,          // 預設 1hr
}
```

方法: `record_violation(ip)`, `is_blocked(ip)`, `block_remaining(ip)`

### 429 回應格式

```json
{
  "error": {
    "code": "RATE_LIMITED",
    "message": "Too many requests",
    "retry_after_ms": 150,
    "limit": { "requests_per_second": 10, "burst": 20 }
  }
}
```

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_allows_within_quota` | 連續 10 個請求在預設 10 rps 下通過 |
| `test_rejects_over_burst` | 第 21 個請求 (burst=20) 回傳 Limited |
| `test_refills_over_time` | 等待後 token 補充，請求再次通過 |
| `test_override_higher_limit` | 設定 100 rps 覆寫後允許更多請求 |
| `test_override_removal_fallback` | 移除覆寫後回到預設限制 |
| `test_ip_block_threshold` | 10 次違規觸發封鎖 |
| `test_ip_block_expiry` | 封鎖到期後不再封鎖 |
| `test_ip_under_threshold_not_blocked` | 9 次違規仍未封鎖 |
| `test_429_response_format` | 回應 body 符合 PRD 格式 |

---

## Task #9: 使用者驗證與 JWT (`web/handlers/auth.rs`)

**目標**: 使用者註冊/登入 API + JWT middleware。

**依賴**: #5

**實作內容**:

### Endpoints

**POST /auth/register**
- Input: `{ email, username, password }`
- 密碼雜湊 (argon2)
- 寫入 DB
- 回傳 user info + JWT

**POST /auth/login**
- Input: `{ email, password }`
- 驗證密碼雜湊
- 回傳 JWT + user info

### JWT Middleware (`web/middleware/auth.rs`)
- 從 `Authorization: Bearer <token>` 提取 JWT
- 驗證簽章與過期時間
- 將 user_id 注入 request extensions

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_register_success` | 有效輸入建立用戶，回傳 JWT |
| `test_register_duplicate_email` | 重複 email 回傳錯誤 |
| `test_register_duplicate_username` | 重複 username 回傳錯誤 |
| `test_register_invalid_email` | 無效 email 格式回傳 400 |
| `test_login_success` | 正確密碼回傳 JWT |
| `test_login_wrong_password` | 錯誤密碼回傳 401 |
| `test_login_nonexistent_user` | 不存在的用戶回傳 401 |
| `test_jwt_valid_token` | middleware 正確提取 user_id |
| `test_jwt_expired_token` | 過期 token 回傳 401 |
| `test_jwt_invalid_token` | 無效 token 回傳 401 |
| `test_jwt_missing_header` | 缺少 Authorization header 回傳 401 |

---

## Task #10: Token/Fingerprint 工具 (`services/key_service.rs`)

**目標**: 產生 secret token，並提供 public key fingerprint 計算。

**依賴**: #1

**實作內容**:

```rust
pub struct KeyService;

impl KeyService {
    /// 產生 64 字元 hex token (256 bits entropy)
    pub fn generate_secret_token() -> String;

    /// 計算 public key 的 SHA256 fingerprint
    pub fn compute_fingerprint(public_key: &str) -> Result<String>;
}
```

- 使用者自行管理 private key；Server 僅儲存 public key 和 fingerprint
- Fingerprint 格式: `SHA256:base64...`

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_secret_token_length` | 恰好 64 個 hex 字元 |
| `test_secret_token_entropy` | 1000 個 token 皆不重複 |
| `test_fingerprint_format` | 以 `"SHA256:"` 開頭 |
| `test_fingerprint_deterministic` | 相同 public key 產生相同 fingerprint |

---

## Task #11: Tunnel CRUD API (`web/handlers/tunnels.rs`)

**目標**: Tunnel 的建立/查詢/更新/刪除 REST API。

**依賴**: #5, #7, #9, #10

**實作內容**:

### Endpoints (全部需 JWT)

**POST /tunnels** — 建立 tunnel
- 可選 subdomain (空則隨機)、rate_limit 覆寫、timeout 覆寫
- 驗證 subdomain (格式 + 保留字 + 唯一性)
- 產生 secret_token
- 寫入 DB + 快取
- 回傳 tunnel info + credentials (token, ssh_command)
- 使用者後續透過 `POST /tunnels/:subdomain/keys` 上傳自己的 public key

**GET /tunnels** — 列出用戶所有 tunnel

**GET /tunnels/:subdomain** — 取得詳細資訊 (含 authorized_keys 列表)

**PATCH /tunnels/:subdomain** — 更新 rate_limit、timeout 設定

**DELETE /tunnels/:subdomain** — Soft delete，invalidate 快取

ssh_command 格式:
```
ssh -i ~/.ssh/id_ed25519 -R 0:localhost:3000 {subdomain}:{token}@tunnel.{domain} -p 2222
```

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_create_with_custom_subdomain` | 回傳 201，token/ssh_command 格式正確 |
| `test_create_random_subdomain` | subdomain 符合 adj-noun-hex 格式 |
| `test_create_with_rate_override` | 回應中 rate_limit 符合輸入 |
| `test_create_duplicate_subdomain` | 回傳 409 `SUBDOMAIN_TAKEN` |
| `test_create_reserved_subdomain` | 回傳 409 `SUBDOMAIN_RESERVED` |
| `test_create_invalid_subdomain` | 回傳 400 `INVALID_SUBDOMAIN` |
| `test_list_tunnels` | 僅回傳當前用戶的 tunnel |
| `test_get_detail` | 包含 authorized_keys 陣列 |
| `test_get_not_found` | 回傳 404 |
| `test_get_wrong_owner` | 回傳 403 |
| `test_update_rate_limit` | 更新後立即生效 |
| `test_delete_tunnel` | 狀態變 deleted，後續 GET 回傳 404 |
| `test_create_max_reached` | 回傳 429 `MAX_TUNNELS_REACHED` |

---

## Task #12: TunnelRegistry (`tunnel/registry.rs`)

**目標**: Thread-safe 的運行中 Tunnel 註冊表。

**依賴**: #2, #3, #8

**實作內容**:

```rust
pub struct TunnelRegistry {
    inner: Arc<RwLock<HashMap<String, Arc<Tunnel>>>>,
    max_tunnels: u32, // 預設 1000
}

pub struct Tunnel {
    pub subdomain: String,
    pub secret_token: String,
    pub local_listener: TcpListener,    // 127.0.0.1:隨機 port
    pub local_port: u16,
    pub rate_limiter: RateLimiter,
    pub created_at: Instant,
    pub last_activity: Arc<AtomicU64>,  // epoch millis, 無鎖更新
    pub ssh_handle: Option<Arc<SshConnectionHandle>>,
    pub stats: Arc<TunnelStats>,
}

pub struct TunnelStats {
    pub total_requests: AtomicU64,
    pub total_bytes_in: AtomicU64,
    pub total_bytes_out: AtomicU64,
    pub active_connections: AtomicU32,
    pub error_count: AtomicU64,
    pub websocket_upgrades: AtomicU64,
}
```

方法: `register`, `remove`, `get`, `count`, `list_all`

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_register_and_get` | 註冊後 get 回傳正確 tunnel |
| `test_register_max_tunnels` | 超過上限回傳錯誤 |
| `test_remove_tunnel` | 移除後 get 回傳 None |
| `test_remove_nonexistent` | 不存在的 subdomain 回傳 None |
| `test_concurrent_register` | 多個 tokio task 並行註冊，結果正確 |
| `test_stats_atomic` | 多個 task 累加 stats，最終值正確 |
| `test_last_activity_update` | 更新 last_activity 後數值改變 |
| `test_count` | 回傳值 = 已註冊 tunnel 數量 |

---

## Task #13: Tunnel 自動清理 (`tunnel/cleaner.rs`)

**目標**: 背景任務定期清理過期/閒置 tunnel。

**依賴**: #12, #6

**實作內容**:

```rust
pub async fn cleanup_loop(
    registry: TunnelRegistry,
    cache: TunnelCache,
    db_pool: PgPool,
    config: AppConfig,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(config.cleanup_interval_secs));
    loop {
        interval.tick().await;
        // 掃描 registry，找出過期/閒置 tunnel
        // 每個 tunnel 可有自訂 idle_timeout / max_lifetime 覆寫
        // 銷毀流程: 斷 SSH → 關 listener → 移出 registry → 更新 DB → invalidate cache
    }
}
```

銷毀觸發條件 (任一):
- `now - last_activity > idle_timeout` (預設 2hr)
- `now - created_at > max_lifetime` (預設 24hr)

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_cleanup_idle_tunnel` | 超過 idle timeout 的 tunnel 被移除 |
| `test_cleanup_expired_tunnel` | 超過 max lifetime 的 tunnel 被移除 |
| `test_cleanup_active_tunnel_kept` | 最近活動的 tunnel 保留 |
| `test_cleanup_respects_override` | 自訂較長 idle_timeout 的 tunnel 存活 |
| `test_cleanup_both_conditions` | 同時滿足兩條件，只移除一次 |
| `test_cleanup_empty_registry` | 空 registry 不 panic |
| `test_cleanup_logs_reason` | 日誌記錄正確的移除原因 |

---

## Task #14: SSH Server 與驗證 Handler (`ssh/`)

**目標**: Russh SSH server + 三層驗證邏輯。

**依賴**: #5, #6, #8, #10

**實作內容**:

### server.rs
- 綁定 `ssh_bind_address:ssh_port`
- 僅支援 Public Key 驗證 (不支援密碼)
- 使用 Russh server 實作

### handler.rs — 三層驗證

```
1. Parse username: "api-demo:abc123..." → (subdomain, token)
2. Layer 1 — SSH Public Key: 驗證 client 持有有效 private key
3. Layer 2 — Token: subdomain 存在 + active + token 匹配
4. Layer 3 — Authorization: fingerprint 在 authorized_keys 中
```

快取優先查詢:
- 先查 Moka cache
- 未命中則查 DB，並回填 cache

驗證失敗時:
- 記錄 IP violation (→ IP blocker)
- 日誌: token 只記前 8 字元

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_parse_username_valid` | `"api-demo:abc123..."` → `("api-demo", "abc123...")` |
| `test_parse_username_no_colon` | 回傳驗證錯誤 |
| `test_parse_username_empty_parts` | `":token"` 或 `"sub:"` 回傳錯誤 |
| `test_auth_valid_credentials` | 三層全通過 → 成功 |
| `test_auth_invalid_token` | 正確 key + 錯誤 token → 拒絕 |
| `test_auth_unauthorized_key` | 正確 token + 未授權 fingerprint → 拒絕 |
| `test_auth_inactive_tunnel` | tunnel status=deleted → 拒絕 |
| `test_auth_nonexistent_subdomain` | 不存在 → 拒絕 |
| `test_auth_cache_hit` | 第二次驗證使用 cache (無 DB 呼叫) |
| `test_auth_failure_records_violation` | 失敗後 IP 違規計數 +1 |

---

## Task #15: Reverse Tunnel 與流量轉發 (`ssh/tunnel.rs`)

**目標**: 實作 SSH reverse port forward 及 HTTP 流量轉發。

**依賴**: #12, #14

**實作內容**:

SSH 驗證成功後:
1. 建立 reverse tunnel (`tcpip_forward`)
2. 綁定內部 TCP listener (`127.0.0.1:隨機port`)
3. 註冊到 TunnelRegistry

流量轉發迴圈:
```
Caddy → 內部 listener accept → 速率限制檢查 → SSH channel → client local service
```

每次請求:
- Token Bucket 檢查 (超限 → 429)
- 更新 `last_activity` (atomic)
- 雙向 copy: proxy ↔ SSH channel
- 累計 `bytes_in`, `bytes_out`, `total_requests`
- 管理 `active_connections` 計數器

SSH 斷線時:
- 從 registry 移除
- 關閉 listener
- 更新 DB (disconnected_at)

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_reverse_tunnel_binds_port` | tunnel 取得有效 local port |
| `test_traffic_forwarding` | HTTP 請求通過 tunnel，回應正確 |
| `test_rate_limited_request` | 超限請求回傳 429 |
| `test_activity_tracking` | 轉發更新 last_activity |
| `test_stats_counting` | 請求累加 total_requests 和 byte 計數器 |
| `test_active_connections_tracking` | 連線時 +1，斷線時 -1 |
| `test_ssh_disconnect_cleanup` | SSH 斷線觸發 registry 移除 |
| `test_concurrent_connections` | 同一 tunnel 多個並行連線正常運作 |

---

## Task #16: WebSocket 偵測與升級 (`ssh/websocket.rs`)

**目標**: 自動偵測 WebSocket 升級請求並透明轉發。

**依賴**: #15

**實作內容**:

流程:
```
Client (wss://) → Caddy (SSL term) → 內部 listener → 偵測 Upgrade header → SSH tunnel → local ws:// server
```

偵測:
- 檢查 `Upgrade: websocket` + `Connection: Upgrade` header
- 大小寫不敏感

升級後:
- 不做 protocol inspection
- 純雙向 binary frame relay
- 累加 `websocket_upgrades` 計數器

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_detect_websocket_upgrade` | 含 Upgrade header → 偵測成功 |
| `test_not_websocket` | 一般 HTTP 請求 → 未偵測 |
| `test_case_insensitive` | `"Upgrade: WebSocket"` 也能偵測 |
| `test_upgrade_forwarded` | 升級請求正確到達 tunnel |
| `test_bidirectional_relay` | client → server 和 server → client 雙向通訊 |
| `test_stats_tracking` | 升級累加 `websocket_upgrades` |
| `test_connection_close` | WebSocket 連線正常關閉 |

---

## Task #17: 安全標頭 Middleware (`web/middleware/security.rs`)

**目標**: 所有回應注入安全 HTTP 標頭。

**依賴**: #2

**實作內容**:

注入標頭 (PRD §6.3):

```
Strict-Transport-Security: max-age=63072000; includeSubDomains; preload
X-Content-Type-Options: nosniff
X-Frame-Options: SAMEORIGIN
X-XSS-Protection: 1; mode=block
Referrer-Policy: strict-origin-when-cross-origin
Content-Security-Policy: default-src 'self'
Permissions-Policy: camera=(), microphone=(), geolocation=()
```

使用 Tower middleware layer，可透過 `enable_security_headers` 設定開關。

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_headers_present` | 回應包含所有 7 個標頭 |
| `test_headers_values` | 每個標頭值正確 |
| `test_headers_disabled` | 設定 flag=false 時不加入標頭 |
| `test_headers_dont_overwrite` | upstream 已設定的標頭行為 (覆寫 or 跳過) |

---

## Task #18: 釣魚攔截頁面 (`web/middleware/phishing.rs`)

**目標**: 首次訪問 tunnel subdomain 時顯示安全警告。

**依賴**: #2

**實作內容**:

邏輯:
1. 檢查 cookie `_tunn_ack_{subdomain}`
2. 無 cookie → 回傳警告 HTML (200)
3. 用戶點擊「我了解，繼續訪問」→ POST 設定 cookie + redirect
4. 有 cookie → 直接 proxy 到 tunnel

警告頁面包含:
- subdomain URL 顯示
- 安全提醒文字
- 確認按鈕

可透過 `enable_phishing_interstitial` 設定開關。

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_first_visit_shows_interstitial` | 無 cookie → 回傳警告 HTML |
| `test_return_visit_passes_through` | 有 cookie → 直接 proxy |
| `test_confirm_sets_cookie` | POST 確認後 Set-Cookie |
| `test_disabled_always_passes` | flag=false → 永遠直接 proxy |
| `test_cookie_name_per_subdomain` | cookie 名稱包含 subdomain |
| `test_html_shows_subdomain` | 警告頁面顯示正確 URL |

---

## Task #19: Key 管理 API (`web/handlers/keys.rs`)

**目標**: 新增/移除 tunnel 授權 SSH key。

**依賴**: #5, #9, #10

**實作內容**:

**POST /tunnels/:subdomain/keys** — 新增授權 key
- Input: `{ key_name, ssh_public_key }`
- 計算 fingerprint
- 檢查 `max_keys_per_tunnel` 限制
- 寫入 `tunnel_authorized_keys` (is_owner=false)
- 回傳 201 + key info

**DELETE /tunnels/:subdomain/keys/:key_id** — 移除授權 key
- 不能移除 owner key (is_owner=true)
- 如該 key 正在使用中 → 強制斷開 SSH
- Invalidate cache
- 回傳 204

所有操作需 JWT + tunnel owner 權限。

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_add_key_success` | 回傳 201 + fingerprint |
| `test_add_key_max_reached` | 回傳 429 `MAX_KEYS_REACHED` |
| `test_add_duplicate_fingerprint` | 重複回傳錯誤 |
| `test_remove_key_success` | 回傳 204，key 不再列表中 |
| `test_remove_owner_key_denied` | owner key 無法移除 |
| `test_remove_key_not_found` | 回傳 404 |
| `test_remove_key_wrong_owner` | 非 owner 回傳 403 |
| `test_add_invalid_public_key` | 格式錯誤回傳 400 |

---

## Task #20: 監控統計 API (`web/handlers/stats.rs`)

**目標**: JSON 格式即時統計與伺服器全域統計。

**依賴**: #12, #6, #8

**實作內容**:

**GET /tunnels/:subdomain/stats** — 單一 tunnel 即時統計 (owner only)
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
  "totals": { "total_requests": 16920, ... },
  "rate_limit": { "requests_per_second": 50, "burst": 100, "tokens_remaining": 47, "is_override": true }
}
```

**GET /stats/server** — 伺服器全域統計 (admin)
```json
{
  "server": { "active_tunnels": 47, "max_tunnels": 1000, ... },
  "rate_limits": { "blocked_ips": 3, ... },
  "tunnels_by_status": { "active": 47, "paused": 5, "deleted": 320 }
}
```

`services/stats_service.rs`: 從 TunnelRegistry、Cache、RateLimiter 收集數據。

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_tunnel_stats_format` | 回應 JSON 結構符合 PRD schema |
| `test_tunnel_stats_reflects_activity` | 有請求後計數器非零 |
| `test_tunnel_stats_rate_limit_info` | 有覆寫時 `is_override=true` |
| `test_tunnel_stats_unauthorized` | 非 owner 回傳 403 |
| `test_server_stats_format` | 回應 JSON 結構符合 PRD schema |
| `test_server_stats_tunnel_count` | 數量 = registry count |
| `test_server_stats_cache_hit_ratio` | 值在 0–1 之間 |

---

## Task #21: Router 組裝與啟動 (`web/routes.rs`, `main.rs`)

**目標**: 將所有元件組裝，啟動完整服務。

**依賴**: #9, #11, #14, #17, #18, #19, #20

**實作內容**:

### web/routes.rs — Axum Router

```rust
pub fn create_router(state: AppState) -> Router {
    Router::new()
        // Public
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        // Protected (JWT)
        .route("/tunnels", get(tunnels::list).post(tunnels::create))
        .route("/tunnels/:subdomain", get(tunnels::get_detail).patch(tunnels::update).delete(tunnels::delete))
        .route("/tunnels/:subdomain/keys", post(keys::add))
        .route("/tunnels/:subdomain/keys/:key_id", delete(keys::remove))
        .route("/tunnels/:subdomain/stats", get(stats::tunnel_stats))
        // Admin
        .route("/stats/server", get(stats::server_stats))
        // Middleware
        .layer(security_headers_layer)
        .layer(tracing_layer)
        .with_state(state)
}
```

### main.rs — 啟動流程

1. 載入 config (dotenvy + AppConfig)
2. 初始化 tracing subscriber
3. 連接 PostgreSQL (sqlx pool)
4. 執行 migrations
5. 初始化 TunnelCache, TunnelRegistry, RateLimiter
6. Spawn `cleanup_loop` 背景任務
7. Spawn SSH server (`tokio::spawn`)
8. 啟動 Axum HTTP server
9. Graceful shutdown handler (SIGTERM/SIGINT): 30 秒內 drain 連線

### AppState (共享狀態)

```rust
pub struct AppState {
    pub db_pool: PgPool,
    pub cache: TunnelCache,
    pub registry: TunnelRegistry,
    pub rate_limiter: TunnelRateLimiter,
    pub config: Arc<AppConfig>,
}
```

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_public_routes_accessible` | `/auth/*` 不需 JWT 可存取 |
| `test_protected_routes_require_jwt` | `/tunnels` 無 JWT 回傳 401 |
| `test_app_state_shared` | 所有 handler 可存取共享狀態 |
| `test_graceful_shutdown` | 送 SIGTERM 後服務正常關閉 |

**整合測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_full_tunnel_lifecycle` | 註冊 → 建立 tunnel → 驗證 → 刪除 → 確認消失 |

---

## Task #22: 結構化日誌 (`tracing`)

**目標**: 全服務結構化日誌 + 敏感資訊遮蔽。

**依賴**: #2

**實作內容**:

tracing-subscriber 設定:
- Production: JSON 格式
- Dev: pretty 格式
- Filter: `RUST_LOG` (預設 `info,sqlx=warn,russh=info`)
- 所有 log 包含 `subdomain`, `request_id`

敏感資訊遮蔽:
- Token: 只記前 8 字元 (`token_prefix`)
- Private key: 永不記錄
- Password: 永不記錄

關鍵日誌點:
- SSH 連線建立/斷開
- 驗證失敗 (reason + token_prefix)
- Tunnel 建立/刪除
- 自動清理 (reason + idle_secs/lifetime_secs)
- 速率限制觸發
- IP 封鎖

**單元測試**:

| 測試名稱 | 場景 |
|----------|------|
| `test_token_masking` | 日誌只包含 token 前 8 字元 |
| `test_structured_log_fields` | 日誌包含預期欄位 |
| `test_log_level_filtering` | sqlx 日誌在 warn 以下被過濾 |
| `test_request_id_propagation` | request_id 在 middleware chain 中一致 |

---

## Task #23: Docker Compose 開發環境

**目標**: 一鍵啟動本地開發所需的外部服務。

**依賴**: 無

**實作內容**:

### docker-compose.yml

```yaml
services:
  postgres:
    image: postgres:16
    ports: ["5432:5432"]
    environment:
      POSTGRES_DB: tunnel_service
      POSTGRES_USER: tunnel
      POSTGRES_PASSWORD: tunnel_dev
    volumes:
      - pgdata:/var/lib/postgresql/data
    healthcheck: ...

  caddy:
    image: caddy:2
    ports: ["80:80", "443:443"]
    volumes:
      - ./Caddyfile:/etc/caddy/Caddyfile
    depends_on: [postgres]
```

### Caddyfile

- `*.localhost` → SSH server 內部 port
- `api.localhost` → Web API :3000
- WebSocket upgrade 支援

### .env.example

所有環境變數及預設值 (對應 PRD 附錄 B)。

**驗證**: `docker compose config` 成功 + 所有 service healthcheck 通過。

---

## 統計總覽

| 項目 | 數量 |
|------|------|
| 總 Task 數 | 23 |
| 模組數 | 10 (config, error, db, cache, tunnel, ratelimit, ssh, web, services, infra) |
| 單元測試場景 | ~140 |
| 整合測試場景 | 1 (full lifecycle) |
| 依賴層數 | 8 (Layer 0–7) |
