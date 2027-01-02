"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: C151 種まきの指導者 is implemented and unit-tested (the Web
// granted-sow free action exists), but the shared CardPool keeps it out of
// the Web implemented deal pool for 2/3/4 players. Without a pool entry the
// card cannot be obtained in the browser, so the Web test stays not_run.
test("C151: C151 種まきの指導者 stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("C151"),
      "C151 stays held out of the " + players + "-player implemented pool");
  }
});
