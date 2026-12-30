"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C145: Forest Reviewer gains 1 reed when the second of Grove/Forest is used in the same round", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C145", {food: 20});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["C145", "E2E_SETUP_C145"],
    definitions: {E2E_SETUP_C145: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C145");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C145"),
    quietPick, 600);
  view = await playOccupation(ctx, "C145");
  assert.ok(view.public.players[0].played_cards.includes("C145"));

  let groveRound = null;
  let reedBefore = null;
  let reedAfter = null;
  for (let step = 0; step < 800 && !view.harvest && !view.decision && !view.public.finished; step++) {
    if (groveRound === null && view.legal.includes("grove")) {
      groveRound = view.public.round;
      view = await api("/api/play", {space: "grove", detail: "None"});
      continue;
    }
    if (groveRound === view.public.round && view.legal.includes("forest")) {
      reedBefore = view.public.players[0].supply.reed;
      view = await api("/api/play", {space: "forest", detail: "None"});
      reedAfter = view.public.players[0].supply.reed;
      break;
    }
    const space = ["clay_pit", "reed_bank", "day_laborer", "fishing", "copse", "hollow",
      "resource_market", "grain_seeds", "meeting_place"].find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.notEqual(reedBefore, null, "Grove was used and Forest followed in the same round");
  assert.equal(reedAfter - reedBefore, 1, "the owner gains 1 reed from the paired use");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C145"));
    assert.equal(loaded.public.players[0].supply.reed, reedAfter);
  });
  assert.deepEqual(errors, []);
});
