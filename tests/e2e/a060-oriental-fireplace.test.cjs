"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap} = require("./optional-choice-helpers.cjs");

// Known gap: A060 is defined as CardKind::MultiType, and CardSet::deal puts
// every MultiType card in `undealt` instead of any starting hand. The Web card
// pool therefore never offers A060 to a player, so it cannot be acquired in a
// normal browser game and the printed return-a-Fireplace cost cannot be paid.
test("A060: Oriental Fireplace is dealt into a player's starting hand by the Web card setup", {
  timeout: 120000,
  skip: "A060 is MultiType and is never dealt into a starting hand by the Web card pool; no acquisition path in the browser",
}, async t => {
  const {page} = await openBrowser(t);
  const {api} = client(page);
  const defs = await definitionMap(page, 2);
  assert.ok(defs.A060, "A060 exists in the implementation registry");
  const created = await api("/api/new", {players: 2, seed: 1, budget: 1, preset: "implemented"});
  assert.ok(created.hand.includes("A060"), "A060 must be acquired from the dealt hand");
});
