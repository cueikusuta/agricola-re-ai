"use strict";

// Temporary timing probe used to locate waits inside heavy E2E files.
function createProbe() {
  const table = {};
  const wrap = (name, fn) => async function (...args) {
    const start = performance.now();
    try {
      return await fn.apply(this, args);
    } finally {
      const slot = table[name] || (table[name] = {ms: 0, n: 0});
      slot.ms += performance.now() - start;
      slot.n += 1;
    }
  };
  const report = label => {
    const entries = Object.entries(table).sort((a, b) => b[1].ms - a[1].ms);
    console.error("#PROBE " + label + " " +
      entries.map(([k, v]) => `${k}=${v.ms.toFixed(0)}ms/${v.n}`).join(" "));
  };
  return {wrap, report};
}

module.exports = {createProbe};
