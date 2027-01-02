"use strict";

// Node test runner reporter that emits one parseable line with the measured
// duration of each test file:
//   # e2e-file-durations {"tests/e2e/a002-....test.cjs": 1234.5, ...}
//
// The worker runs test files with --test-isolation=none on Node 24, so there
// is no file-level suite event; summing top-level test durations per file
// approximates the file's execution time well enough for load balancing.

const path = require("node:path");
const {Transform} = require("node:stream");

module.exports = function e2eDurationReporter() {
  const root = process.env.E2E_REPO_ROOT || process.cwd();
  const totals = new Map();
  return new Transform({
    objectMode: true,
    transform(event, _encoding, callback) {
      const data = event && event.data;
      if ((event.type === "test:pass" || event.type === "test:fail")
        && data && data.nesting === 0 && data.file) {
        const relative = path.relative(root, data.file).split(path.sep).join("/");
        const ms = Number(data.details && data.details.duration_ms) || 0;
        totals.set(relative, (totals.get(relative) || 0) + ms);
      }
      callback();
    },
    flush(callback) {
      const sorted = Object.fromEntries(
        [...totals.entries()].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)),
      );
      this.push(`# e2e-file-durations ${JSON.stringify(sorted)}\n`);
      callback();
    },
  });
};
