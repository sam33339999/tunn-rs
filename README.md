# tunn-rs

Rust implementation of an SSH tunnel service API.

## Local setup

1. Copy environment file:

```bash
cp .env.example .env
```

2. Start infrastructure (PostgreSQL + Caddy):

```bash
docker compose up -d
```

Optional: run API in Docker too:

```bash
docker compose --profile app up -d
```

3. Start API server:

```bash
cargo run
```

4. Open API playground:

- [http://localhost:3000/playground](http://localhost:3000/playground)
- [http://api.localhost/playground](http://api.localhost/playground)

## Bruno collection

- Collection: `bruno/tunn-rs/bruno.json`
- Environments:
  - `bruno/tunn-rs/environments/local.bru` (direct `localhost:3000`)
  - `bruno/tunn-rs/environments/docker.bru` (via `api.localhost`)

## Runtime tunnel check

1. Create a tunnel via API (`POST /tunnels`) and keep `subdomain` + `token`.
2. Add your own public key to the tunnel (`POST /tunnels/:subdomain/keys`).
3. Start SSH reverse tunnel:

```bash
ssh -i ~/.ssh/id_ed25519 -N -R 0:localhost:3000 <subdomain>:<token>@tunnel.localhost -p 2222
```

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
  - `GET /stats/server`

## Stop infra

```bash
docker compose down
```
