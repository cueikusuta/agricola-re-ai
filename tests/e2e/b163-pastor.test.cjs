"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quiet, quietExcept, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B163: Pastor grants wood 3, clay 2, reed 1, stone 1 when only the owner has a 2-room house", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B163", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B163", "E2E_SETUP_B163"],
    definitions: {E2E_SETUP_B163: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B163");
  assert.ok(view.hand.includes("B163"), "B163 stays in hand until the condition can be met");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);

  let guard = 0;
  while (!view.public.finished && guard++ < 200) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const ready = view.public.active_player === 0 && view.public.workers_placed[0] === 0 &&
      view.legal.includes("lessons") && !view.decision && !view.harvest;
    const others = view.public.players.slice(1)
      .map(player => player.farm.filter(cell => cell.tile === "Room").length);
    if (ready && others.every(count => count !== 2)) break;
    const action = quietExcept();
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action(view)[0], detail: action(view)[1] ?? "None"});
  }
  const others = view.public.players.slice(1)
    .map(player => player.farm.filter(cell => cell.tile === "Room").length);
  assert.ok(others.every(count => count !== 2), "every other player lives in a non-2-room house");
  const ownRooms = view.public.players[0].farm.filter(cell => cell.tile === "Room").length;
  assert.equal(ownRooms, 2, "the owner still lives in a 2-room house");

  const before = {...view.public.players[0].supply};
  view = await playOccupation(ctx, "B163");
  const after = view.public.players[0].supply;
  assert.equal(after.wood, before.wood + 3, "B163 grants 3 wood");
  assert.equal(after.clay, before.clay + 2, "B163 grants 2 clay");
  assert.equal(after.reed, before.reed + 1, "B163 grants 1 reed");
  assert.equal(after.stone, before.stone + 1, "B163 grants 1 stone");
  assert.ok(view.public.players[0].played_cards.includes("B163"));

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B163"));
    assert.equal(loaded.public.players[0].supply.wood, after.wood,
      "the B163 resources survive save/reload");
  });
  assert.deepEqual(errors, []);
});
