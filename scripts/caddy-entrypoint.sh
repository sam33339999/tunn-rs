#!/bin/sh
set -eu

: "${BASE_DOMAIN:=localhost}"
: "${CADDY_UPSTREAM:=host.docker.internal:3000}"
: "${TLS_CERT_DIR:=/certs}"
: "${TLS_CERT_FILE:=tls.crt}"
: "${TLS_KEY_FILE:=tls.key}"

CADDYFILE_PATH="/etc/caddy/Caddyfile"
CERT_PATH="${TLS_CERT_DIR}/${TLS_CERT_FILE}"
KEY_PATH="${TLS_CERT_DIR}/${TLS_KEY_FILE}"

echo "[caddy-entrypoint] BASE_DOMAIN=${BASE_DOMAIN}"
echo "[caddy-entrypoint] CADDY_UPSTREAM=${CADDY_UPSTREAM}"

if [ -f "${CERT_PATH}" ] && [ -f "${KEY_PATH}" ]; then
  echo "[caddy-entrypoint] TLS certificate detected, enabling HTTPS."
  cat > "${CADDYFILE_PATH}" <<EOF
{
  auto_https off
}

http://api.${BASE_DOMAIN}, http://${BASE_DOMAIN}, http://*.${BASE_DOMAIN} {
  redir https://{host}{uri} 308
}

https://api.${BASE_DOMAIN}, https://${BASE_DOMAIN}, https://*.${BASE_DOMAIN} {
  tls ${CERT_PATH} ${KEY_PATH}
  reverse_proxy ${CADDY_UPSTREAM}
}
EOF
else
  echo "[caddy-entrypoint] TLS certificate not found, using HTTP-only mode."
  cat > "${CADDYFILE_PATH}" <<EOF
{
  auto_https off
}

http://api.${BASE_DOMAIN}, http://${BASE_DOMAIN}, http://*.${BASE_DOMAIN} {
  reverse_proxy ${CADDY_UPSTREAM}
}
EOF
fi

exec caddy run --config "${CADDYFILE_PATH}" --adapter caddyfile
