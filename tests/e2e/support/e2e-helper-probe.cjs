"use strict";

// TEMPORARY measurement probe: prints cumulative call counts and inclusive
// milliseconds per instrumented helper on process exit. Removed before merge.
const fs = require("node:fs");

const stats = new Map();
let registered = false;

function track(name, fn) {
  if (!registered) {
    registered = true;
    process.on("exit", () => {
      if (!stats.size) return;
      const parts = [...stats].map(([key, value]) =>
        `${key}=${value.calls}/${value.ms.toFixed(1)}ms`);
      fs.writeSync(1, `::notice::E2E_HELPER_METRICS ${parts.join(" ")}\n`);
    });
  }
  return async function measured(...args) {
    const started = performance.now();
    try {
      return await fn.apply(this, args);
    } finally {
      const entry = stats.get(name) || {calls: 0, ms: 0};
      entry.calls += 1;
      entry.ms += performance.now() - started;
      stats.set(name, entry);
    }
  };
}

module.exports = {track};
