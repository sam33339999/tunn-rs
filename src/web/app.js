var storageTokenKey = "tunn_rs_console_jwt";
var storageBaseUrlKey = "tunn_rs_console_base_url";
var storageKeyLibrary = "tunn_rs_pubkey_library";

var state = {
  jwt: localStorage.getItem(storageTokenKey) || "",
  lastCredential: null,
  history: [],
  autoStatsTimer: null,
  currentTunnelKeys: [],
  keyLibrary: []
};

function $(id) {
  return document.getElementById(id);
}

function nowIso() {
  return new Date().toISOString();
}

function toDateInputValue(date) {
  var year = date.getFullYear();
  var month = String(date.getMonth() + 1).padStart(2, "0");
  var day = String(date.getDate()).padStart(2, "0");
  return year + "-" + month + "-" + day;
}

function defaultHistoryFromDate() {
  var d = new Date();
  d.setDate(d.getDate() - 7);
  return toDateInputValue(d);
}

function defaultHistoryToDate() {
  return toDateInputValue(new Date());
}

function randomId() {
  return Date.now().toString(36) + "-" + Math.floor(Math.random() * 1000000).toString(36);
}

function parseOptionalInt(value) {
  var trimmed = (value || "").trim();
  if (!trimmed) return null;
  var n = parseInt(trimmed, 10);
  return Number.isFinite(n) ? n : null;
}

function setToken(token) {
  state.jwt = token || "";
  if (state.jwt) {
    localStorage.setItem(storageTokenKey, state.jwt);
    $("tokenPreview").textContent = state.jwt;
  } else {
    localStorage.removeItem(storageTokenKey);
    $("tokenPreview").textContent = "(not logged in)";
  }
}

function getBaseUrl() {
  var value = $("baseUrl").value.trim();
  return value || window.location.origin;
}

function setBaseUrl(url) {
  var value = (url || "").trim();
  $("baseUrl").value = value;
  localStorage.setItem(storageBaseUrlKey, value);
}

function show(id, payload) {
  $(id).textContent = JSON.stringify(payload, null, 2);
}

function parseRetryAfterMs(payload) {
  if (!payload || typeof payload !== "object") return 0;
  var nested = payload.error && payload.error.details && payload.error.details.retry_after_ms;
  var direct = payload.error && payload.error.retry_after_ms;
  var n = Number(nested || direct || 0);
  return Number.isFinite(n) && n > 0 ? n : 0;
}

function sleep(ms) {
  return new Promise(function (resolve) {
    setTimeout(resolve, ms);
  });
}

async function api(path, options, attempt) {
  var opts = options || {};
  var currentAttempt = attempt || 0;
  var headers = Object.assign({ "Content-Type": "application/json" }, opts.headers || {});

  if (opts.auth) {
    if (!state.jwt) {
      return { status: 401, json: { error: "missing jwt, please login first" } };
    }
    headers.Authorization = "Bearer " + state.jwt;
  }

  var response = await fetch(getBaseUrl() + path, {
    method: opts.method || "GET",
    headers: headers,
    body: opts.body ? JSON.stringify(opts.body) : undefined
  });

  var text = await response.text();
  var parsed;
  try {
    parsed = text ? JSON.parse(text) : {};
  } catch (_) {
    parsed = { raw: text };
  }

  if (response.status === 429 && currentAttempt < 2) {
    var retryAfterMs = parseRetryAfterMs(parsed);
    if (retryAfterMs > 0) {
      await sleep(retryAfterMs);
      return api(path, options, currentAttempt + 1);
    }
  }

  return {
    status: response.status,
    json: parsed
  };
}

function validatePubKey(pubKey) {
  var value = (pubKey || "").trim();
  if (!value) return { ok: false, message: "public key is required" };
  var parts = value.split(/\s+/);
  if (parts.length < 2) return { ok: false, message: "invalid public key format" };
  if (parts[0].indexOf("ssh-") !== 0 && parts[0].indexOf("ecdsa-") !== 0) {
    return { ok: false, message: "unsupported key type prefix" };
  }
  if (parts[1].length < 24) return { ok: false, message: "public key body looks too short" };
  return { ok: true };
}

