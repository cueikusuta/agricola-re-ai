"use strict";

const assert = require("node:assert/strict");
const batch21 = require("./verify-batch21.cjs");

function richOccupation(id, extraEffects = [], extra = {}) {
  return batch21.setupOccupation(id, {
    food: 25, wood: 10, clay: 10, reed: 10, stone: 10, grain: 3, vegetable: 2, ...extra,
  }, extraEffects);
}

async function readSave(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return JSON.parse(saved.save_text);
}

async function reachFeeding(api, view, choose, maxSteps = 600) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.decision) {
      throw new Error(`unexpected decision ${current.decision.type} at round ${current.public.round}`);
    }
    if (current.harvest) {
      if (current.harvest.phase === "feeding") return current;
      current = await batch21.finishHarvest(api, current);
      continue;
    }
    if (current.public.finished) break;
    const action = choose(current);
    assert.ok(action, `no quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("feeding phase was not reached");
}

module.exports = {
  ...batch21,
  reachFeeding,
  readSave,
  richOccupation,
};
