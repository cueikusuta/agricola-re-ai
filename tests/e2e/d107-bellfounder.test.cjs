"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

async function driveUntilDecision(api, view, choose = idle) {
  let current = view;
  for (let step = 0; step < 900; step++) {
    if (current.decision) return current;
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    assert.equal(current.public.finished, false, "the game ended before the round-end choice");
    const action = choose(current);
    assert.ok(action, `no filler action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("round-end decision was not reached");
}

// D107 釣鐘鋳造師 (Bellfounder): occupation, free, 0 points. At each returning
// home phase with at least 1 clay, may discard all clay for 3 food or 1 bonus
// point.
test("D107: the returning-home choice discards all clay for 3 food", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D107", "E2E_SETUP_D107"],
    definitions: {E2E_SETUP_D107: richOccupation("E2E_SETUP_D107")},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D107"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D107");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("D107"),
    idle, 600);
  view = await playOccupation(ctx, "D107");
  assert.ok(view.public.players[0].played_cards.includes("D107"));

  view = await driveUntilDecision(api, view);
  assert.equal(view.decision?.type, "returning_home_decision");
  assert.equal(view.decision.source_card, "D107");
  assert.ok(view.decision.options.some(option => option.label === "discard_all_clay_for_food"),
    "the discard-all-clay-for-food option is offered");
  const clayBefore = view.public.players[0].supply.clay;
  const foodBefore = view.public.players[0].supply.food;
  assert.ok(clayBefore >= 1, "the owner has clay to discard");
  await page.reload();
  await page.waitForFunction(() => state?.decision?.source_card === "D107" && !busy);
  const clicked = page.locator("#actions").getByRole("button", {name: "discard_all_clay_for_food"});
  const resolved = await ctx.uiPost("/api/decision", () => clicked.click());
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view.public.players[0];
  assert.equal(after.supply.clay, 0, "all clay is discarded");
  assert.equal(after.supply.food, foodBefore + 3, "gains 3 food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D107"));
    assert.equal(loaded.public.players[0].supply.clay, 0);
  });
  assert.deepEqual(errors, []);
});
