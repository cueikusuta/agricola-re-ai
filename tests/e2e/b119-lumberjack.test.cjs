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

async function advanceOneRound(api, view) {
  const round = view.public.round;
  let current = view;
  while (current.public.round === round) {
    assert.equal(current.decision, null, "no decision interrupts the quiet round");
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    const action = quietPick(current);
    assert.ok(action, `no quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  return current;
}

test("B119: Lumberjack gains 1 wood on play and places 1 wood on future round spaces per fence", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B119", {food: 20, wood: 10, reed: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B119", "E2E_SETUP_B119"],
    definitions: {E2E_SETUP_B119: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B119");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 1 && !v.decision && !v.harvest, quietPick);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  assert.equal(view.public.players[0].fences.length, 4, "one 1-cell pasture uses 4 fences");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick);
  const woodBeforePlay = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "B119");
  assert.ok(view.public.players[0].played_cards.includes("B119"));
  assert.equal(view.public.players[0].supply.wood, woodBeforePlay + 1, "+1 wood on play");

  for (let i = 0; i < 4; i++) {
    if (i === 2) {
      view = await saveReload(ctx, loaded => {
        assert.ok(loaded.public.players[0].played_cards.includes("B119"));
      });
    }
    const woodBefore = view.public.players[0].supply.wood;
    view = await advanceOneRound(api, view);
    assert.equal(view.public.players[0].supply.wood, woodBefore + 1,
      `the wood placed on the next round space (round ${view.public.round}) is collected`);
  }

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B119"));
  });
  assert.deepEqual(errors, []);
});
