# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build & Development Commands

```bash
cargo build                    # Build the project
cargo run                      # Run the service
cargo test                     # Run all tests
cargo test <test_name>         # Run a single test
cargo clippy                   # Lint
cargo fmt                      # Format code
cargo fmt -- --check           # Check formatting without modifying
```

Rust edition: 2024. Requires Rust 1.85+.

## Project Overview

tunn-rs is an SSH tunnel service (similar to ngrok) built in Rust. It exposes local dev environments to the public internet via SSH tunnels with automatic HTTPS.

## Architecture

The service has three main server components running concurrently:

- **Web API (Axum, :3000)** — RESTful API + admin UI for tunnel CRUD, user auth (JWT), key management, and stats
- **SSH Server (Russh, :2222)** — Handles SSH connections with 3-layer auth (SSH public key + secret token + authorized key fingerprint check), establishes reverse tunnels via `tcpip_forward`
- **Reverse Proxy (Caddy 2)** — SSL termination with Let's Encrypt wildcard cert, routes `*.domain.com` traffic to the SSH server's internal TCP listeners

### Core Runtime Model

- **TunnelRegistry** (`Arc<RwLock<HashMap<String, Arc<Tunnel>>>>`) — Thread-safe map of subdomain → running Tunnel objects. Each Tunnel holds an internal TCP listener (127.0.0.1:random_port), a Token Bucket rate limiter (governor), activity timestamps, and SSH connection handle.
- **LRU Cache (Moka)** — Caches tunnel configs, SSH key fingerprints, and rate limit overrides (10K entries, 5min TTL) to avoid DB round-trips on every request.
- **Background Cleaner** — Scans every 60s, destroys tunnels idle >2h or alive >24h.

### Planned Module Structure

```
src/
├── main.rs              # Boots SSH + Web servers
├── config.rs            # Env-based config (rate limits, timeouts, ports)
├── error.rs             # Unified error types
├── db/                  # SQLx models, queries, migrations (PostgreSQL)
├── cache/               # Moka LRU cache layer
├── tunnel/              # Registry, model, cleaner
├── ratelimit/           # Token Bucket (governor), IP blocker, per-subdomain overrides
├── ssh/                 # Russh server, auth handler, reverse tunnel, WebSocket detection
├── web/                 # Axum routes, handlers, middleware (JWT, security headers, phishing interstitial)
└── services/            # Business logic (tunnel, key, stats services)
```

## Key Tech Stack

| Purpose | Crate |
|---------|-------|
| Async runtime | tokio |
| HTTP framework | axum 0.7 |
| SSH server | russh 0.45 |
| Database | sqlx 0.8 (PostgreSQL 14+, compile-time checked SQL) |
| Cache | moka 0.12 |
| Rate limiting | governor 0.6 |
| Logging | tracing |

## Authentication Flow

SSH connections use username format `subdomain:token`. Server parses this, then verifies: (1) subdomain exists and is active, (2) token matches, (3) SSH public key fingerprint is in the tunnel's authorized_keys list. Cache is checked first, DB as fallback.

## Infrastructure

- PostgreSQL for persistence (tunnels, users, keys, logs, stats)
- Caddy 2 for reverse proxy + automatic wildcard SSL
- Docker Compose for local dev environment
- Config via environment variables (see `prd.md` Appendix B for full list)
