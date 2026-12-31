"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: D024 兄弟愛 is implemented and unit-tested, but the shared CardPool
// excludes it from the Web implemented deal pool (the per-card definition is excluded from the band-A deal pool by exact id (verified_band_a_cards) to keep protected seeded deals stable). Without a
// pool entry the card cannot be obtained in the browser, so the Web test
// stays not_run (pool-held).
test("D024: D024 兄弟愛 stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("D024"),
      "D024 stays held out of the " + players + "-player implemented pool");
  }
});
