"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {start} = require("./support/verify-batch2.cjs");

// Known issue: A039 礼拝所 is deliberately excluded from the normal band/deal
// pool and from the Web "implemented" preset (src/cards/band_a.rs, Issue
// #3085), so a player cannot obtain the card in a standard browser game. Its
// definition is reachable only by injecting the definition through the
// experimental set. Publishing it in the standard pools changes protected
// seeded deals/pool fingerprints and needs a separate pool-design approval.
test("A039: Chapel can be obtained from the standard Web implemented card pool", {
  timeout: 60000,
  skip: "A039 is deliberately excluded from the Web implemented pool (Issue #3085); pool publication needs separate approval",
}, async t => {
  const ctx = await start(t, {cardIds: ["A039"], definitions: {}});
  const definitions = await ctx.api("/api/new", {players: 2, seed: 1, budget: 1, preset: "implemented"});
  assert.ok(definitions.card_definitions.some(c => c.id === "A039"));
});
