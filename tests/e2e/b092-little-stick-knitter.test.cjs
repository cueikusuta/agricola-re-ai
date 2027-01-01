"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: B092 Little Stick Knitter is implemented in the engine
// (implementation_status "tested") but is intentionally excluded from every
// deal pool by the shared CardPool rules, not by a Web-specific defect.
// CardPool excludes its ActionTiming passive from the live allowlist via
// has_unwired_gameplay_effect in src/registry.rs (only B120's Sweep timing
// rule is live). Without releasing that protection the card cannot be
// obtained or played in the browser, so no card-level Web pass is recorded
// (web_test_status stays not_run). This test pins the pool-held state across
// all printed player counts.
test("B092: Little Stick Knitter is held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const ids = view.card_definitions.map(card => card.id);
    assert.ok(!ids.includes("B092"), `B092 stays held out of the ${players}-player implemented pool`);
  }
});