function keyFingerprintHint(pubKey) {
  var parts = (pubKey || "").trim().split(/\s+/);
  if (parts.length < 2) return "";
  var body = parts[1];
  if (body.length <= 14) return body;
  return body.slice(0, 8) + "..." + body.slice(-6);
}

function loadKeyLibrary() {
  try {
    var raw = localStorage.getItem(storageKeyLibrary);
    if (!raw) {
      state.keyLibrary = [];
      return;
    }
    var parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) {
      state.keyLibrary = [];
      return;
    }
    state.keyLibrary = parsed.filter(function (entry) {
      return entry && entry.id && entry.name && entry.public_key;
    });
  } catch (_) {
    state.keyLibrary = [];
  }
}

function saveKeyLibrary() {
  localStorage.setItem(storageKeyLibrary, JSON.stringify(state.keyLibrary));
}

function upsertLibraryKey(name, publicKey) {
  var existing = state.keyLibrary.find(function (k) {
    return k.public_key === publicKey;
  });

  if (existing) {
    existing.name = name;
    existing.updated_at = nowIso();
    return existing;
  }

  var created = {
    id: randomId(),
    name: name,
    public_key: publicKey,
    created_at: nowIso(),
    updated_at: nowIso()
  };
  state.keyLibrary.unshift(created);
  return created;
}

function removeLibraryKey(keyId) {
  state.keyLibrary = state.keyLibrary.filter(function (k) {
    return k.id !== keyId;
  });
}

function renderLibraryList() {
  var root = $("libraryList");
  root.innerHTML = "";

  if (state.keyLibrary.length === 0) {
    var empty = document.createElement("div");
    empty.className = "key-item";
    empty.innerHTML = "<div class='item-main'><div class='item-title'>No saved pub key</div><div class='item-sub'>Paste one above and click Save Key.</div></div>";
    root.appendChild(empty);
    return;
  }

  state.keyLibrary.forEach(function (key) {
    var item = document.createElement("div");
    item.className = "key-item";

    var main = document.createElement("div");
    main.className = "item-main";
    main.innerHTML =
      "<div class='item-title'>" + escapeHtml(key.name) + "</div>" +
      "<div class='item-sub'>" + escapeHtml(keyFingerprintHint(key.public_key)) + "</div>";

    var actions = document.createElement("div");
    actions.className = "item-actions";

    var useBtn = document.createElement("button");
    useBtn.className = "ghost";
    useBtn.textContent = "Use";
    useBtn.onclick = function () {
      $("libraryKeyName").value = key.name;
      $("libraryKeyValue").value = key.public_key;
      show("libraryResult", { message: "loaded key into editor", key_id: key.id });
    };

    var delBtn = document.createElement("button");
    delBtn.className = "ghost danger";
    delBtn.textContent = "Delete";
    delBtn.onclick = function () {
      if (!window.confirm("Delete key '" + key.name + "'?")) return;
      removeLibraryKey(key.id);
      saveKeyLibrary();
      renderLibraryList();
      renderCreateKeySelection();
      renderDetailLibrarySelect();
      show("libraryResult", { message: "key deleted", key_id: key.id });
    };

    actions.appendChild(useBtn);
    actions.appendChild(delBtn);
    item.appendChild(main);
    item.appendChild(actions);
    root.appendChild(item);
  });
}

function renderCreateKeySelection() {
  var root = $("createKeySelection");
  root.innerHTML = "";

  if (state.keyLibrary.length === 0) {
    var empty = document.createElement("div");
    empty.className = "selector-empty";
    empty.textContent = "No saved pub key. Save one in 'My Pub Key Library' first.";
    root.appendChild(empty);
    return;
  }

  state.keyLibrary.forEach(function (key) {
    var row = document.createElement("label");
    row.className = "selector-item";

    var checkbox = document.createElement("input");
    checkbox.type = "checkbox";
    checkbox.className = "create-key-checkbox";
    checkbox.value = key.id;

    var text = document.createElement("span");
    text.textContent = key.name + " (" + keyFingerprintHint(key.public_key) + ")";

    row.appendChild(checkbox);
    row.appendChild(text);
    root.appendChild(row);
  });
}

