"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B098: Organic Farmer scores 1 bonus point per occupied pasture with spare capacity of 3+", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B098", {food: 24, wood: 8});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B098", "E2E_SETUP_B098"],
    definitions: {E2E_SETUP_B098: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B098");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B098");
  assert.ok(view.public.players[0].played_cards.includes("B098"));

  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  const pastureId = view.public.players[0].pastures[0].id;
  assert.equal(view.public.players[0].pastures[0].cells.length, 2,
    "a 2-space pasture holds 4 animals");

  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.sheep_market ?? 0) >= 1, safe);
  const pile = view.public.animal_accumulations.sheep_market;
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {
      animal: "sheep", to_pastures: [[pastureId, 1]], to_stables: [],
      pet: false, cook: 0, discard: pile - 1, to_cards: [],
    }},
  });
  const pasture = view.public.players[0].pastures[0];
  assert.equal(pasture.animal, "sheep");
  assert.equal(pasture.quantity, 1, "one sheep grazes in the 2-space pasture");

  for (let guard = 0; guard < 500 && !view.public.finished; guard++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = safe(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.finished, true, "the game finishes");
  const score = view.standings.scores.find(entry => entry.player_id === 0);
  assert.equal(score.categories.card_bonus, 1,
    "a 2-space pasture with 1 sheep (3 spare) scores 1 bonus point");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores.find(entry => entry.player_id === 0).categories.card_bonus, 1);
  });
  assert.deepEqual(errors, []);
});
