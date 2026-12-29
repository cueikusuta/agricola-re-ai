"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {start} = require("./support/verify-batch2.cjs");

test("A039: Chapel can be obtained from the standard Web implemented card pool", {
  timeout: 60000,
}, async t => {
  const ctx = await start(t, {cardIds: ["A039"], definitions: {}});
  const definitions = await ctx.api("/api/new", {players: 2, seed: 1, budget: 1, preset: "implemented"});
  assert.ok(definitions.card_definitions.some(c => c.id === "A039"));
});
