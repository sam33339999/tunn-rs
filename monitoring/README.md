# Monitoring Stack

This folder contains local observability config for Phase 2 hardening.

## Components

- Prometheus config: `monitoring/prometheus/prometheus.yml`
- Grafana provisioning: `monitoring/grafana/provisioning/`
- Grafana dashboard JSON: `monitoring/grafana/dashboards/tunn-rs-overview.json`

## Start

```bash
docker compose --profile monitoring up -d
```

## Access

- Prometheus: http://localhost:9090
- Grafana: http://localhost:3001 (admin/admin)

Prometheus scrapes both local development modes:
- Host-run API: `host.docker.internal:3000`
- Docker-run API: `app:3000`
