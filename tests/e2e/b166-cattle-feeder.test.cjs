"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B166: Cattle Feeder offers paying 1 food for 1 cattle after Grain Seeds", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B166", {food: 25});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B166", "E2E_SETUP_B166"],
    definitions: {E2E_SETUP_B166: setup},
  });
  const {api, page, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B166");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B166");
  assert.ok(view.public.players[0].played_cards.includes("B166"));

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_seeds") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 400);
  const foodBefore = view.public.players[0].supply.food;
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.equal(view.decision?.type, "b166_cattle_purchase", "Grain Seeds opens the B166 purchase");
  assert.equal(view.decision.source_card, "B166");
  assert.equal(view.public.players[0].pet, null, "no cattle is placed before the choice");

  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "b166_cattle_purchase" && !busy);
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
    page.locator("#b166Purchase0").click(),
  ]);
  assert.equal(response.ok(), true, await response.text());
  const resolved = await response.json();
  assert.equal(resolved.decision, null);
  assert.equal(resolved.public.players[0].supply.food, foodBefore - 1, "B166 paid 1 food");
  assert.equal(resolved.public.players[0].pet, "cattle", "B166 placed the purchased cattle");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B166"));
    assert.equal(loaded.public.players[0].pet, "cattle");
  });
  assert.deepEqual(errors, []);
});
