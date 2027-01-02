"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place"]
    .find(id => v.legal.includes(id));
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

test("B125: Estate Worker places wood, clay, reed and stone on the next four round spaces and collects them", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B125", {food: 24});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B125", "E2E_SETUP_B125"],
    definitions: {E2E_SETUP_B125: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B125");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  view = await playOccupation(ctx, "B125");
  assert.ok(view.public.players[0].played_cards.includes("B125"));

  const goods = ["wood", "clay", "reed", "stone"];
  for (let i = 0; i < goods.length; i++) {
    if (i === 2) {
      view = await saveReload(ctx, loaded => {
        assert.ok(loaded.public.players[0].played_cards.includes("B125"));
      });
    }
    const before = view.public.players[0].supply[goods[i]];
    view = await advanceOneRound(api, view);
    assert.equal(view.public.players[0].supply[goods[i]], before + 1,
      `B125 pays 1 ${goods[i]} at the start of the next round space`);
  }

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B125"));
  });
  assert.deepEqual(errors, []);
});
