"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playMinor, playOccupation, richOccupation, safe, saveReload, start,
} = require("./support/verify-batch23.cjs");

async function nextFeeding(api, view) {
  let current = view;
  for (let step = 0; step < 500; step++) {
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type}`);
    if (current.harvest) {
      if (current.harvest.phase === "feeding") return current;
      current = await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    if (current.public.finished) throw new Error("game finished before the feeding phase");
    const action = safe(current);
    assert.ok(action, `no safe action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error("feeding phase not reached");
}

async function settle(api, view) {
  let current = view;
  while (current.harvest) current = await api("/api/harvest", {breeding: {births: []}});
  return current;
}

// E037 牛の頭骨 (Ox Skull): minor improvement, free, prerequisite 1 cattle.
// On play gain 1 food; at scoring gain 3 bonus points when the owner has no
// cattle.
test("E037: on play gains 1 food, and scoring pays 3 once the cattle is gone", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E037", "E2E_SETUP_E037_A", "E2E_SETUP_E037_B"],
    definitions: {
      E2E_SETUP_E037_A: richOccupation("E2E_SETUP_E037_A", [], {wood: 30}),
      E2E_SETUP_E037_B: richOccupation("E2E_SETUP_E037_B", [
        {OnPlayGainAnimal: {animal: "cattle", amount: 1}},
      ]),
    },
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E037_A"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E037_A");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.stable_cells ?? []).length > 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  const stableCell = view.detail_hints.farm_expansion.stable_cells[0];
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables: [stableCell]}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E2E_SETUP_E037_B"),
    idle, 600);
  view = await playOccupation(ctx, "E2E_SETUP_E037_B");
  assert.equal(animalCount(view.public.players[0], "cattle"), 1, "the owner has a cattle");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E037"),
    idle, 600);
  const foodBefore = view.public.players[0].supply.food;
  view = await playMinor(ctx, "E037");
  assert.ok(view.public.players[0].played_cards.includes("E037"));
  assert.equal(view.public.players[0].supply.food, foodBefore + 1, "gains 1 food on play");
  assert.equal(view.standings.scores[0].categories.card_bonus, 0,
    "no Ox Skull bonus while the owner still has cattle");

  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.public.workers_placed[0] < v.public.work_quota[0],
    safe, 600);
  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("fireplace2");
  const bought = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  assert.ok(bought.view.public.players[0].improvements.includes("fireplace2"));

  const feeding = await nextFeeding(api, bought.view);
  const fed = await api("/api/harvest", {
    feeding: {
      priorities: ["cattle", "stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar"],
      preserve_pairs_first: false,
      extra_crafting: [],
    },
  });
  const resolved = await settle(api, fed);
  assert.equal(animalCount(resolved.public.players[0], "cattle"), 0, "the cattle is cooked");
  assert.equal(resolved.standings.scores[0].categories.card_bonus, 3,
    "with no cattle, Ox Skull scores 3 bonus points");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E037"));
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 3);
  });
  assert.deepEqual(errors, []);
});
