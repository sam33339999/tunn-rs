import http from "k6/http";
import { check, fail } from "k6";

import { authHeaders, createTunnel, envInt, envString, register } from "./lib/helpers.js";

var BASE_URL = envString("BASE_URL", "http://localhost:3000");
var PASSWORD = envString("PASSWORD", "password12345");
var PREFIX = envString("SMOKE_PREFIX", "k6-smoke");
var RATE_RPS = envInt("SMOKE_RATE_RPS", 200);
var RATE_BURST = envInt("SMOKE_RATE_BURST", 400);

export var options = {
  vus: 1,
  iterations: 1,
  thresholds: {
    http_req_failed: ["rate<0.02"],
    http_req_duration: ["p(95)<1000"],
    checks: ["rate>0.98"]
  }
};

export default function () {
  var registration = register(BASE_URL, PASSWORD, PREFIX);
  if (!registration.token) {
    fail("register failed: status=" + registration.response.status);
  }

  var created = createTunnel(BASE_URL, registration.token);
  if (!created.subdomain || !created.secretToken) {
    fail("create tunnel failed: status=" + created.response.status);
  }

  var detailRes = http.get(BASE_URL + "/tunnels/" + encodeURIComponent(created.subdomain), {
    headers: authHeaders(registration.token),
    tags: { name: "get_tunnel_detail" }
  });

  check(detailRes, {
    "detail status is 200": function (r) { return r.status === 200; },
    "detail has owner tunnel": function (r) { return r.json("tunnel.subdomain") === created.subdomain; }
  });

  var updateRes = http.patch(
    BASE_URL + "/tunnels/" + encodeURIComponent(created.subdomain),
    JSON.stringify({
      rate_limit_rps: RATE_RPS,
      rate_limit_burst: RATE_BURST
    }),
    {
      headers: authHeaders(registration.token),
      tags: { name: "update_tunnel" }
    }
  );

  check(updateRes, {
    "update status is 200": function (r) { return r.status === 200; },
    "update applies rate_limit_rps": function (r) { return r.json("rate_limit_rps") === RATE_RPS; }
  });

  var rotateRes = http.post(
    BASE_URL + "/tunnels/" + encodeURIComponent(created.subdomain) + "/rotate-token",
    null,
    {
      headers: authHeaders(registration.token),
      tags: { name: "rotate_token" }
    }
  );

  check(rotateRes, {
    "rotate status is 200": function (r) { return r.status === 200; },
    "rotate returns new token": function (r) { return !!r.json("new_token"); },
    "rotate returns ssh command": function (r) { return !!r.json("ssh_command"); }
  });

  var serverStatsRes = http.get(BASE_URL + "/stats/server", {
    headers: authHeaders(registration.token),
    tags: { name: "server_stats" }
  });

  check(serverStatsRes, {
    "server stats status is 200": function (r) { return r.status === 200; },
    "server stats has tunnel cache entries": function (r) {
      return Number.isFinite(r.json("server.tunnel_cache_entries"));
    },
    "server stats has tunnel cache hits": function (r) {
      return Number.isFinite(r.json("server.tunnel_cache_hits"));
    },
    "server stats has fingerprint cache entries": function (r) {
      return Number.isFinite(r.json("server.fingerprint_cache_entries"));
    },
    "server stats has rate override cache entries": function (r) {
      return Number.isFinite(r.json("server.rate_override_cache_entries"));
    }
  });

  var metricsRes = http.get(BASE_URL + "/metrics", {
    tags: { name: "prometheus_metrics" }
  });

  check(metricsRes, {
    "metrics status is 200": function (r) { return r.status === 200; },
    "metrics include db query histogram": function (r) { return r.body.indexOf("db_query_duration_seconds") >= 0; },
    "metrics include cache split gauges": function (r) { return r.body.indexOf("cache_tunnel_entries") >= 0; },
    "metrics include cache hit counters": function (r) { return r.body.indexOf("cache_tunnel_hits") >= 0; }
  });

  var deleteRes = http.del(
    BASE_URL + "/tunnels/" + encodeURIComponent(created.subdomain),
    null,
    {
      headers: authHeaders(registration.token),
      tags: { name: "delete_tunnel" }
    }
  );

  check(deleteRes, {
    "delete status is 204": function (r) { return r.status === 204; }
  });
}
