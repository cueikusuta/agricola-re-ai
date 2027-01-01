"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

const OTHER_SPACES = [
  "clay_pit", "reed_bank", "fishing", "day_laborer", "forest", "copse",
  "resource_market", "grain_seeds", "meeting_place",
];

function avoidPair(view) {
  const space = OTHER_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C130: Outskirts Director offers 2 reed on the other space plus an extra person after Grove", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C130", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["C130", "E2E_SETUP_C130"],
    definitions: {E2E_SETUP_C130: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C130");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C130"),
    avoidPair, 600);
  view = await playOccupation(ctx, "C130");
  assert.ok(view.public.players[0].played_cards.includes("C130"));

  view = await driveUntil(api, view,
    v => v.legal.includes("grove") && v.public.active_player === 0 && !v.decision && !v.harvest,
    avoidPair, 600);
  view = await api("/api/play", {space: "grove", detail: "None"});
  assert.equal(view.decision?.type, "place_on_other_and_extra_worker",
    "C130 offers the optional paired accumulation placement");
  assert.equal(view.decision.other_space, "hollow");
  assert.equal(view.decision.amount, 2);
  assert.equal(view.decision.good, "reed");

  view = await api("/api/decision", {decision_id: view.decision.decision_id, confirmed: true});
  assert.equal(view.decision, null);
  assert.deepEqual(view.public.space_extra_goods, {hollow: {reed: 2}},
    "2 reed from the general supply are placed on Hollow");
  assert.ok(view.legal.includes("forest"), "the extra person may be placed on a still-free space");
  view = await api("/api/play", {space: "forest", detail: "None"});

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C130"));
    assert.deepEqual(loaded.public.space_extra_goods, {hollow: {reed: 2}});
  });
  assert.deepEqual(errors, []);
});
