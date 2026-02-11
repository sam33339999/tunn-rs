# tunn-rs

Rust implementation of an SSH tunnel service API.

## Current status

- MVP core flow is available: auth, tunnel CRUD, SSH key auth, token auth, reverse proxy.
- Phase 2 hardening is partially complete: metrics/stats, cache observability, load-test baseline.
- Phase 3 console is available at `/app` with tunnel/key/settings/stats operations.
- Soft-delete now releases the original subdomain name for re-creation.

## Architecture

```mermaid
flowchart LR
  client["Browser / API Client"]
  sshcli["SSH Client"]
  caddy["Caddy Reverse Proxy TLS"]
  api["tunn-rs Web API and SSH Server"]
  cache["LRU Cache Moka Tunnel Fingerprint Rate Override"]
  pg["PostgreSQL"]
  registry["In-memory Tunnel Registry"]

  client -->|HTTP/HTTPS| caddy
  caddy -->|Reverse proxy| api
  sshcli -->|SSH reverse tunnel port 2222| api
  api <--> cache
  api <--> pg
  api <--> registry
```

## Data flow

### 1. Create tunnel

```mermaid
sequenceDiagram
  participant U as "User / Console UI"
  participant A as "tunn-rs API"
  participant DB as "PostgreSQL"
  participant C as "LRU Cache"

  U->>A: "POST /tunnels (JWT)"
  A->>DB: "validate owner quota + subdomain availability"
  DB-->>A: "ok"
  A->>DB: "insert tunnel + token"
  DB-->>A: "created tunnel"
  A->>C: "cache tunnel metadata"
  A-->>U: "201 + credentials(token, ssh_command)"
```

### 2. SSH authentication and tunnel registration

```mermaid
sequenceDiagram
  participant S as "SSH Client"
  participant A as "tunn-rs SSH Server"
  participant C as "LRU Cache"
  participant DB as "PostgreSQL"
  participant R as "Tunnel Registry"

  S->>A: "SSH connect username=subdomain:token + pubkey"
  A->>C: "lookup tunnel/token + fingerprint"
  alt "cache miss"
    A->>DB: "load tunnel + authorized key"
    DB-->>A: "records"
    A->>C: "write cache"
  end
  A->>R: "register active reverse tunnel(port mapping)"
  A-->>S: "auth accepted + reverse forward ready"
```

### 3. Public HTTP request proxy

```mermaid
sequenceDiagram
  participant B as "Browser"
  participant Y as "Caddy"
  participant A as "tunn-rs Web"
  participant R as "Tunnel Registry"
  participant S as "SSH tunnel to local app"

  B->>Y: "GET https://{subdomain}.{domain}"
  Y->>A: "reverse proxy request"
  A->>R: "resolve subdomain -> active runtime"
  R-->>A: "runtime tunnel info"
  A->>S: "forward HTTP/WebSocket over SSH"
  S-->>A: "upstream response"
  A-->>Y: "proxied response"
  Y-->>B: "HTTP response"
```

## Local setup

1. Copy environment file:

```bash
cp .env.example .env
```

Or use:

```bash
make init-env
```

2. (Optional) Put wildcard TLS cert files under `certs/`:

- `certs/tls.crt`
- `certs/tls.key`

You can override file names with `.env` (`TLS_CERT_FILE`, `TLS_KEY_FILE`).

If both files exist, Caddy starts in HTTPS mode and redirects HTTP to HTTPS.  
If either file is missing, Caddy starts in HTTP-only mode for local testing.

3. Start infrastructure (PostgreSQL + Caddy):

```bash
docker compose up -d
```

Or use:

```bash
make up
```

Database URL note:
- `DATABASE_URL` is used when running API on host (`cargo run`).
- `DATABASE_URL_DOCKER` is used when running API in Docker (`make up-app` / profile `app`).

Optional: run API in Docker too:

```bash
docker compose --profile app up -d
```

Or use:

```bash
make up-app
```

Optional: start observability stack (Prometheus + Grafana):

```bash
docker compose --profile monitoring up -d
```

Or use:

```bash
make up-monitoring
```

4. Start API server:

```bash
cargo run
```

5. Open API playground:

