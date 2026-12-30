"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");
const {openHarvestEditor} = require("./support/verify-batch15.cjs");

test("C109: Schnapps Distiller converts 1 vegetable into 5 food in the feeding phase", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C109",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C109", "E2E_SETUP_C109"],
    definitions: {E2E_SETUP_C109: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C109");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C109"),
    quietPick, 400);
  view = await playOccupation(ctx, "C109");
  assert.ok(view.public.players[0].played_cards.includes("C109"));

  let guard = 0;
  while (!view.harvest && !view.public.finished && guard++ < 300) {
    assert.equal(view.decision, null, "no decision interrupts the setup");
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.harvest?.phase, "feeding", "the harvest reached its feeding phase");
  const before = view.public.players[0].supply;

  const editor = await openHarvestEditor(page);
  const labels = await editor.locator("label").allTextContents();
  assert.ok(labels.some(label => label.includes("シュナップス蒸留者")),
    "the feeding editor offers C109's vegetable-for-food exchange");
  await page.locator("#c109Cook").check();
  const [response] = await Promise.all([
    page.waitForResponse(r => r.request().method() === "POST" &&
      new URL(r.url()).pathname === "/api/harvest"),
    page.locator("#confirm").click(),
  ]);
  assert.equal(response.ok(), true, await response.text());
  let after = await response.json();
  after = await finishHarvest(api, after);
  const finished = after.public.players[0].supply;
  assert.equal(before.vegetable - finished.vegetable, 1, "1 vegetable is spent");
  assert.equal(finished.food - before.food, 1,
    "5 food gained minus the 4-food feeding cost leaves +1 food");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C109"));
    assert.equal(loaded.public.players[0].supply.vegetable, finished.vegetable);
    assert.equal(loaded.public.players[0].supply.food, finished.food);
  });
  assert.deepEqual(errors, []);
});
