"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, drive, idleAction, loadSaveText, playMinor, playOccupation, start,
} = require("./support/verify-batch2.cjs");

const fields = player => player.farm
  .map((cell, index) => (cell.tile && cell.tile.Field ? index : -1))
  .filter(index => index >= 0);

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
  const preAction = view.public.players[0];
  const fieldsBefore = fields(preAction);
  const cell = preAction.farm.findIndex(c => c.tile === "Empty");
  const fixture = (await api("/api/save", {})).save_text;

  let acted = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.ok(acted.decision, "A018 must offer the optional extra-field plow decision");
  assert.equal(acted.decision.type, "farmland_plow");
  assert.equal(acted.decision.source_card, "A018");
  assert.equal(acted.decision.amount, 2);
  const sites = acted.decision.valid_sites.slice(0, 2);
  assert.equal(sites.length, 2);
  assert.ok(sites.every(site => site !== cell), "the extra fields never duplicate the base plow cell");
  assert.equal(new Set([cell, ...sites]).size, 3, "the base plow and two extra cells are distinct");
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
  const afterFarm = decided.view.public.players[0].farm;
  const fieldsAfter = fields(decided.view.public.players[0]);
  assert.deepEqual(fieldsAfter, [...fieldsBefore, cell, ...sites].sort((a, b) => a - b),
    "the base cell and the chosen 2 extra cells are plowed without duplicates");
  for (const index of [cell, ...sites]) {
    assert.ok(afterFarm[index].tile && afterFarm[index].tile.Field,
      `cell ${index} is a field after resolution`);
  }

  // Decline branch: the base Farmland plow still happens, but no extra fields.
  const loaded = await loadSaveText(ctx, fixture);
  const baseCell = loaded.public.players[0].farm.findIndex(c => c.tile === "Empty");
  const declinedPlay = await api("/api/play", {space: "farmland", detail: {Plow: {cell: baseCell}}});
  assert.ok(declinedPlay.decision, "A018 offers the decision on the loaded fixture");
  await reload();
  const decline = page.locator("#actions button", {hasText: "辞退する"});
  await decline.waitFor({state: "visible"});
  const declined = await ctx.uiPost("/api/decision", () => decline.click());
  assert.equal(declined.ok, true, declined.text);
  assert.equal(declined.view.decision, null);
  const declineFarm = declined.view.public.players[0];
  assert.deepEqual(fields(declineFarm), [...fieldsBefore, baseCell].sort((a, b) => a - b),
    "declining plows only the base Farmland cell");
  for (const site of sites) {
    assert.equal(declineFarm.farm[site].tile && declineFarm.farm[site].tile.Field, undefined,
      `the extra cell ${site} stays unplowed when declined`);
  }
});
