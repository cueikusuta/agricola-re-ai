"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  confirmHarvestUi, driveUntil, finishHarvest, openHarvestEditor, playMinor, playOccupation,
  reachFeeding, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch15.cjs");

test("C041: Farm Store offers to exchange 1 food for 2 different resources or 1 vegetable after feeding", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C041", {food: 20, wood: 4, clay: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C041", "E2E_SETUP_C041"],
    definitions: {E2E_SETUP_C041: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C041");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  view = await playMinor(ctx, "C041");
  assert.ok(view.public.players[0].played_cards.includes("C041"));

  view = await reachFeeding(api, view, safe);
  const meals = view.feeding_hints.owed_food;
  await openHarvestEditor(page);
  const confirmed = await confirmHarvestUi(page);
  assert.equal(confirmed.ok, true, confirmed.text);
  view = confirmed.view;
  assert.ok(view.decision, "after feeding, the C041 optional exchange must be offered");
  assert.equal(view.decision.type, "spend_resource");
  assert.equal(view.decision.source_card, "C041");

  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "spend_resource" && !busy);
  const before = view.public.players[0];
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
    page.locator("#spendResourceOption_0").click(),
  ]);
  assert.equal(response.ok(), true, await response.text());
  view = await response.json();
  assert.equal(view.decision, null, "the C041 decision is settled");
  view = await finishHarvest(api, view);
  const after = view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - meals - 1, "1 food is paid after the meals");
  assert.equal(after.supply.wood, before.supply.wood + 1, "1 wood is gained");
  assert.equal(after.supply.clay, before.supply.clay + 1, "1 clay is gained");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C041"));
  });
  assert.deepEqual(errors, []);
});