- API direct: [http://localhost:3000/playground](http://localhost:3000/playground)
- Through Caddy (HTTP mode): [http://api.localhost/playground](http://api.localhost/playground)
- Through Caddy (HTTPS mode): [https://api.localhost/playground](https://api.localhost/playground)
- Console UI: [http://localhost:3000/app](http://localhost:3000/app) (Phase 3 Console UI)

Phase 3 Console highlights:
- Login/Register
- Tunnel list + create form + credential download
- Tunnel detail settings update (`rate_limit_*`, `idle_timeout_secs`, `max_lifetime_secs`)
- Tunnel stats mini-chart with auto refresh
- Public key library (browser-local) and attach selected keys during tunnel creation

### Hardening Knobs

Important `.env` tuning keys for Phase 2:
- `WEB_TCP_BACKLOG` (default `2048`)
- `HTTP_CONCURRENCY_LIMIT` (default `0`, disabled; set >0 to enable global cap)
- `DB_POOL_MAX_CONNECTIONS` / `DB_POOL_MIN_CONNECTIONS`
- `DB_POOL_ACQUIRE_TIMEOUT_SECS`
- `DB_POOL_IDLE_TIMEOUT_SECS` / `DB_POOL_MAX_LIFETIME_SECS`
- `SSH_CONNECT_HOST` (default `127.0.0.1` in `.env.example`)

Latest hardening report:
- `reports/phase2-hardening-report-2026-02-11.md`
- `reports/phase2-checkpoint.md`

## Bruno collection

- Collection: `bruno/tunn-rs/bruno.json`
- Environments:
  - `bruno/tunn-rs/environments/local.bru` (direct `localhost:3000`)
  - `bruno/tunn-rs/environments/docker.bru` (via `api.localhost`)

## TLS mode (Caddy)

Caddy is started by `scripts/caddy-entrypoint.sh` and auto-detects cert files from `/certs`:

- HTTPS mode:
  - condition: both `${TLS_CERT_DIR}/${TLS_CERT_FILE}` and `${TLS_CERT_DIR}/${TLS_KEY_FILE}` exist
  - behavior: serve `https://api.<BASE_DOMAIN>`, `https://<BASE_DOMAIN>`, `https://*.<BASE_DOMAIN>`
  - behavior: redirect `http://...` to `https://...`
- HTTP mode:
  - condition: cert or key file missing
  - behavior: serve `http://api.<BASE_DOMAIN>`, `http://<BASE_DOMAIN>`, `http://*.<BASE_DOMAIN>`

For production, set:

- `BASE_DOMAIN=yourdomain.com`
- put your purchased wildcard cert/key into `certs/`
- set `TLS_CERT_FILE` and `TLS_KEY_FILE` if file names differ from `tls.crt` / `tls.key`

## Runtime tunnel check

1. Create a tunnel via API (`POST /tunnels`) and keep `subdomain` + `token`.
2. Add your own public key to the tunnel (`POST /tunnels/:subdomain/keys`).
3. Start SSH reverse tunnel:

```bash
ssh -i ~/.ssh/id_ed25519 -N -R 0:localhost:3000 <subdomain>:<token>@<SSH_CONNECT_HOST> -p 2222
```

`<SSH_CONNECT_HOST>` comes from `SSH_CONNECT_HOST` config (independent from `BASE_DOMAIN`).

4. Open `http://<subdomain>.localhost`:
- First request shows the phishing interstitial page.
- After confirming, requests are proxied into the active SSH tunnel.

Bruno runtime verification requests:
- `bruno/tunn-rs/runtime/ack-interstitial.bru`
- `bruno/tunn-rs/runtime/proxy-root.bru`

## API notes

- Public endpoints:
  - `POST /auth/register`
  - `POST /auth/login`
  - `GET /health`
  - `GET /metrics` (Prometheus format)
  - `GET /playground`

- Protected endpoints (Bearer JWT):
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

`GET /stats/server` now includes LRU cache breakdown fields:
- `tunnel_cache_entries`, `fingerprint_cache_entries`, `rate_override_cache_entries`
- `cache_hits`, `cache_misses`
- `tunnel_cache_hits`, `tunnel_cache_misses`
- `fingerprint_cache_hits`, `fingerprint_cache_misses`
- `rate_override_cache_hits`, `rate_override_cache_misses`
- `tunnel_cache_hit_ratio`, `fingerprint_cache_hit_ratio`, `rate_override_cache_hit_ratio`

`GET /metrics` exposes Prometheus metrics, including:
- `db_query_duration_seconds{query,status}`
- `ssh_auth_failures_total{reason}`
- `cache_tunnel_entries`, `cache_fingerprint_entries`, `cache_rate_override_entries`
- `cache_tunnel_hits`, `cache_tunnel_misses`
- `cache_fingerprint_hits`, `cache_fingerprint_misses`
- `cache_rate_override_hits`, `cache_rate_override_misses`
- `cache_tunnel_hit_ratio`, `cache_fingerprint_hit_ratio`, `cache_rate_override_hit_ratio`

Delete behavior note:
- `DELETE /tunnels/:subdomain` is soft delete (`status=deleted`).
- Deleted tunnel records are renamed to internal tombstone subdomains, so the original subdomain can be created again.
- `connection_logs` and `traffic_stats` are retained by design and are not purged by this endpoint.

Quick LRU observation:

```bash
curl -sS -H "Authorization: Bearer $JWT" http://localhost:3000/stats/server \
  | jq '.server | {cache_entries, cache_hits, cache_misses, tunnel_cache_entries, tunnel_cache_hits, tunnel_cache_misses}'

curl -sS http://localhost:3000/metrics \
  | rg 'cache_(tunnel|fingerprint|rate_override)_(entries|hits|misses|hit_ratio)'
```

Monitoring URLs:
- Prometheus: [http://localhost:9090](http://localhost:9090)
- Grafana: [http://localhost:3001](http://localhost:3001) (`admin` / `admin`)

## k6 load tests

Scripts are in `k6/`:
- `k6/api-smoke.js`
- `k6/api-load.js`
- `k6/proxy-load.js`

Quick run examples:

```bash
k6 run k6/api-smoke.js
LOAD_VUS=30 LOAD_DURATION=2m k6 run k6/api-load.js
PROXY_HOST=<subdomain>.localhost EXPECT_PROXY_UP=true k6 run k6/proxy-load.js
```

For tunables and rate-limit notes, see `k6/README.md`.

## Stop infra

```bash
make down
```

`make down` always runs:

```bash
docker compose --profile app --profile monitoring down --remove-orphans
```

This avoids the common issue where `tunn-rs-app` (profile service) is still running and blocks network removal (`Network tunn-rs_default Resource is still in use`).
