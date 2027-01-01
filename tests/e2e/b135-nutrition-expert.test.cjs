"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: B135 Nutrition Expert is implemented in the engine
// (implementation_status "tested") but its StartRoundExchangeForFoodAndPoints
// effect is excluded from every deal pool by has_unwired_gameplay_effect in
// src/registry.rs (the round-start exchange handler is dormant). The card
// cannot be obtained or played through the Web deal, so web_test_status stays
// not_run and this test pins the pool-held state across 2/3/4 players.
test("B135: Nutrition Expert is held out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const ids = view.card_definitions.map(card => card.id);
    assert.ok(!ids.includes("B135"), `B135 stays held out of the ${players}-player implemented pool`);
  }
});
