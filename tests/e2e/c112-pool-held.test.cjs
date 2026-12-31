"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: C112 Thresher is implemented in the engine (implementation_status
// "tested") but is excluded from every deal pool by the shared CardPool rules
// because its PassiveRule ActionTiming rule is not in the live allowlist in
// src/registry.rs (has_unwired_gameplay_effect). Without releasing that
// protection the card cannot be obtained in the browser, so no card-level Web
// pass is recorded (web_test_status stays not_run).
test("C112: Thresher stays held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const ids = view.card_definitions.map(card => card.id);
    assert.ok(!ids.includes("C112"), `C112 stays held out of the ${players}-player implemented pool`);
  }
});
