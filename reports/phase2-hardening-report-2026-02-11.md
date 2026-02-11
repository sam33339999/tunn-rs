# Phase 2 Hardening Report (2026-02-11)

## Scope

This report summarizes Phase 2 hardening progress for:

- Observability (`/stats/server`, `/metrics`, Bruno + k6 validation)
- Runtime and DB tuning knobs
- Load-test behavior at 100/300/600/1000 VUs
- Remaining Phase 2 gaps from `prd.md`

## Test Profile

- Date: 2026-02-11
- Duration per stage: 20s
- Script: `k6/api-load.js`
- Common env:
  - `BASE_URL=http://localhost:38080`
  - `LOAD_PROTECTED_EVERY=10`
  - `LOAD_SLEEP_MS=0` (for apples-to-apples with previous hardening run)

Reference outputs:

- Previous run set: `/tmp/k6-hardening2-{100,300,600,1000}.json`
- Current run set: `/tmp/k6-phase2-callback0-{100,300,600,1000}.json`

## Benchmark Comparison

| VU | Hardening2 P95 (ms) | Current P95 (ms) | Delta | Hardening2 http_reqs | Current http_reqs | Delta |
|---|---:|---:|---:|---:|---:|---:|
| 100 | 9.336 | 13.774 | +47.54% | 261,824 | 252,623 | -3.51% |
| 300 | 45.488 | 50.308 | +10.60% | 236,500 | 234,823 | -0.71% |
| 600 | 199.511 | 114.805 | -42.46% | 143,894 | 232,395 | +61.50% |
| 1000 | 199.606 | 195.467 | -2.07% | 213,510 | 217,045 | +1.66% |

### Key Read

- Major regression at 600 VU was recovered (large p95 drop + throughput increase).
- 1000 VU is slightly improved vs previous set.
- `http_req_failed` now better reflects transport/server failure (not 429/403 throttling noise) after `responseCallback` adjustment in `k6/api-load.js`.

## Recommended Defaults (Current)

Keep the following as baseline defaults:

- `WEB_TCP_BACKLOG=2048`
- `HTTP_CONCURRENCY_LIMIT=0` (disabled by default; enable only with validated value)
- `DB_POOL_MAX_CONNECTIONS=50`
- `DB_POOL_MIN_CONNECTIONS=5`
- `DB_POOL_ACQUIRE_TIMEOUT_SECS=10`
- `DB_POOL_IDLE_TIMEOUT_SECS=600`
- `DB_POOL_MAX_LIFETIME_SECS=3600`

For load test profile (not production defaults), use a dedicated env profile to avoid rate-limit noise, e.g. raise:

- `DEFAULT_RATE_LIMIT_RPS`
- `DEFAULT_RATE_LIMIT_BURST`
- `IP_BLOCK_THRESHOLD`

## Observability Status

Implemented and validated:

- `/stats/server` includes:
  - entries/hit-ratio split
  - `cache_hits`/`cache_misses`
  - per-cache `*_hits`/`*_misses`
- `/metrics` includes:
  - `cache_tunnel_*`, `cache_fingerprint_*`, `cache_rate_override_*`
  - DB query histogram and SSH/rate-limit counters
- Bruno `server-stats` request exports new cache fields to env vars
- Playground moved to external assets (`/playground.css`, `/playground.js`) to avoid strict CSP inline blocking

## Phase 2 Gap Check (from `prd.md`)

### Week 5: Monitoring

- `TunnelStats` realtime stats: **Done**
- `/stats` JSON endpoints: **Done**
- Server global stats endpoint: **Done**
- Prometheus metrics export: **Done**
- Structured logging: **Partial**
  - `tracing` exists with structured fields in many call sites
  - JSON log output mode and log schema contract are not finalized

### Week 6: Performance

- Cache tuning + hit-ratio monitoring: **Partial**
  - Metrics are present
  - Scenario-driven cache warmup test plan still missing
- Connection pooling optimization: **Done** (env-driven SQLx pool tuning)
- k6 load test (1000 concurrency): **Done** (repeatable scripts + outputs)
- Memory profiling: **Not done**

### Phase 2 acceptance note

`prd.md` target says: `1000+ concurrency + P95 < 10ms`.  
Current 1000-VU API-load p95 is about **195ms**, so this strict target is **not yet met**.

## Risks

- High-concurrency tail latency remains above aggressive target.
- Transport resets still appear under heavy load bursts.
- Cache hit ratio may look low in API-only runs that do not exercise SSH auth cache paths.
- No memory profile evidence yet (heap growth, allocation hot spots, fragmentation).

## Recommended Next Steps (Priority)

1. Finalize structured JSON logging mode (`tracing_subscriber` json formatter + field schema).
2. Add memory profiling pass (heap and allocation hotspots) and attach evidence to this report.
3. Add cache-warm benchmark scenario (SSH auth and rate-override lookup path) so LRU hit/miss becomes actionable.
4. Re-run 1000 VU after (1)-(3) and update this report with before/after.
5. Start P2 expansion planning items (if in-scope now): F15 custom domain, F16 advanced monitoring/alerts, F17 CLI.
