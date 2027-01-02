"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: A094 Lazy Sowman is implemented in the engine (implementation_status
// "tested") but is intentionally excluded from every deal pool by the shared
// CardPool rules, not by a Web-specific defect.
// The A094 definition is dropped from verified_band_a_cards to keep the deal-pool composition (src/cards/band_a.rs, Issue #3606); engine wiring only applies when the definition is injected.
// Without releasing that protection the card cannot be obtained or played in
// the browser, so no card-level Web pass is recorded (web_test_status stays
// not_run). This test pins the pool-held state across all printed player counts.
test("A094: Lazy Sowman is held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const ids = view.card_definitions.map(card => card.id);
    assert.ok(!ids.includes("A094"), `A094 stays held out of the ${players}-player implemented pool`);
  }
});
