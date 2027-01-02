"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds"].find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B116: Shoreforester gains 1 wood on play and 1 wood when the empty Reed Bank receives reed", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B116", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B116", "E2E_SETUP_B116"],
    definitions: {E2E_SETUP_B116: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B116");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  const woodBeforePlay = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "B116");
  assert.ok(view.public.players[0].played_cards.includes("B116"));
  assert.equal(view.public.players[0].supply.wood, woodBeforePlay + 1, "+1 wood on play");

  view = await driveUntil(api, view,
    v => v.legal.includes("reed_bank") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 1 && !v.decision && !v.harvest, quietPick, 400);
  const round = view.public.round;
  const woodBeforeTake = view.public.players[0].supply.wood;
  view = await api("/api/play", {space: "reed_bank", detail: "None"});
  while (view.public.round === round) {
    assert.equal(view.decision, null, "no decision interrupts the quiet round");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(view.public.players[0].supply.wood, woodBeforeTake + 1,
    "B116 adds 1 wood when the empty Reed Bank receives reed at round start");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B116"));
  });
  assert.deepEqual(errors, []);
});
