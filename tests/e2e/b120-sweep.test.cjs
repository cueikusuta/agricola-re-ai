"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, emptyCells, pick, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

function targetSpace(view) {
  const revealed = view.public.revealed;
  return revealed.length >= 2 ? revealed[revealed.length - 2] : null;
}

test("B120: Sweep gains 2 clay before using the space above the newest round card", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B120", {food: 20, wood: 8, clay: 8, reed: 4, stone: 4});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B120", "E2E_SETUP_B120"],
    definitions: {E2E_SETUP_B120: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B120");
  view = await driveQuiet(ctx, view,
    v => v.public.round === 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("lessons") &&
      !v.decision && !v.harvest);
  view = await playOccupation(ctx, "B120");
  assert.ok(view.public.players[0].played_cards.includes("B120"));

  view = await driveQuiet(ctx, view,
    v => v.public.round <= 3 && v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes(targetSpace(v)) &&
      (targetSpace(v) === "major_improvement" ||
        (targetSpace(v) === "fencing" && v.public.players[0].supply.wood >= 4)),
    300);
  const before = view.public.players[0];
  const space = targetSpace(view);
  if (space === "major_improvement") {
    view = await api("/api/play", {
      space,
      detail: {Buy: {improvement: "hearth4", instant_bake: 0}},
    });
    const after = view.public.players[0];
    assert.equal(after.supply.clay, before.supply.clay + 2 - 4,
      "Sweep pays 2 clay before the round-2 Major Improvement purchase");
    assert.ok(after.improvements.includes("hearth4"), "the major improvement was bought");
  } else {
    const cell = emptyCells(before)[0];
    view = await api("/api/play", {space, detail: {Fence: {pastures: [[cell]]}}});
    const after = view.public.players[0];
    assert.equal(after.supply.clay, before.supply.clay + 2,
      "Sweep pays 2 clay when the space above the newest round card is used");
    assert.equal(after.supply.wood, before.supply.wood - 4, "the pasture paid its fences");
  }
  const settled = view.public.players[0];
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B120"));
    assert.equal(loaded.public.players[0].supply.clay, settled.supply.clay);
  });
  assert.deepEqual(errors, []);
});
