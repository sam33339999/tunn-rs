-- Release old subdomains for soft-deleted tunnels so names can be reused.
-- This keeps records while removing uniqueness conflicts on user-facing names.
UPDATE tunnels
SET
    subdomain = 'z' || id::text || '-deleted',
    updated_at = NOW()
WHERE status = 'deleted';
