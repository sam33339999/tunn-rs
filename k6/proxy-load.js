import http from "k6/http";
import { check, sleep } from "k6";
import { Counter } from "k6/metrics";

import { envBool, envInt, envString } from "./lib/helpers.js";

var PROXY_BASE_URL = envString("PROXY_BASE_URL", "http://localhost:3000");
var PROXY_HOST = envString("PROXY_HOST", "");
var PROXY_PATH = envString("PROXY_PATH", "/");
var EXPECT_PROXY_UP = envBool("EXPECT_PROXY_UP", false);
var INCLUDE_ACK_COOKIE = envBool("INCLUDE_ACK_COOKIE", true);
var VUS = envInt("PROXY_VUS", 30);
var DURATION = envString("PROXY_DURATION", "60s");
var SLEEP_MS = envInt("PROXY_SLEEP_MS", 20);
var HTTP_REQ_FAILED_THRESHOLD = EXPECT_PROXY_UP ? "rate<0.05" : "rate<=1";

var rateLimited = new Counter("proxy_rate_limited_total");
var upstreamUnavailable = new Counter("proxy_upstream_unavailable_total");

export var options = {
  vus: VUS,
  duration: DURATION,
  thresholds: {
    http_req_duration: ["p(95)<1000"],
    http_req_failed: [HTTP_REQ_FAILED_THRESHOLD],
    checks: ["rate>0.95"]
  }
};

function normalizePath(path) {
  if (!path || path === "") {
    return "/";
  }
  return path[0] === "/" ? path : "/" + path;
}

export default function () {
  if (!PROXY_HOST) {
    throw new Error("PROXY_HOST is required, e.g. demo.localhost");
  }

  var headers = {
    Host: PROXY_HOST
  };

  if (INCLUDE_ACK_COOKIE) {
    var subdomain = PROXY_HOST.split(".")[0];
    headers.Cookie = "_tunn_ack_" + subdomain + "=1";
  }

  var res = http.get(PROXY_BASE_URL + normalizePath(PROXY_PATH), {
    headers: headers,
    tags: {
      name: "proxy_request",
      host: PROXY_HOST
    }
  });

  if (res.status === 429) {
    rateLimited.add(1);
  }

  if (res.status === 503) {
    upstreamUnavailable.add(1);
  }

  check(res, {
    "proxy status acceptable": function (r) {
      if (EXPECT_PROXY_UP) {
        return r.status === 200;
      }
      return r.status === 200 || r.status === 429 || r.status === 503;
    }
  });

  if (SLEEP_MS > 0) {
    sleep(SLEEP_MS / 1000);
  }
}
