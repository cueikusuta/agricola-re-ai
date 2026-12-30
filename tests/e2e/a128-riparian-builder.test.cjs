"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: A128 Riparian Builder is implemented in the engine (implementation_status
// "tested") but is intentionally excluded from every deal pool by the shared
// CardPool rules, not by a Web-specific defect.
// CardPool excludes OtherPlayerInterruptCard kinds outside the live-dispatch allowlist (src/registry.rs); the helper is documented in docs/audit/A128-scenario-coverage-2026-12-20.md.
// Without releasing that protection the card cannot be obtained or played in
// the browser, so no card-level Web pass is recorded (web_test_status stays
// not_run). This test pins the pool-held state across all printed player counts.
test("A128: Riparian Builder is held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const ids = view.card_definitions.map(card => card.id);
    assert.ok(!ids.includes("A128"), `A128 stays held out of the ${players}-player implemented pool`);
  }
});
