import http from "k6/http";
import { check, sleep } from "k6";
import { Counter } from "k6/metrics";

import {
  authHeaders,
  createTunnel,
  envBool,
  envInt,
  envString,
  register
} from "./lib/helpers.js";

var BASE_URL = envString("BASE_URL", "http://localhost:3000");
var PASSWORD = envString("PASSWORD", "password12345");
var PREFIX = envString("LOAD_PREFIX", "k6-load");
var VUS = envInt("LOAD_VUS", 20);
var DURATION = envString("LOAD_DURATION", "60s");
var SLEEP_MS = envInt("LOAD_SLEEP_MS", 50);
var PROTECTED_EVERY = envInt("LOAD_PROTECTED_EVERY", 10);
var SETUP_CREATE_TUNNEL = envBool("LOAD_CREATE_TUNNEL", false);

var rateLimited = new Counter("api_rate_limited_total");
var ipBlocked = new Counter("api_ip_blocked_total");
var expectedProtected = http.expectedStatuses(200, 403, 429);

export var options = {
  vus: VUS,
  duration: DURATION,
  thresholds: {
    http_req_duration: ["p(95)<1000"],
    http_req_failed: ["rate<0.05"],
    checks: ["rate>0.95"]
  }
};

export function setup() {
  var registration = register(BASE_URL, PASSWORD, PREFIX);
  if (!registration.token) {
    throw new Error("setup register failed: missing token");
  }

  var created = null;
  if (SETUP_CREATE_TUNNEL) {
    created = createTunnel(BASE_URL, registration.token, {
      rate_limit_rps: 500,
      rate_limit_burst: 1000
    });
  }

  return {
    token: registration.token,
    subdomain: created ? created.subdomain : ""
  };
}

function noteRateLimit(response) {
  if (response.status === 429) {
    rateLimited.add(1);
  } else if (response.status === 403) {
    ipBlocked.add(1);
  }
}

function statusOkOrLimited(response) {
  return response.status === 200 || response.status === 429 || response.status === 403;
}

export default function (data) {
  var healthRes = http.get(BASE_URL + "/health", {
    tags: { name: "health" }
  });
  check(healthRes, {
    "health is 200": function (r) { return r.status === 200; }
  });

  var metricsRes = http.get(BASE_URL + "/metrics", {
    tags: { name: "metrics" }
  });
  check(metricsRes, {
    "metrics is 200": function (r) { return r.status === 200; }
  });

  if (PROTECTED_EVERY > 0 && __ITER > 0 && __ITER % PROTECTED_EVERY === 0) {
    var listRes = http.get(BASE_URL + "/tunnels", {
      headers: authHeaders(data.token),
      responseCallback: expectedProtected,
      tags: { name: "list_tunnels" }
    });
    noteRateLimit(listRes);
    check(listRes, {
      "list tunnels is 200/429/403": statusOkOrLimited
    });

    var statsRes = http.get(BASE_URL + "/stats/server", {
      headers: authHeaders(data.token),
      responseCallback: expectedProtected,
      tags: { name: "server_stats" }
    });
    noteRateLimit(statsRes);
    check(statsRes, {
      "server stats is 200/429/403": statusOkOrLimited,
      "lru stats fields exist on 200": function (r) {
        if (r.status !== 200) {
          return true;
        }
        return Number.isFinite(r.json("server.tunnel_cache_entries"))
          && Number.isFinite(r.json("server.tunnel_cache_hits"))
          && Number.isFinite(r.json("server.tunnel_cache_misses"));
      }
    });
  }

  if (SLEEP_MS > 0) {
    sleep(SLEEP_MS / 1000);
  }
}
