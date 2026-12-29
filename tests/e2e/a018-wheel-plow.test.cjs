"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A018: first-person Farmland offers the optional extra 2-field plow", {
  timeout: 150000,
}, async t => {
  const setup1 = {
    id: "E2E_SETUP_A018_1", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 4}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 6}},
    ],
  };
  const setup2 = {id: "E2E_SETUP_A018_2", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["A018", "E2E_SETUP_A018_1", "E2E_SETUP_A018_2"],
    definitions: {E2E_SETUP_A018_1: setup1, E2E_SETUP_A018_2: setup2},
  });
  const {page, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A018_1");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_SETUP_A018_2");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A018");
  view = await drive(api, view,
    v => v.public.start_player === 0 && v.legal.includes("farmland") && !v.decision,
    v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  const acted = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.ok(acted.decision, "A018 must offer the optional extra-field plow decision");
  assert.equal(acted.decision.type, "farmland_plow");
  assert.equal(acted.decision.source_card, "A018");
  assert.equal(acted.decision.amount, 2);
  const sites = acted.decision.valid_sites.slice(0, 2);
  const fieldsBefore = acted.public.players[0].farm.filter(c => c.tile && c.tile.Field).length;
  await reload();
  const invalid = await page.request.post(new URL("/api/decision", BASE).href, {
    data: {decision_id: acted.decision.decision_id, cells: [999]},
  });
  assert.equal(invalid.ok(), false, "an unoffered plow site is rejected");
  const boxes = page.locator('#actions input[type="checkbox"]');
  await boxes.nth(0).check();
  await boxes.nth(1).check();
  const accept = page.locator("#actions button", {hasText: "選んだ2マスを耕す"});
  await accept.waitFor({state: "visible"});
  const decided = await ctx.uiPost("/api/decision", () => accept.click());
  assert.equal(decided.ok, true, decided.text);
  assert.equal(decided.view.decision, null);
  const fieldsAfter = decided.view.public.players[0].farm.filter(c => c.tile && c.tile.Field).length;
  assert.equal(fieldsAfter, fieldsBefore + 2, "the chosen 2 extra fields are plowed");
  assert.ok(sites.length === 2);
});
