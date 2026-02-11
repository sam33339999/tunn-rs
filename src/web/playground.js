let jwt = localStorage.getItem("tunn_rs_jwt") || "";
let latestTunnel = {
  subdomain: "",
  token: "",
};

const tokenEl = document.getElementById("token");
const setToken = (token) => {
  jwt = token || "";
  if (jwt) {
    localStorage.setItem("tunn_rs_jwt", jwt);
    tokenEl.textContent = jwt;
  } else {
    localStorage.removeItem("tunn_rs_jwt");
    tokenEl.textContent = "(not logged in)";
  }
};

setToken(jwt);

function baseUrl() {
  return document.getElementById("baseUrl").value.trim();
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function parseRetryAfterMs(payload) {
  if (!payload || typeof payload !== "object") return 0;
  const nested = payload.error?.details?.retry_after_ms;
  const direct = payload.error?.retry_after_ms;
  const value = Number(nested ?? direct ?? 0);
  return Number.isFinite(value) && value > 0 ? value : 0;
}

async function callApi(path, options = {}, auth = false, attempt = 0) {
  const headers = Object.assign({ "Content-Type": "application/json" }, options.headers || {});
  if (auth && jwt) {
    headers["Authorization"] = `Bearer ${jwt}`;
  }

  const response = await fetch(`${baseUrl()}${path}`, { ...options, headers });
  const text = await response.text();
  let json;
  try {
    json = JSON.parse(text);
  } catch {
    json = { raw: text };
  }

  if (response.status === 429 && attempt < 2) {
    const retryAfterMs = parseRetryAfterMs(json);
    if (retryAfterMs > 0) {
      await sleep(retryAfterMs);
      return callApi(path, options, auth, attempt + 1);
    }
  }

  return { status: response.status, json };
}

function show(id, payload) {
  document.getElementById(id).textContent = JSON.stringify(payload, null, 2);
}

function buildSshCommandFromState() {
  const subdomain =
    document.getElementById("flowSubdomain").value.trim() ||
    latestTunnel.subdomain ||
    document.getElementById("runtimeSubdomain").value.trim();
  const token = document.getElementById("flowToken").value.trim() || latestTunnel.token;
  const keyPath = document.getElementById("sshKeyPath").value.trim() || "~/.ssh/id_ed25519";
  const localPort = document.getElementById("sshLocalPort").value.trim() || "3000";
  const sshHost = document.getElementById("sshHost").value.trim() || "127.0.0.1";
  const sshPort = document.getElementById("sshPort").value.trim() || "2222";

  if (!subdomain || !token) {
    return null;
  }

  return `ssh -o IdentitiesOnly=yes -i ${keyPath} -N -R 0:localhost:${localPort} -l "${subdomain}:${token}" ${sshHost} -p ${sshPort}`;
}

function buildSshTemplateCommand() {
  const keyPath = document.getElementById("sshKeyPath").value.trim() || "~/.ssh/id_ed25519";
  const localPort = document.getElementById("sshLocalPort").value.trim() || "3000";
  const sshHost = document.getElementById("sshHost").value.trim() || "127.0.0.1";
  const sshPort = document.getElementById("sshPort").value.trim() || "2222";
  const subdomain = document.getElementById("flowSubdomain").value.trim() || "<subdomain>";
  const token = document.getElementById("flowToken").value.trim() || "<tunnel_token>";
  return `ssh -o IdentitiesOnly=yes -i ${keyPath} -N -R 0:localhost:${localPort} -l "${subdomain}:${token}" ${sshHost} -p ${sshPort}`;
}

function renderFlowResult(extra = "") {
  const subdomain =
    document.getElementById("flowSubdomain").value.trim() ||
    latestTunnel.subdomain ||
    document.getElementById("runtimeSubdomain").value.trim();
  const token = document.getElementById("flowToken").value.trim() || latestTunnel.token;
  const cmd = buildSshCommandFromState();
  const lines = [];

  lines.push("Step 1: POST /auth/register or /auth/login");
  lines.push("Step 2: POST /tunnels");
  lines.push("Step 3: POST /tunnels/<subdomain>/keys with your ssh_public_key");
  lines.push("");
  lines.push(`subdomain: ${subdomain || "(not created yet)"}`);
  lines.push(`token: ${token ? `${token.slice(0, 16)}...` : "(not created yet)"}`);
  lines.push("");
  if (cmd) {
    lines.push("SSH command:");
    lines.push(cmd);
    lines.push("");
    lines.push("Verify URL:");
    lines.push(`http://${subdomain}.localhost/`);
  } else {
    lines.push("SSH command template:");
    lines.push(buildSshTemplateCommand());
    lines.push("");
    lines.push("Fill Subdomain + Tunnel Token above, or create tunnel from this page.");
  }

  if (extra) {
    lines.push("");
    lines.push(extra);
  }

  document.getElementById("flowResult").textContent = lines.join("\n");
}

document.getElementById("clearToken").onclick = () => setToken("");

document.getElementById("register").onclick = async () => {
  const payload = {
    email: document.getElementById("email").value,
    username: document.getElementById("username").value,
    password: document.getElementById("password").value,
  };
  const result = await callApi(
    "/auth/register",
    {
      method: "POST",
      body: JSON.stringify(payload),
    },
    false,
  );
  if (result.json.token) setToken(result.json.token);
  show("authResult", result);
};

document.getElementById("login").onclick = async () => {
  const payload = {
    email: document.getElementById("email").value,
    password: document.getElementById("password").value,
  };
  const result = await callApi(
    "/auth/login",
    {
      method: "POST",
      body: JSON.stringify(payload),
    },
    false,
  );
  if (result.json.token) setToken(result.json.token);
  show("authResult", result);
};

document.getElementById("createTunnel").onclick = async () => {
  const payload = {
    subdomain: document.getElementById("subdomain").value || null,
  };
  const result = await callApi(
    "/tunnels",
    {
      method: "POST",
      body: JSON.stringify(payload),
    },
    true,
  );
  show("tunnelResult", result);

  const createdSubdomain = result.json?.tunnel?.subdomain;
  const createdToken = result.json?.credentials?.token;
  if (createdSubdomain) {
    document.getElementById("keysSubdomain").value = createdSubdomain;
    document.getElementById("statsSubdomain").value = createdSubdomain;
    document.getElementById("runtimeSubdomain").value = createdSubdomain;
    document.getElementById("flowSubdomain").value = createdSubdomain;
    latestTunnel.subdomain = createdSubdomain;
  }
  if (createdToken) {
    document.getElementById("flowToken").value = createdToken;
    latestTunnel.token = createdToken;
  }
  renderFlowResult();
};

document.getElementById("listTunnels").onclick = async () => {
  const result = await callApi("/tunnels", { method: "GET" }, true);
  show("tunnelResult", result);
};

document.getElementById("rotateTunnelToken").onclick = async () => {
  const subdomain =
    document.getElementById("keysSubdomain").value.trim() ||
    document.getElementById("flowSubdomain").value.trim() ||
    document.getElementById("runtimeSubdomain").value.trim();

  if (!subdomain) {
    show("tunnelResult", { error: "subdomain is required to rotate token" });
    return;
  }

  const result = await callApi(
    `/tunnels/${encodeURIComponent(subdomain)}/rotate-token`,
    {
      method: "POST",
    },
    true,
  );
  show("tunnelResult", result);

  const newToken = result.json?.new_token;
  if (result.status === 200 && newToken) {
    document.getElementById("flowSubdomain").value = subdomain;
    document.getElementById("flowToken").value = newToken;
    latestTunnel.subdomain = subdomain;
    latestTunnel.token = newToken;
    renderFlowResult("Token rotated. Use the updated SSH command.");
  }
};

document.getElementById("addKey").onclick = async () => {
  const subdomain = document.getElementById("keysSubdomain").value;
  const payload = {
    key_name: document.getElementById("newKeyName").value,
    ssh_public_key: document.getElementById("publicKey").value,
  };
  const result = await callApi(
    `/tunnels/${encodeURIComponent(subdomain)}/keys`,
    {
      method: "POST",
      body: JSON.stringify(payload),
    },
    true,
  );

  if (result.json?.id) {
    document.getElementById("removeKeyId").value = result.json.id;
  }

  show("keysResult", result);
  if (result.status === 201) {
    renderFlowResult("Public key uploaded. You can run SSH command now.");
  }
};

document.getElementById("removeKey").onclick = async () => {
  const subdomain = document.getElementById("keysSubdomain").value;
  const keyId = document.getElementById("removeKeyId").value;
  const result = await callApi(
    `/tunnels/${encodeURIComponent(subdomain)}/keys/${encodeURIComponent(keyId)}`,
    {
      method: "DELETE",
    },
    true,
  );
  show("keysResult", result);
};

document.getElementById("getTunnelStats").onclick = async () => {
  const subdomain = document.getElementById("statsSubdomain").value;
  const result = await callApi(
    `/tunnels/${encodeURIComponent(subdomain)}/stats`,
    {
      method: "GET",
    },
    true,
  );
  show("statsResult", result);
};

document.getElementById("getServerStats").onclick = async () => {
  const result = await callApi("/stats/server", { method: "GET" }, true);
  show("statsResult", result);
};

document.getElementById("openTunnelUrl").onclick = () => {
  const subdomain = document.getElementById("runtimeSubdomain").value.trim();
  const rawPath = document.getElementById("runtimePath").value.trim() || "/";
  const path = rawPath.startsWith("/") ? rawPath : `/${rawPath}`;

  if (!subdomain) {
    show("runtimeResult", { error: "runtimeSubdomain is required" });
    return;
  }

  const url = `http://${subdomain}.localhost${path}`;
  window.open(url, "_blank");
  show("runtimeResult", {
    url,
    hint: "First visit shows phishing warning page. Click continue to pass through.",
  });
};

document.getElementById("buildSshCommand").onclick = () => {
  renderFlowResult();
};

document.getElementById("flowSubdomain").addEventListener("input", () => renderFlowResult());
document.getElementById("flowToken").addEventListener("input", () => renderFlowResult());
document.getElementById("sshKeyPath").addEventListener("input", () => renderFlowResult());
document.getElementById("sshLocalPort").addEventListener("input", () => renderFlowResult());
document.getElementById("sshHost").addEventListener("input", () => renderFlowResult());
document.getElementById("sshPort").addEventListener("input", () => renderFlowResult());

document.getElementById("copySshCommand").onclick = async () => {
  const cmd = buildSshCommandFromState();
  if (!cmd) {
    renderFlowResult("Cannot copy yet. Create tunnel first.");
    return;
  }

  try {
    await navigator.clipboard.writeText(cmd);
    renderFlowResult("SSH command copied to clipboard.");
  } catch (_) {
    renderFlowResult("Clipboard write failed. Copy from this panel manually.");
  }
};

renderFlowResult();
