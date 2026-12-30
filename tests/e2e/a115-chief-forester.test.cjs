"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A115: Chief Forester offers the granted single-field sow choice after a wood accumulation space", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A115", {food: 12, grain: 2});
  setup.effects.push({OnPlayPlowField: {fields: 1, adjacent: false, vegetable_only: false}});
  const ctx = await start(t, {cardIds: ["A115", "E2E_SETUP_A115"], definitions: {E2E_SETUP_A115: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A115");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A115");
  view = await drive(api, view, v => ["forest", "copse", "grove"].some(id => v.legal.includes(id)) && !v.decision,
    v => idleAction(v));
  const space = ["forest", "copse", "grove"].find(id => view.legal.includes(id));
  view = await api("/api/play", {space, detail: "None"});
  assert.ok(view.decision && view.decision.type === "sow_one_field",
    "A115 must present the granted single-field sow decision");
  const options = view.decision.options;
  assert.ok(options.length >= 1, "A115 offers at least one field/crop planting");
  view = await api("/api/decision", {decision_id: view.decision.decision_id, sow_one_field_option: 0});
  const planted = view.public.players[0].farm[options[0].cell];
  assert.ok(planted.tile && planted.tile.Field && planted.tile.Field.crop === options[0].crop,
    "the chosen field receives the chosen crop");
});
