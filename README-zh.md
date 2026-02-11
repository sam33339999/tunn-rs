# tunn-rs（繁體中文說明）

Rust 實作的 SSH Tunnel 服務 API。

## 目前完成進度

- MVP 主要流程可用：註冊/登入、Tunnel CRUD、SSH 公鑰驗證、Token 驗證、反向代理。
- Phase 2 hardening 部分完成：metrics/stats、LRU 快取可觀測、load test 基線。
- Phase 3 Console 可用（`/app`）：可做 tunnel/key/設定/stats 操作。
- 軟刪除後可重建同名 subdomain（刪除時會釋放原名稱）。

## 系統架構圖

```mermaid
flowchart LR
  client["瀏覽器 / API Client"]
  sshcli["SSH Client"]
  caddy["Caddy 反向代理 TLS"]
  api["tunn-rs Web API 與 SSH Server"]
  cache["LRU Cache Moka Tunnel Fingerprint Rate Override"]
  pg["PostgreSQL"]
  registry["記憶體 Tunnel Registry"]

  client -->|HTTP/HTTPS| caddy
  caddy -->|Reverse proxy| api
  sshcli -->|SSH 反向隧道 port 2222| api
  api <--> cache
  api <--> pg
  api <--> registry
```

## 資料流

### 1. 建立 Tunnel

```mermaid
sequenceDiagram
  participant U as "使用者 / Console UI"
  participant A as "tunn-rs API"
  participant DB as "PostgreSQL"
  participant C as "LRU Cache"

  U->>A: "POST /tunnels（JWT）"
  A->>DB: "檢查配額與 subdomain 是否可用"
  DB-->>A: "可建立"
  A->>DB: "寫入 tunnel + token"
  DB-->>A: "建立完成"
  A->>C: "寫入 tunnel 快取"
  A-->>U: "201 + credentials(token, ssh_command)"
```

### 2. SSH 驗證與 Tunnel 註冊

```mermaid
sequenceDiagram
  participant S as "SSH Client"
  participant A as "tunn-rs SSH Server"
  participant C as "LRU Cache"
  participant DB as "PostgreSQL"
  participant R as "Tunnel Registry"

  S->>A: "SSH 連線（username=subdomain:token + pubkey）"
  A->>C: "查 tunnel/token 與 fingerprint"
  alt "快取未命中"
    A->>DB: "查 tunnel 與授權公鑰"
    DB-->>A: "資料回傳"
    A->>C: "回寫快取"
  end
  A->>R: "註冊活躍 reverse tunnel（port mapping）"
  A-->>S: "驗證成功 + 可開始轉發"
```

### 3. 公網 HTTP 請求代理

```mermaid
sequenceDiagram
  participant B as "瀏覽器"
  participant Y as "Caddy"
  participant A as "tunn-rs Web"
  participant R as "Tunnel Registry"
  participant S as "SSH tunnel 到本地服務"

  B->>Y: "GET https://{subdomain}.{domain}"
  Y->>A: "反向代理請求"
  A->>R: "解析 subdomain -> 活躍 tunnel"
  R-->>A: "runtime tunnel 資訊"
  A->>S: "透過 SSH 轉發 HTTP/WebSocket"
  S-->>A: "上游回應"
  A-->>Y: "代理回應"
  Y-->>B: "HTTP 回應"
```

## 快速開始

1. 建立環境檔：

```bash
cp .env.example .env
```

或：

```bash
make init-env
```

2. （可選）放入你的 wildcard 憑證到 `certs/`：

- `certs/tls.crt`
- `certs/tls.key`

如檔名不同，請在 `.env` 設定：

- `TLS_CERT_FILE=你的crt檔名`
- `TLS_KEY_FILE=你的key檔名`

3. 啟動服務（推薦使用 Make）：

```bash
make up            # postgres + caddy
make up-app        # postgres + caddy + app
make up-monitoring # postgres + caddy + prometheus + grafana
make up-full       # 全部
```

資料庫連線說明：
- `DATABASE_URL`：給本機 `cargo run` 使用（連 `localhost`）。
- `DATABASE_URL_DOCKER`：給 Docker app 容器使用（連 compose 內的 `postgres` 服務名）。

