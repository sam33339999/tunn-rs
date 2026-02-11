# k6 Load Tests

This folder contains Phase 2 load and smoke scripts for `tunn-rs`.

## Prerequisites

1. API is running: `http://localhost:3000`
2. Database is reachable
3. For proxy load test, an SSH reverse tunnel is already connected

## Scripts

- `api-smoke.js`: one-shot API flow validation (register -> create tunnel -> stats/metrics -> delete)
- `api-load.js`: sustained API load against health/metrics plus periodic protected endpoints
- `proxy-load.js`: request load against tunnel proxy host

## Quick commands

```bash
# 1) Smoke
k6 run k6/api-smoke.js

# 2) API load (moderate)
LOAD_VUS=30 LOAD_DURATION=2m k6 run k6/api-load.js

# 3) Proxy load (requires active tunnel)
PROXY_HOST=<subdomain>.localhost EXPECT_PROXY_UP=true k6 run k6/proxy-load.js
```

## Tunables

Common:
- `BASE_URL` (default: `http://localhost:3000`)
- `PASSWORD` (default: `password12345`)

`api-load.js`:
- `LOAD_VUS` (default: `20`)
- `LOAD_DURATION` (default: `60s`)
- `LOAD_SLEEP_MS` (default: `50`)
- `LOAD_PROTECTED_EVERY` (default: `10`)
- `LOAD_CREATE_TUNNEL` (default: `false`, setup phase only register/login)

`proxy-load.js`:
- `PROXY_BASE_URL` (default: `http://localhost:3000`)
- `PROXY_HOST` (required, e.g. `demo.localhost`)
- `PROXY_PATH` (default: `/`)
- `EXPECT_PROXY_UP` (default: `false`)
- `INCLUDE_ACK_COOKIE` (default: `true`)
- `PROXY_VUS` (default: `30`)
- `PROXY_DURATION` (default: `60s`)
- `PROXY_SLEEP_MS` (default: `20`)

## Notes about rate limiting

The protected API routes are guarded by global and subdomain rate limits. For higher throughput tests, increase service-side limits in `.env`, for example:

```bash
DEFAULT_RATE_LIMIT_RPS=200
DEFAULT_RATE_LIMIT_BURST=400
IP_BLOCK_THRESHOLD=1000
```

Then restart the service before running k6.

`api-load.js` marks protected endpoint statuses `200/429/403` as expected (via `responseCallback`), so `http_req_failed` focuses more on transport/server failures instead of intentional throttling.
