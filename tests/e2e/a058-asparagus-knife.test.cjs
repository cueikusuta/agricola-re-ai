"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// A058 アスパラガスナイフ: in the return-home phase of rounds 8, 10 and 12
// the owner may take 1 vegetable from one planted vegetable field and
// exchange it for 3 food + 1 bonus point. The round end must offer the
// optional field choice instead of applying it automatically.
test("A058: Asparagus Knife offers an optional returning-home vegetable exchange in round 8", {
  timeout: 240000,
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
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A058");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A058");
  view = await drive(api, view, v => v.public.round >= 8 && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile && c.tile.Field && c.tile.Field.crop === null);
  view = await api("/api/play", {space: "grain_utilization", detail: {Sow: {plantings: [{cell, crop: "vegetable", extra: false}], bake: 0}}});
  let current = view;
  for (let guard = 0; guard < 20 && current.public.round === 8 && !current.decision; guard++) {
    if (current.harvest) { current = await finishHarvestApi(api, current); continue; }
    const space = ["clay_pit", "reed_bank", "forest", "copse", "grove"].find(id => current.legal.includes(id));
    assert.ok(space, `no round-8 action at round ${current.public.round}`);
    current = await api("/api/play", {space, detail: "None"});
  }
  assert.equal(current.public.round, 8, "the offer arrives at the round-8 return-home phase");
  assert.equal(current.decision?.type, "returning_home_decision",
    "A058 must offer the optional returning-home exchange decision");
  assert.equal(current.decision?.source_card, "A058");
  assert.equal(current.decision?.player, 0);
  const options = current.decision?.options ?? [];
  const optionIndex = options.findIndex(option => option.label.includes("畑" + (cell + 1)));
  assert.ok(optionIndex >= 0, `the planted vegetable field is listed: ${JSON.stringify(options)}`);
  const before = current.public.players[0];
  const remainingBefore = before.farm[cell].tile.Field.remaining;
  await ctx.reload();
  const accepted = await ctx.uiPost("/api/decision", () =>
    page.getByRole("button", {name: options[optionIndex].label, exact: true}).click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = accepted.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 3, "1 field vegetable becomes 3 food");
  assert.equal(after.bonus_points, (before.bonus_points ?? 0) + 1, "the exchange grants 1 bonus point");
  assert.equal(after.farm[cell].tile.Field?.remaining ?? 0, remainingBefore - 1,
    "the chosen vegetable field loses exactly one vegetable");
  assert.deepEqual(errors, []);
});
