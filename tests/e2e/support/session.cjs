"use strict";

// The E2E web server keeps a single game session per process, and one
// worker process runs many test files against that same server. A pending
// decision, a finished game, or an active draft left behind by an earlier
// file therefore leaks into the next file: /api/draft/new refuses to start
// while a pending decision exists, and UI scenarios read whatever state the
// server happens to hold.
//
// POST /api/new replaces the whole session (game, pending decision, draft and
// match clock), so every file that does not already open with /api/new or a
// seeded deal starts by calling resetSession() here and becomes independent of
// file execution order.

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";

const DEFAULT_RESET = {
  players: 2,
  seed: 1,
  budget: 1,
  preset: "implemented",
};

async function resetSession(options = {}) {
  const response = await fetch(new URL("/api/new", base).href, {
    method: "POST",
    headers: {"content-type": "application/json"},
    body: JSON.stringify({...DEFAULT_RESET, ...options}),
  });
  if (!response.ok) {
    const text = await response.text();
    throw new Error(`test session reset failed: ${response.status} ${text}`);
  }
  await response.arrayBuffer();
}

module.exports = {base, resetSession};