function selectedCreateKeys() {
  var boxes = Array.prototype.slice.call(document.querySelectorAll(".create-key-checkbox:checked"));
  return boxes
    .map(function (box) { return box.value; })
    .map(function (id) {
      return state.keyLibrary.find(function (k) { return k.id === id; });
    })
    .filter(Boolean);
}

function renderDetailLibrarySelect() {
  var select = $("detailLibraryKeySelect");
  select.innerHTML = "";

  var base = document.createElement("option");
  base.value = "";
  base.textContent = "-- Select saved key --";
  select.appendChild(base);

  state.keyLibrary.forEach(function (key) {
    var option = document.createElement("option");
    option.value = key.id;
    option.textContent = key.name + " (" + keyFingerprintHint(key.public_key) + ")";
    select.appendChild(option);
  });
}

function escapeHtml(input) {
  return String(input)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function updateSelectedSubdomain(subdomain) {
  $("selectedSubdomain").value = subdomain || "";
}

function parseCreatePayload() {
  return {
    subdomain: $("newSubdomain").value.trim() || null,
    rate_limit_rps: parseOptionalInt($("newRateRps").value),
    rate_limit_burst: parseOptionalInt($("newRateBurst").value),
    idle_timeout_secs: parseOptionalInt($("newIdleTimeout").value),
    max_lifetime_secs: parseOptionalInt($("newMaxLifetime").value)
  };
}

function parsePatchPayload() {
  var payload = {};
  var rps = parseOptionalInt($("detailRateRps").value);
  var burst = parseOptionalInt($("detailRateBurst").value);
  var idle = parseOptionalInt($("detailIdleTimeout").value);
  var life = parseOptionalInt($("detailMaxLifetime").value);
  if (rps !== null) payload.rate_limit_rps = rps;
  if (burst !== null) payload.rate_limit_burst = burst;
  if (idle !== null) payload.idle_timeout_secs = idle;
  if (life !== null) payload.max_lifetime_secs = life;
  return payload;
}

function updateLastCredential(created) {
  var subdomain = created && created.tunnel && created.tunnel.subdomain;
  var credentials = created && created.credentials;
  if (!subdomain || !credentials) return;
  state.lastCredential = {
    subdomain: subdomain,
    token: credentials.token || "",
    ssh_command: credentials.ssh_command || ""
  };
}

function downloadCredential() {
  if (!state.lastCredential) {
    show("createResult", { error: "no recent credential; create tunnel first" });
    return;
  }

  var lines = [
    "generated_at=" + nowIso(),
    "subdomain=" + state.lastCredential.subdomain,
    "token=" + state.lastCredential.token,
    "ssh_command=" + state.lastCredential.ssh_command
  ];
  var blob = new Blob([lines.join("\n") + "\n"], { type: "text/plain;charset=utf-8" });
  var url = URL.createObjectURL(blob);
  var a = document.createElement("a");
  a.href = url;
  a.download = state.lastCredential.subdomain + "-credential.txt";
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

function renderTunnelList(tunnels) {
  var host = window.location.host || "localhost";
  var root = $("tunnelList");
  root.innerHTML = "";

  if (!tunnels || tunnels.length === 0) {
    var empty = document.createElement("div");
    empty.className = "tunnel-item";
    empty.innerHTML = "<div class='item-main'><div class='item-title'>No tunnels yet</div><div class='item-sub'>Create one above.</div></div>";
    root.appendChild(empty);
    return;
  }

  tunnels.forEach(function (tunnel) {
    var item = document.createElement("div");
    item.className = "tunnel-item";
    var url = "http://" + tunnel.subdomain + "." + host + "/";

    var main = document.createElement("div");
    main.className = "item-main";
    main.innerHTML =
      "<div class='item-title'>" + escapeHtml(tunnel.subdomain) + "</div>" +
      "<div class='item-sub'>status=" + escapeHtml(String(tunnel.status || "unknown")) +
      " | rps=" + (tunnel.rate_limit_rps || "-") +
      " | burst=" + (tunnel.rate_limit_burst || "-") +
      "</div>";

    var actions = document.createElement("div");
    actions.className = "item-actions";

    var selectBtn = document.createElement("button");
    selectBtn.className = "ghost";
    selectBtn.textContent = "Select";
    selectBtn.onclick = function () {
      updateSelectedSubdomain(tunnel.subdomain);
      loadDetail();
      refreshStats();
    };

    var openBtn = document.createElement("button");
    openBtn.className = "ghost";
    openBtn.textContent = "Open URL";
    openBtn.onclick = function () {
      window.open(url, "_blank");
    };

    actions.appendChild(selectBtn);
    actions.appendChild(openBtn);
    item.appendChild(main);
    item.appendChild(actions);
    root.appendChild(item);
  });
}

function currentSubdomain() {
  return $("selectedSubdomain").value.trim();
}

function pushHistory(point) {
  state.history.push(point);
  if (state.history.length > 40) {
    state.history.shift();
  }
}

function clearHistory() {
  state.history = [];
}

function scaleSeries(values, height, padding) {
  var max = 1;
  values.forEach(function (v) {
    if (v > max) max = v;
  });

  return values.map(function (v) {
    var usable = height - padding * 2;
    return height - padding - (v / max) * usable;
  });
}

function drawLine(ctx, xPoints, yPoints, color) {
  if (xPoints.length < 2) return;
  ctx.beginPath();
  ctx.lineWidth = 2;
  ctx.strokeStyle = color;
  ctx.moveTo(xPoints[0], yPoints[0]);
  for (var i = 1; i < xPoints.length; i += 1) {
    ctx.lineTo(xPoints[i], yPoints[i]);
  }
  ctx.stroke();
}

function drawChart() {
  var canvas = $("statsChart");
  var ctx = canvas.getContext("2d");
  var w = canvas.width;
  var h = canvas.height;
  var pad = 24;

  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, w, h);

  ctx.strokeStyle = "#e7dfcd";
  ctx.lineWidth = 1;
  for (var gy = 0; gy <= 4; gy += 1) {
    var y = pad + ((h - pad * 2) / 4) * gy;
    ctx.beginPath();
    ctx.moveTo(pad, y);
    ctx.lineTo(w - pad, y);
    ctx.stroke();
  }

  if (state.history.length < 2) {
    ctx.fillStyle = "#5f5a4f";
    ctx.font = "12px IBM Plex Sans";
    ctx.fillText("Collecting stats...", pad, h / 2);
    return;
  }

  var xPoints = [];
  var span = Math.max(state.history.length - 1, 1);
  for (var i = 0; i < state.history.length; i += 1) {
    xPoints.push(pad + ((w - pad * 2) / span) * i);
  }

  var rps = state.history.map(function (p) { return p.rps; });
  var conns = state.history.map(function (p) { return p.connections; });
  var bytes = state.history.map(function (p) { return p.bytesPerSec; });

  var rpsY = scaleSeries(rps, h, pad);
  var connsY = scaleSeries(conns, h, pad);
  var bytesY = scaleSeries(bytes, h, pad);

  drawLine(ctx, xPoints, rpsY, "#0ea5e9");
  drawLine(ctx, xPoints, connsY, "#f97316");
  drawLine(ctx, xPoints, bytesY, "#22c55e");
}

function renderDetailKeys() {
  var root = $("detailKeysList");
  root.innerHTML = "";

  if (!state.currentTunnelKeys || state.currentTunnelKeys.length === 0) {
    var empty = document.createElement("div");
    empty.className = "key-item";
    empty.innerHTML = "<div class='item-main'><div class='item-title'>No key on this tunnel</div><div class='item-sub'>Add one from library or paste a new key.</div></div>";
    root.appendChild(empty);
    return;
  }

  state.currentTunnelKeys.forEach(function (key) {
    var item = document.createElement("div");
    item.className = "key-item";

    var main = document.createElement("div");
    main.className = "item-main";
    main.innerHTML =
      "<div class='item-title'>" + escapeHtml(key.key_name || "unnamed") + "</div>" +
      "<div class='item-sub'>fingerprint=" + escapeHtml(key.fingerprint || "") + "</div>";

    var actions = document.createElement("div");
    actions.className = "item-actions";

    if (!key.is_owner) {
      var removeBtn = document.createElement("button");
      removeBtn.className = "ghost danger";
      removeBtn.textContent = "Remove";
      removeBtn.onclick = function () {
        removeTunnelKey(key.id);
      };
      actions.appendChild(removeBtn);
    }

    item.appendChild(main);
    item.appendChild(actions);
    root.appendChild(item);
  });
}

async function refreshTunnels() {
  var result = await api("/tunnels", { auth: true });
  show("listResult", result);
  if (result.status === 200) {
    renderTunnelList(result.json.tunnels || []);
  }
}

async function addKeyToTunnelRequest(subdomain, keyName, publicKey) {
  return api("/tunnels/" + encodeURIComponent(subdomain) + "/keys", {
    method: "POST",
    body: {
      key_name: keyName,
      ssh_public_key: publicKey
    },
    auth: true
  });
}

async function createTunnel() {
  var payload = parseCreatePayload();
  var selectedKeys = selectedCreateKeys();
  var result = await api("/tunnels", { method: "POST", body: payload, auth: true });

  if (result.status !== 201) {
    show("createResult", result);
    return;
  }

  updateLastCredential(result.json);
  updateSelectedSubdomain(result.json.tunnel.subdomain);

  var attachResults = [];
  for (var i = 0; i < selectedKeys.length; i += 1) {
    var key = selectedKeys[i];
    var addRes = await addKeyToTunnelRequest(result.json.tunnel.subdomain, key.name, key.public_key);
    attachResults.push({ key_name: key.name, status: addRes.status, response: addRes.json });
  }

  show("createResult", {
    create: result,
    attached_keys: attachResults
  });

  await refreshTunnels();
  await loadDetail();
}

async function loadDetail() {
  var subdomain = currentSubdomain();
  if (!subdomain) {
    show("detailResult", { error: "selected subdomain is required" });
    return;
  }

  var result = await api("/tunnels/" + encodeURIComponent(subdomain), { auth: true });
  show("detailResult", result);
  if (result.status !== 200) return;

  var tunnel = result.json.tunnel || {};
  state.currentTunnelKeys = result.json.keys || [];

  $("detailRateRps").value = tunnel.rate_limit_rps || "";
  $("detailRateBurst").value = tunnel.rate_limit_burst || "";
  $("detailIdleTimeout").value = tunnel.idle_timeout_secs || "";
  $("detailMaxLifetime").value = tunnel.max_lifetime_secs || "";
  renderDetailKeys();
}

async function updateSettings() {
  var subdomain = currentSubdomain();
  if (!subdomain) {
    show("detailResult", { error: "selected subdomain is required" });
    return;
  }
  var payload = parsePatchPayload();
  if (Object.keys(payload).length === 0) {
    show("detailResult", { error: "fill at least one setting field before saving" });
    return;
  }

  var result = await api("/tunnels/" + encodeURIComponent(subdomain), {
    method: "PATCH",
    body: payload,
    auth: true
  });
  show("detailResult", result);
  if (result.status === 200) {
    await refreshTunnels();
  }
}

async function deleteTunnel() {
  var subdomain = currentSubdomain();
  if (!subdomain) {
    show("detailResult", { error: "selected subdomain is required" });
    return;
  }

  if (!window.confirm("Delete tunnel " + subdomain + "?")) {
    return;
  }

  var result = await api("/tunnels/" + encodeURIComponent(subdomain), {
    method: "DELETE",
    auth: true
  });
  show("detailResult", result);
  if (result.status === 204) {
    clearHistory();
    drawChart();
    $("selectedSubdomain").value = "";
    state.currentTunnelKeys = [];
    renderDetailKeys();
    await refreshTunnels();
  }
}

async function rotateToken() {
  var subdomain = currentSubdomain();
  if (!subdomain) {
    show("detailResult", { error: "selected subdomain is required" });
    return;
  }

  var result = await api("/tunnels/" + encodeURIComponent(subdomain) + "/rotate-token", {
    method: "POST",
    auth: true
  });
  show("detailResult", result);
  if (result.status === 200) {
    state.lastCredential = {
      subdomain: subdomain,
      token: result.json.new_token || "",
      ssh_command: result.json.ssh_command || ""
    };
  }
}

async function removeTunnelKey(keyId) {
  var subdomain = currentSubdomain();
  if (!subdomain) {
    show("detailResult", { error: "selected subdomain is required" });
    return;
  }

  var result = await api(
    "/tunnels/" + encodeURIComponent(subdomain) + "/keys/" + encodeURIComponent(keyId),
    {
      method: "DELETE",
      auth: true
    }
  );
  show("detailResult", result);
  if (result.status === 204) {
    await loadDetail();
  }
}

async function addKeyToSelectedTunnel() {
  var subdomain = currentSubdomain();
  if (!subdomain) {
    show("detailResult", { error: "selected subdomain is required" });
    return;
  }

  var selectId = $("detailLibraryKeySelect").value;
  var manualPub = $("detailKeyPub").value.trim();
  var manualName = $("detailKeyName").value.trim();

  var keyName = manualName;
  var pubKey = manualPub;

  if (!pubKey && selectId) {
    var selected = state.keyLibrary.find(function (k) { return k.id === selectId; });
    if (!selected) {
      show("detailResult", { error: "selected key not found in library" });
      return;
    }
    keyName = keyName || selected.name;
    pubKey = selected.public_key;
  }

  if (!pubKey) {
    show("detailResult", { error: "paste pub key or select one from library" });
    return;
  }
  if (!keyName) {
    show("detailResult", { error: "key label is required" });
    return;
  }

  var validated = validatePubKey(pubKey);
  if (!validated.ok) {
    show("detailResult", { error: validated.message });
    return;
  }

  var result = await addKeyToTunnelRequest(subdomain, keyName, pubKey);
  show("detailResult", result);

  if (result.status === 201) {
    upsertLibraryKey(keyName, pubKey);
    saveKeyLibrary();
    renderLibraryList();
    renderCreateKeySelection();
    renderDetailLibrarySelect();

    $("detailKeyPub").value = "";
    $("detailKeyName").value = "";
    $("detailLibraryKeySelect").value = "";
    await loadDetail();
  }
}

async function refreshStats() {
  var subdomain = currentSubdomain();
  if (!subdomain) {
    show("statsResult", { error: "selected subdomain is required" });
    return;
  }

  var result = await api("/tunnels/" + encodeURIComponent(subdomain) + "/stats", { auth: true });
  show("statsResult", result);
  if (result.status !== 200) return;

  var realtime = result.json.realtime || {};
  pushHistory({
    ts: Date.now(),
    rps: Number(realtime.requests_per_second || 0),
    connections: Number(realtime.active_connections || 0),
    bytesPerSec: Number(realtime.bytes_in_per_second || 0) + Number(realtime.bytes_out_per_second || 0)
  });
  drawChart();
}

async function loadHistory() {
  var subdomain = currentSubdomain();
  if (!subdomain) {
    show("historyResult", { error: "selected subdomain is required" });
    return;
  }

  var from = $("historyFromDate").value.trim();
  var to = $("historyToDate").value.trim();
  var params = new URLSearchParams();
  if (from) params.set("from", from);
  if (to) params.set("to", to);
  var query = params.toString();
  var path = "/tunnels/" + encodeURIComponent(subdomain) + "/stats/history";
  if (query) path += "?" + query;

  var result = await api(path, { auth: true });
  show("historyResult", result);
}

function toggleAutoStats() {
  if (state.autoStatsTimer) {
    clearInterval(state.autoStatsTimer);
    state.autoStatsTimer = null;
    $("toggleAutoStatsBtn").textContent = "Auto: Off";
    return;
  }

  state.autoStatsTimer = setInterval(refreshStats, 3000);
  $("toggleAutoStatsBtn").textContent = "Auto: On";
}

async function doRegister() {
  var result = await api("/auth/register", {
    method: "POST",
    body: {
      email: $("authEmail").value.trim(),
      username: $("authUsername").value.trim(),
      password: $("authPassword").value
    }
  });
  show("authResult", result);
  if (result.status === 201 && result.json.token) {
    setToken(result.json.token);
    await refreshTunnels();
  }
}

async function doLogin() {
  var result = await api("/auth/login", {
    method: "POST",
    body: {
      email: $("authEmail").value.trim(),
      password: $("authPassword").value
    }
  });
  show("authResult", result);
  if (result.status === 200 && result.json.token) {
    setToken(result.json.token);
    await refreshTunnels();
  }
}

function logout() {
  setToken("");
  clearHistory();
  drawChart();
  state.currentTunnelKeys = [];
  renderDetailKeys();
  $("tunnelList").innerHTML = "";
  show("listResult", { message: "logged out" });
}

function onSaveLibraryKey() {
  var name = $("libraryKeyName").value.trim();
  var pub = $("libraryKeyValue").value.trim();

  if (!name) {
    show("libraryResult", { error: "key label is required" });
    return;
  }

  var validated = validatePubKey(pub);
  if (!validated.ok) {
    show("libraryResult", { error: validated.message });
    return;
  }

  var key = upsertLibraryKey(name, pub);
  saveKeyLibrary();
  renderLibraryList();
  renderCreateKeySelection();
  renderDetailLibrarySelect();

  show("libraryResult", { message: "saved", key_id: key.id, key_name: key.name });
}

function onClearLibraryEditor() {
  $("libraryKeyName").value = "";
  $("libraryKeyValue").value = "";
}

function bindEvents() {
  $("registerBtn").onclick = doRegister;
  $("loginBtn").onclick = doLogin;
  $("logoutBtn").onclick = logout;

  $("saveLibraryKeyBtn").onclick = onSaveLibraryKey;
  $("clearLibraryEditorBtn").onclick = onClearLibraryEditor;

  $("createTunnelBtn").onclick = createTunnel;
  $("downloadCredentialBtn").onclick = downloadCredential;

  $("refreshTunnelsBtn").onclick = refreshTunnels;
  $("loadDetailBtn").onclick = loadDetail;
  $("updateSettingsBtn").onclick = updateSettings;
  $("rotateTokenBtn").onclick = rotateToken;
  $("deleteTunnelBtn").onclick = deleteTunnel;
  $("addKeyToTunnelBtn").onclick = addKeyToSelectedTunnel;

  $("refreshStatsBtn").onclick = refreshStats;
  $("loadHistoryBtn").onclick = loadHistory;
  $("toggleAutoStatsBtn").onclick = toggleAutoStats;

  $("baseUrl").addEventListener("change", function () {
    setBaseUrl($("baseUrl").value);
  });

  $("detailLibraryKeySelect").addEventListener("change", function () {
    var id = $("detailLibraryKeySelect").value;
    if (!id) return;
    var selected = state.keyLibrary.find(function (k) { return k.id === id; });
    if (!selected) return;
    if (!$("detailKeyName").value.trim()) {
      $("detailKeyName").value = selected.name;
    }
  });
}

async function bootstrap() {
  var savedBase = localStorage.getItem(storageBaseUrlKey);
  if (savedBase) {
    setBaseUrl(savedBase);
  } else {
    setBaseUrl(window.location.origin);
  }

  setToken(state.jwt);
  loadKeyLibrary();
  bindEvents();

  renderLibraryList();
  renderCreateKeySelection();
  renderDetailLibrarySelect();
  renderDetailKeys();
  $("historyFromDate").value = defaultHistoryFromDate();
  $("historyToDate").value = defaultHistoryToDate();
  drawChart();

  if (state.jwt) {
    await refreshTunnels();
  }
}

bootstrap();
