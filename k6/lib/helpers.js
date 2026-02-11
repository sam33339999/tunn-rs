import http from "k6/http";
import { check } from "k6";

export function envString(name, fallback) {
  var fb = fallback === undefined ? "" : fallback;
  var value = __ENV[name];
  if (value === undefined || value === null || value === "") {
    return fb;
  }
  return value;
}

export function envInt(name, fallback) {
  var raw = envString(name, String(fallback));
  var value = parseInt(raw, 10);
  return Number.isFinite(value) ? value : fallback;
}

export function envBool(name, fallback) {
  var fb = fallback === undefined ? false : fallback;
  var raw = envString(name, fb ? "true" : "false").toLowerCase();
  return raw === "1" || raw === "true" || raw === "yes";
}

export function authHeaders(token) {
  return {
    "Content-Type": "application/json",
    Authorization: "Bearer " + token
  };
}

export function uniqueIdentity(prefix) {
  var p = prefix === undefined ? "k6" : prefix;
  var suffix = Date.now() + "-" + Math.floor(Math.random() * 1000000);
  return {
    email: p + "-" + suffix + "@example.com",
    username: (p + "-" + suffix).slice(0, 60)
  };
}

export function jsonField(response, path) {
  try {
    return response.json(path);
  } catch (_) {
    return null;
  }
}

export function register(baseUrl, password, prefix) {
  var p = prefix === undefined ? "k6" : prefix;
  var identity = uniqueIdentity(p);
  var response = http.post(
    baseUrl + "/auth/register",
    JSON.stringify({
      email: identity.email,
      username: identity.username,
      password: password
    }),
    {
      headers: { "Content-Type": "application/json" },
      tags: { name: "register" }
    }
  );

  check(response, {
    "register status is 201": function (r) { return r.status === 201; },
    "register has token": function (r) { return !!jsonField(r, "token"); }
  });

  return {
    token: jsonField(response, "token"),
    email: identity.email,
    username: identity.username,
    response: response
  };
}

export function createTunnel(baseUrl, token, payload) {
  var body = payload === undefined ? {} : payload;
  var response = http.post(
    baseUrl + "/tunnels",
    JSON.stringify(body),
    {
      headers: authHeaders(token),
      tags: { name: "create_tunnel" }
    }
  );

  check(response, {
    "create tunnel status is 201": function (r) { return r.status === 201; },
    "create tunnel has subdomain": function (r) { return !!jsonField(r, "tunnel.subdomain"); },
    "create tunnel has token": function (r) { return !!jsonField(r, "credentials.token"); }
  });

  return {
    response: response,
    subdomain: jsonField(response, "tunnel.subdomain"),
    secretToken: jsonField(response, "credentials.token"),
    sshCommand: jsonField(response, "credentials.ssh_command")
  };
}
