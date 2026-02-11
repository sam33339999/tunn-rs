# Phase 2 Checkpoint (Paused for Phase 3)

Date: 2026-02-11

## Done

- Monitoring API:
  - `GET /tunnels/:subdomain/stats`
  - `GET /stats/server`
  - `GET /metrics` (Prometheus)
- Cache observability:
  - Split cache entries/hit ratio
  - Global + per-cache hits/misses in stats and metrics
- Hardening knobs:
  - `WEB_TCP_BACKLOG`
  - `HTTP_CONCURRENCY_LIMIT` (default disabled: `0`)
  - DB pool tuning env vars (`DB_POOL_*`)
- CSP-safe frontend assets for playground (external CSS/JS)
- k6 suites and benchmark evidence for 100/300/600/1000 VU

Reference report: `reports/phase2-hardening-report-2026-02-11.md`

## Missing

- Structured JSON logging standardization (schema + output mode)
- Memory profiling and allocation hotspot evidence
- Cache-warm scenario benchmarks (SSH auth/fingerprint path)
- PRD strict acceptance target still unmet:
  - `1000+ concurrency` with `P95 < 10ms`

## To Resume Later

1. Enable structured JSON logs and document field contract.
2. Add memory profiling workflow and capture artifacts.
3. Add cache-warm benchmark scenario and compare hit/miss trend.
4. Re-run 1000 VU benchmark after 1-3 and update hardening report.
