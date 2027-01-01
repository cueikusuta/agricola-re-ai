"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, growSecondWorker, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E050 野草 (Wild Greens): each time you sow, gain 1 food for every distinct
// type of good sown in that action.
test("E050: sowing two distinct crop types yields 2 extra food", {
  timeout: 300000,
}, async t => {
  const setup = richOccupation("E2E_SETUP_E050", [
    {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E050", "E2E_SETUP_E050"],
    definitions: {E2E_SETUP_E050: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E050"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E050");
  view = await growSecondWorker(ctx, view);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E050") &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  view = await playMinor(ctx, "E050");
  assert.ok(view.public.players[0].played_cards.includes("E050"));

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  const fields = view.public.players[0].farm
    .map((cell, index) => (cell.tile && typeof cell.tile === "object" && cell.tile.Field ? index : -1))
    .filter(index => index >= 0);
  assert.equal(fields.length, 2);
  const foodBefore = view.public.players[0].supply.food;
  const grainBefore = view.public.players[0].supply.grain;
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {
      Sow: {
        plantings: [
          {cell: fields[0], crop: "grain", extra: false},
          {cell: fields[1], crop: "vegetable", extra: false},
        ],
        bake: 0,
      },
    },
  });
  const after = view.public.players[0];
  console.log("E050 delta", JSON.stringify({
    foodDelta: after.supply.food - foodBefore,
    grainDelta: after.supply.grain - grainBefore,
  }));
  assert.equal(after.supply.food, foodBefore + 2, "2 food for the two sown crop types");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E050"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
