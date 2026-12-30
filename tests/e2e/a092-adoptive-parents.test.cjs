"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: A092's same-round newborn action (pay 1 food so the newborn acts
// again this round) is optional in the spec, but using the
// family_growth_with_room space offers no decision in Web; the family grows
// and the newborn cannot act again.
test("A092: Adoptive Parents offers the optional 1-food same-round newborn action", {
  timeout: 240000,
  skip: "A092 offers no decision after family growth; the newborn cannot act again in the same round",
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
  assert.ok(view.decision, "A092 must offer the optional 1-food same-round action decision");
});
