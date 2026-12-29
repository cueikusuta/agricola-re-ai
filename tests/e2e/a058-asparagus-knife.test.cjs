"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: A058's spec marks the returning-home exchange optional (rounds
// 8/10/12, player chooses whether to take 1 vegetable from one field for
// 3 food + 1 bonus point), but the round-end dispatcher auto-applies the
// exchange whenever a planted vegetable field exists. Observed in the browser
// at the end of round 8: vegetable field 2 -> 1, food +3, bonus +1, no
// decision offered. Enable once the optional field choice is wired.
test("A058: Asparagus Knife offers an optional returning-home vegetable exchange in round 8", {
  timeout: 240000,
  skip: "A058 auto-applies the vegetable -> 3 food + 1 point exchange at round 8 with no optional choice; reproduction in the PR body",
}, async t => {
  const setup = {
    id: "E2E_SETUP_A058", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "food", amount: 24}},
      {OnPlayGain: {good: "vegetable", amount: 2}},
      {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
      {OnPlaySowCrop: {crop: "vegetable", max_fields: 1}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A058", "E2E_SETUP_A058"], definitions: {E2E_SETUP_A058: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A058");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A058");
  view = await drive(api, view, v => v.public.round >= 8 && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile && c.tile.Field && c.tile.Field.crop === null);
  view = await api("/api/play", {space: "grain_utilization", detail: {Sow: {plantings: [{cell, crop: "vegetable", extra: false}], bake: 0}}});
  let current = view;
  let offered = false;
  for (let guard = 0; guard < 20 && current.public.round === 8; guard++) {
    if (current.decision) { offered = true; break; }
    if (current.harvest) { current = await finishHarvestApi(api, current); continue; }
    const space = ["clay_pit", "reed_bank", "forest", "copse", "grove"].find(id => current.legal.includes(id));
    assert.ok(space, `no round-8 action at round ${current.public.round}`);
    current = await api("/api/play", {space, detail: "None"});
  }
  assert.equal(offered, true, "A058 must offer the optional returning-home exchange decision");
});
