# TLS certificate directory

Place your certificate files in this directory when you want Caddy to serve HTTPS.

Default file names:

- `tls.crt`
- `tls.key`

You can override file names via `.env`:

- `TLS_CERT_FILE`
- `TLS_KEY_FILE`

If both files are present, Caddy starts in HTTPS mode and redirects HTTP to HTTPS.
If either file is missing, Caddy starts in HTTP-only mode for local testing.
