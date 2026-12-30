"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A092: Adoptive Parents offers the optional 1-food same-round newborn action", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A092", {wood: 12, reed: 8, food: 10});
  const ctx = await start(t, {cardIds: ["A092", "E2E_SETUP_A092"], definitions: {E2E_SETUP_A092: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A092");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A092");
  view = await drive(api, view, v => v.legal.includes("farm_expansion") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  view = await drive(api, view, v => v.legal.includes("family_growth_with_room") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(view.decision?.type, "a092_adopt_newborn",
    "A092 must offer the optional 1-food same-round action decision");
  const before = view.public.players[0];
  const quotaBefore = view.public.work_quota[0];
  view = await api("/api/decision", {decision_id: view.decision.decision_id, confirmed: true});
  assert.equal(view.decision, null);
  const after = view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 1, "accepting pays one food");
  assert.equal(view.public.work_quota[0], quotaBefore + 1, "accepting grants this round an extra placement");
  assert.ok(view.legal.length > 0, "the adopted newborn can act in the same round");
  const placedBefore = view.public.workers_placed[0];
  const extraSpace = ["day_laborer", "fishing", "grain_seeds", "traveling_players", "hollow"]
    .find(id => view.legal.includes(id));
  assert.ok(extraSpace, "a safe placeholder space is open for the adopted newborn");
  const afterPlacement = await api("/api/play", {space: extraSpace, detail: "None"});
  assert.equal(afterPlacement.public.workers_placed[0], placedBefore + 1,
    "the adopted newborn is actually placed this round");
});
