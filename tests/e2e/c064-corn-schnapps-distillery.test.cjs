"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {start} = require("./support/verify-batch12.cjs");

test("C064: Corn Schnapps Distillery is verifiable through the Web", {
  timeout: 60000,
  skip: "C064 is excluded from the implemented deal pool (registry dormancy gate), so it cannot be played in a normal Web game",
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: [], definitions: {}});
  assert.ok(ctx.view.card_definitions.some(card => card.id === "C064"));
});
