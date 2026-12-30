"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("C001: Overhaul rebuilds fences keeping animals and passes left", {
  timeout: 360000,
}, async t => {
  const setupA = setupOccupation("E2E_SETUP_C001A", {food: 20, wood: 10});
  const setupB = setupOccupation("E2E_SETUP_C001B", {});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C001", "E2E_SETUP_C001A", "E2E_SETUP_C001B"],
    definitions: {E2E_SETUP_C001A: setupA, E2E_SETUP_C001B: setupB},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C001A");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "E2E_SETUP_C001B");
  assert.equal(view.public.players[0].played_cards.filter(id => id.startsWith("E2E_SETUP_C001")).length, 2,
    "two occupations are in play");

  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 300);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[12]]}}});
  const fencesBefore = view.public.players[0].fences.length;

  let guard = 0;
  while (!view.public.finished && guard++ < 300) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const accumulated = view.public.animal_accumulations?.sheep_market ?? 0;
    if (view.legal.includes("sheep_market") && accumulated > 0) {
      view = await api("/api/play", {
        space: "sheep_market",
        detail: {Animals: {
          animal: "sheep", to_pastures: [[0, 1]], to_stables: [],
          pet: false, cook: 0, discard: Math.max(0, accumulated - 1), to_cards: [],
        }},
      });
      break;
    }
    const action = quiet(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  const sheepBefore = view.public.players[0].pastures.reduce((total, pasture) => total + pasture.quantity, 0);
  assert.ok(sheepBefore >= 1, "a sheep lives in the old pasture");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 300);
  const woodBefore = view.public.players[0].supply.wood;
  view = await playMinor(ctx, "C001");
  assert.equal(view.public.players[0].supply.wood, woodBefore - 1, "C001 costs 1 wood");
  const fencesAfter = view.public.players[0].fences.length;
  assert.ok(fencesAfter >= fencesBefore && fencesAfter <= fencesBefore + 3,
    "C001 rebuilds the razed fences plus up to 3 from the supply");
  const sheepAfter = view.public.players[0].pastures.reduce((total, pasture) => total + pasture.quantity, 0);
  assert.equal(sheepAfter, sheepBefore, "no animal is lost while rebuilding fences");

  const saved = await api("/api/save", {});
  const game = JSON.parse(saved.save_text).game;
  assert.ok(game.cards.hands[1].includes("C001"), "C001 passes to the left neighbor's hand");
  assert.ok(!view.public.players[0].played_cards.includes("C001"), "C001 is not kept in the owner's area");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, woodBefore - 1);
  });
  assert.deepEqual(errors, []);
});
