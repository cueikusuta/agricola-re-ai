"use strict";

const path = require("node:path");

// Resolves the server binary under test. The E2E runner passes
// AGRICOLA_WEB_BIN so a release or debug build can be swapped in; older
// callers still use AGRICOLA_WEB_BINARY.
function serverBinary() {
  const configured = process.env.AGRICOLA_WEB_BIN || process.env.AGRICOLA_WEB_BINARY;
  if (configured) return configured;
  return path.join("target", "debug", `agricola-re-ai${process.platform === "win32" ? ".exe" : ""}`);
}

module.exports = {serverBinary};
