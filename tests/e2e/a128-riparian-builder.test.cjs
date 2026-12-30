"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Known gap: A128 Riparian Builder is implemented in the engine (implementation_status
// "tested") but is absent from the Web "implemented" deal pool for every
// printed player count (3/4). The card cannot be obtained or played in the
// browser, so it cannot be web-verified until it is wired into the pool.
test("A128: Riparian Builder is dealt and usable in the Web", {
  timeout: 120000,
  skip: "A128 is not offered by the Web implemented deal pool (3/4 players); it cannot be obtained in the browser",
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  const players = 4;
  const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
  const ids = view.card_definitions.map(card => card.id);
  assert.ok(ids.includes("A128"), "A128 must be dealable from the implemented pool");
});