若你不跑 Docker app，也可本機啟動 API：

```bash
cargo run
```

4. 打開頁面：

- API Playground（直連 API）：[http://localhost:3000/playground](http://localhost:3000/playground)
- 經 Caddy（HTTP）：[http://api.localhost/playground](http://api.localhost/playground)
- 經 Caddy（HTTPS）：[https://api.localhost/playground](https://api.localhost/playground)
- Console UI：[http://localhost:3000/app](http://localhost:3000/app)

## Makefile 指令

```bash
make help
make init-env
make up
make up-app
make up-monitoring
make up-full
make rebuild-app
make ps
make logs
make down
```

## TLS 憑證模式（Caddy）

本專案由 `scripts/caddy-entrypoint.sh` 啟動 Caddy，會自動偵測 `/certs` 目錄：

- HTTPS 模式：
  - 條件：`${TLS_CERT_DIR}/${TLS_CERT_FILE}` 與 `${TLS_CERT_DIR}/${TLS_KEY_FILE}` 都存在
  - 行為：提供 `https://api.<BASE_DOMAIN>`、`https://<BASE_DOMAIN>`、`https://*.<BASE_DOMAIN>`
  - 行為：HTTP 會自動 308 轉到 HTTPS
- HTTP 模式：
  - 條件：憑證或私鑰檔缺少任一個
  - 行為：提供 `http://api.<BASE_DOMAIN>`、`http://<BASE_DOMAIN>`、`http://*.<BASE_DOMAIN>`

正式環境建議：

- `BASE_DOMAIN=你的網域`
- 將購買的 wildcard cert/key 放到 `certs/`
- 視需求調整 `TLS_CERT_FILE` / `TLS_KEY_FILE`

## Runtime Tunnel 驗證流程

1. 呼叫 `POST /tunnels` 建立 tunnel，記下 `subdomain` 與 `token`
2. 呼叫 `POST /tunnels/:subdomain/keys` 上傳你的 SSH 公鑰
3. 開 SSH reverse tunnel：

```bash
ssh -i ~/.ssh/id_ed25519 -N -R 0:localhost:3000 <subdomain>:<token>@<SSH_CONNECT_HOST> -p 2222
```

`<SSH_CONNECT_HOST>` 來自 `.env` 的 `SSH_CONNECT_HOST`（獨立於 `BASE_DOMAIN`）。

4. 開 `http://<subdomain>.localhost` 驗證轉發：
- 首次會看到 phishing interstitial
- 點擊 continue 後會進到 tunnel 目標服務

## 主要 API（摘要）

公開端點：

- `POST /auth/register`
- `POST /auth/login`
- `GET /health`
- `GET /metrics`
- `GET /playground`

需 JWT（Bearer）：

- `POST /tunnels`
- `GET /tunnels`
- `GET /tunnels/:subdomain`
- `PATCH /tunnels/:subdomain`
- `DELETE /tunnels/:subdomain`
- `POST /tunnels/:subdomain/rotate-token`
- `POST /tunnels/:subdomain/keys`
- `DELETE /tunnels/:subdomain/keys/:key_id`
- `GET /tunnels/:subdomain/stats`
- `GET /tunnels/:subdomain/stats/history?from=YYYY-MM-DD&to=YYYY-MM-DD`
- `GET /stats/server`

## 刪除行為（重要）

- `DELETE /tunnels/:subdomain` 是軟刪除（`status=deleted`）
- 刪除後系統會將舊記錄改成內部 tombstone subdomain，原本名稱可再次建立
- `connection_logs` 與 `traffic_stats` 預設保留，不會被此 API 清空

## 監控與壓測

- Prometheus: [http://localhost:9090](http://localhost:9090)
- Grafana: [http://localhost:3001](http://localhost:3001)（`admin/admin`）
- k6 腳本：`k6/api-smoke.js`、`k6/api-load.js`、`k6/proxy-load.js`

## 關閉服務（避免 network 殘留）

請用：

```bash
make down
```

它會執行：

```bash
docker compose --profile app --profile monitoring down --remove-orphans
```

這可避免常見問題：`Network tunn-rs_default Resource is still in use`（通常是 profile 容器尚未關閉）。
