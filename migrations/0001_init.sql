CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email VARCHAR(255) UNIQUE NOT NULL,
    username VARCHAR(100) UNIQUE NOT NULL,
    password_hash VARCHAR(255) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS tunnels (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    owner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    subdomain VARCHAR(255) UNIQUE NOT NULL,
    secret_token VARCHAR(64) NOT NULL,
    status VARCHAR(20) NOT NULL DEFAULT 'active',
    rate_limit_rps INTEGER,
    rate_limit_burst INTEGER,
    idle_timeout_secs INTEGER,
    max_lifetime_secs INTEGER,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_connected_at TIMESTAMPTZ,

    CONSTRAINT tunnels_status CHECK (status IN ('active', 'paused', 'deleted')),
    CONSTRAINT subdomain_format CHECK (
        subdomain ~* '^[a-z0-9]([a-z0-9-]*[a-z0-9])?$'
    ),
    CONSTRAINT subdomain_length CHECK (
        length(subdomain) BETWEEN 3 AND 63
    ),
    CONSTRAINT token_length CHECK (length(secret_token) = 64),
    CONSTRAINT rate_limit_positive CHECK (
        (rate_limit_rps IS NULL OR rate_limit_rps > 0) AND
        (rate_limit_burst IS NULL OR rate_limit_burst > 0)
    ),
    CONSTRAINT timeout_positive CHECK (
        (idle_timeout_secs IS NULL OR idle_timeout_secs > 0) AND
        (max_lifetime_secs IS NULL OR max_lifetime_secs > 0)
    )
);

CREATE TABLE IF NOT EXISTS tunnel_authorized_keys (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tunnel_id UUID NOT NULL REFERENCES tunnels(id) ON DELETE CASCADE,
    key_name VARCHAR(100) NOT NULL,
    ssh_public_key TEXT NOT NULL,
    fingerprint VARCHAR(128) NOT NULL,
    is_owner BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_used_at TIMESTAMPTZ,

    UNIQUE (tunnel_id, fingerprint),
    CONSTRAINT key_name_length CHECK (length(key_name) BETWEEN 1 AND 100)
);

CREATE TABLE IF NOT EXISTS connection_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tunnel_id UUID NOT NULL REFERENCES tunnels(id) ON DELETE CASCADE,
    key_fingerprint VARCHAR(128) NOT NULL,
    connected_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    disconnected_at TIMESTAMPTZ,
    client_ip INET,
    bytes_sent BIGINT NOT NULL DEFAULT 0,
    bytes_received BIGINT NOT NULL DEFAULT 0,

    CONSTRAINT bytes_non_negative CHECK (bytes_sent >= 0 AND bytes_received >= 0)
);

CREATE TABLE IF NOT EXISTS traffic_stats (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tunnel_id UUID NOT NULL REFERENCES tunnels(id) ON DELETE CASCADE,
    date DATE NOT NULL,
    request_count BIGINT NOT NULL DEFAULT 0,
    bytes_transferred BIGINT NOT NULL DEFAULT 0,
    error_count BIGINT NOT NULL DEFAULT 0,
    websocket_upgrades BIGINT NOT NULL DEFAULT 0,
    unique_ips JSONB NOT NULL DEFAULT '[]'::jsonb,

    UNIQUE (tunnel_id, date),
    CONSTRAINT traffic_non_negative CHECK (
        request_count >= 0 AND
        bytes_transferred >= 0 AND
        error_count >= 0 AND
        websocket_upgrades >= 0
    )
);

CREATE TABLE IF NOT EXISTS ip_blocks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    ip_address INET NOT NULL UNIQUE,
    reason VARCHAR(255) NOT NULL,
    violation_count INTEGER NOT NULL DEFAULT 0,
    blocked_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL,

    CONSTRAINT violation_non_negative CHECK (violation_count >= 0),
    CONSTRAINT expires_after_blocked CHECK (expires_at > blocked_at)
);

CREATE TABLE IF NOT EXISTS reserved_subdomains (
    subdomain VARCHAR(255) PRIMARY KEY,
    reason VARCHAR(255) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT reserved_subdomain_format CHECK (
        subdomain ~* '^[a-z0-9]([a-z0-9-]*[a-z0-9])?$'
    )
);

INSERT INTO reserved_subdomains (subdomain, reason)
VALUES
    ('api', 'system'),
    ('www', 'system'),
    ('admin', 'system'),
    ('dashboard', 'system'),
    ('status', 'system'),
    ('health', 'system'),
    ('metrics', 'system'),
    ('stats', 'system')
ON CONFLICT (subdomain) DO NOTHING;

CREATE INDEX IF NOT EXISTS idx_tunnels_owner ON tunnels(owner_id);
CREATE INDEX IF NOT EXISTS idx_tunnels_subdomain ON tunnels(subdomain) WHERE status = 'active';
CREATE INDEX IF NOT EXISTS idx_tunnels_status ON tunnels(status);
CREATE INDEX IF NOT EXISTS idx_authorized_keys_tunnel ON tunnel_authorized_keys(tunnel_id);
CREATE INDEX IF NOT EXISTS idx_authorized_keys_fingerprint ON tunnel_authorized_keys(fingerprint);
CREATE INDEX IF NOT EXISTS idx_connection_logs_tunnel_time ON connection_logs(tunnel_id, connected_at DESC);
CREATE INDEX IF NOT EXISTS idx_traffic_stats_tunnel_date ON traffic_stats(tunnel_id, date DESC);
CREATE INDEX IF NOT EXISTS idx_ip_blocks_expires ON ip_blocks(expires_at);
