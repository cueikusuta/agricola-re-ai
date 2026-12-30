"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, isField, playOccupation, setupOccupation, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D112: Young Farmer gains 1 grain after Major Improvement and offers a Sow action", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D112", {
    food: 25, wood: 10, clay: 10, reed: 10, stone: 10, grain: 3, vegetable: 2,
  }, [
    {OnPlayPlowField: {fields: 1, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D112", "E2E_SETUP_D112"],
    definitions: {E2E_SETUP_D112: setup},
  });
  const {api, page, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "major_improvement"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D112");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.round >= 2 && v.hand.includes("D112") && !v.decision && !v.harvest,
    choose, 600);
  view = await playOccupation(ctx, "D112");
  assert.ok(view.public.players[0].played_cards.includes("D112"));
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0] && !v.decision && !v.harvest,
    choose, 600);
  const before = view.public.players[0];
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  const after = view.public.players[0];
  assert.ok(after.improvements.includes("fireplace2"));
  assert.equal(after.supply.grain, before.supply.grain + 1,
    "using Major Improvement grants 1 grain");
  assert.ok(view.decision, "the optional free Sow action is offered");
  await page.reload();
  await page.waitForFunction(() => !!state?.decision && !busy);
  const labels = await page.locator("#actions button").allTextContents();
  const sow = page.locator("#actions button", {hasText: "種をまく"});
  assert.ok(await sow.count() > 0, `a Sow button is offered (buttons: ${labels.join(", ")})`);
  await sow.first().click();
  await page.waitForSelector("#editor[open]");
  const fieldCell = after.farm.findIndex(isField);
  assert.ok(fieldCell >= 0, "a plowed field is ready to sow");
  await page.locator("#plants").fill(`${fieldCell}:小麦`);
  const resolved = await ctx.uiPost("/api/decision", () => page.locator("#confirm").click());
  assert.equal(resolved.ok, true, resolved.text);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D112"));
    assert.ok(loaded.public.players[0].improvements.includes("fireplace2"));
  });
  assert.deepEqual(errors, []);
});
