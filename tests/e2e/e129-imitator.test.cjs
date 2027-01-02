"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  finishHarvest, playOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

const SKIP = new Set(["forest", "copse", "grove", "clay_pit", "reed_bank", "fishing", "day_laborer"]);

// E129 模倣者 (Imitator): while the owner has a person on Day Laborer, in
// rounds 1-9 they may use occupied non-accumulating action spaces.
test("E129: a person on Day Laborer lets the owner use an occupied non-accumulating space", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E129", "E2E_SETUP_E129"],
    definitions: {E2E_SETUP_E129: {id: "E2E_SETUP_E129", kind: "occupation", cost: [], points: 0, effects: []}},
  });
  const {api, errors} = ctx;
  let view = ctx.view;
  view = await driveTurn(api, view, v => v.legal.includes("day_laborer"));
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  view = await driveTurn(api, view,
    v => v.legal.includes("lessons") && v.hand.includes("E129") &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  view = await playOccupation(ctx, "E129");
  assert.ok(view.public.players[0].played_cards.includes("E129"));
  let usable = null;
  for (let round = 0; round < 8 && !usable; round++) {
    if (view.public.round > 9) break;
    view = await driveTurn(api, view, v => v.legal.includes("day_laborer"));
    view = await api("/api/play", {space: "day_laborer", detail: "None"});
    view = await driveTurn(api, view, () => true);
    const occupied = Object.entries(view.public.space_occupants || {})
      .filter(([space, count]) => count > 0 && !SKIP.has(space) && view.legal.includes(space))
      .map(([space]) => space);
    if (occupied.length) {
      usable = occupied[0];
      break;
    }
  }
  assert.ok(usable, "an occupied non-accumulating space became usable in rounds 1-9");
  assert.ok(view.legal.includes(usable), "E129 makes the occupied non-accumulating space legal");
  const grainBefore = view.public.players[0].supply.grain;
  const used = await api("/api/play", {space: usable, detail: "None"});
  assert.equal(used.public.players[0].supply.grain, grainBefore + 1,
    "E129 let the owner use the occupied grain_seeds space");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E129"));
    assert.equal(loaded.public.players[0].supply.grain, grainBefore + 1);
  });
  assert.deepEqual(errors, []);
});

async function driveTurn(api, view, ready) {
  let current = view;
  for (let step = 0; step < 900; step++) {
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    assert.equal(current.decision, null);
    if (ready(current) && current.public.active_player === 0) return current;
    const space = ["clay_pit", "reed_bank", "fishing"].find(id => current.legal.includes(id));
    assert.ok(space, `a filler space at round ${current.public.round}`);
    current = await api("/api/play", {space, detail: "None"});
  }
  throw new Error("could not reach the requested turn state");
}
