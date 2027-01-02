"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C133: Soldier scores 1 bonus point per stone+wood pair left in supply", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C133", {food: 30, wood: 2, stone: 2});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C133", "E2E_SETUP_C133"],
    definitions: {E2E_SETUP_C133: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C133");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C133"),
    quietPick, 600);
  view = await playOccupation(ctx, "C133");
  assert.ok(view.public.players[0].played_cards.includes("C133"));

  for (let step = 0; step < 1500 && !view.public.finished; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, "no decision interrupts the remaining rounds");
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.finished, true, "the game finishes");
  assert.equal(view.public.players[0].supply.stone, 2);
  assert.equal(view.public.players[0].supply.wood, 2);
  assert.equal(view.standings.scores[0].categories.card_bonus, 2,
    "two stone+wood pairs score two bonus points");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C133"));
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 2);
  });
  assert.deepEqual(errors, []);
});
