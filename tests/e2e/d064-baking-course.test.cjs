"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D064: Baking Course offers a Bake Bread action at the end of a harvest-free round", {
  timeout: 240000,
  todo: "Web は収穫のないラウンド終了時の D064 任意パン焼きアクションを提示せず、ラウンドが自動で進む（decision null）",
}, async t => {
  const setup = richSetup("E2E_SETUP_D064", {grain: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D064", "E2E_SETUP_D064"],
    definitions: {E2E_SETUP_D064: setup},
  });
  const {api, page, errors} = ctx;
  const choose = filler(["lessons", "meeting_place"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D064");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D064") && !v.decision && !v.harvest,
    choose, 300);
  const beforeCard = view.public.players[0];
  view = await playMinor(ctx, "D064");
  assert.ok(view.public.players[0].played_cards.includes("D064"));
  let current = view;
  for (let step = 0; step < 100 && !current.decision && current.public.round === 1; step++) {
    if (current.harvest) break;
    assert.equal(current.public.finished, false, "the game does not finish in round 1");
    const action = choose(current);
    assert.ok(action, `no filler action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(current.decision, "the round-end Bake Bread offer is presented");
  assert.equal(current.decision.source_card, "D064");
  await page.reload();
  await page.waitForFunction(() => !!state?.decision && !busy);
  const labels = await page.locator("#actions button").allTextContents();
  const bake = page.locator("#actions button", {hasText: /パンを焼く|焼く/});
  assert.ok(await bake.count() > 0, `a Bake Bread button is offered (buttons: ${labels.join(", ")})`);
  const grainBefore = current.public.players[0].supply.grain;
  const foodBefore = current.public.players[0].supply.food;
  const resolved = await ctx.uiPost("/api/decision", () => bake.first().click());
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view.public.players[0];
  assert.equal(after.supply.grain, grainBefore - 1, "baking consumes 1 grain");
  assert.equal(after.supply.food, foodBefore + 2, "baking grants 2 food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D064"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
