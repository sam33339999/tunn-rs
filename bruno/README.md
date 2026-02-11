# Bruno Collection

Collection path: `bruno/tunn-rs`

## Quick start

1. Open Bruno and import `bruno/tunn-rs/bruno.json`.
2. Select environment `environments/local.bru`.
3. Run requests in order:
   - `health-check`
   - `auth/register` (or `auth/login`)
   - `tunnels/create-tunnel`
   - `tunnels/list-tunnels`
   - `tunnels/get-tunnel-detail`
   - `tunnels/rotate-token` (optional, for token rotation flow)
   - `tunnels/tunnel-stats`
   - `tunnels/tunnel-stats-history` (optional; set `historyFrom/historyTo` as `YYYY-MM-DD`)
   - `tunnels/server-stats`
   - `keys/add-key` (set a real `sshPublicKey` in env first)
   - `keys/remove-key`
   - `tunnels/delete-tunnel`
   - `metrics/prometheus-metrics`
4. Runtime tunnel check (after SSH client is connected):
   - `runtime/ack-interstitial`
   - `runtime/proxy-root`

The `token`, `tunnelSubdomain`, and `keyId` values are captured from response scripts.

`tunnels/server-stats` also captures cache observability fields:
- `cacheEntries`
- `cacheHits`, `cacheMisses`
- `tunnelCacheEntries`
- `tunnelCacheHits`, `tunnelCacheMisses`
- `fingerprintCacheEntries`
- `fingerprintCacheHits`, `fingerprintCacheMisses`
- `rateOverrideCacheEntries`
- `rateOverrideCacheHits`, `rateOverrideCacheMisses`
