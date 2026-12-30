"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E053 ボアスピア (Boar Spear): minor improvement, cost 1 wood + 1 stone, 1
// printed point. Each time a wild boar is gained outside the harvest breeding
// phase, may immediately convert it into 4 food.
test("E053: gaining a boar outside breeding offers a browser conversion button", {
  timeout: 300000,
  todo: "Web が E053 の boar_spear_convert 決定（猪1頭→食料4）を描画できず、変換操作ができない",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E053", "E2E_SETUP_E053"],
    definitions: {
      E2E_SETUP_E053: richOccupation("E2E_SETUP_E053", [], {wood: 30}),
    },
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E053"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E053");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E053"),
    idle, 600);
  const before = view.public.players[0];
  view = await playMinor(ctx, "E053");
  assert.ok(view.public.players[0].played_cards.includes("E053"));
  assert.equal(view.public.players[0].supply.wood, before.supply.wood - 1, "pays 1 wood");
  assert.equal(view.public.players[0].supply.stone, before.supply.stone - 1, "pays 1 stone");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.stable_cells ?? []).length > 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  const stable = view.detail_hints.farm_expansion.stable_cells[0];
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables: [stable]}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("pig_market") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.pig_market ?? 0) >= 1 &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 900);
  const foodBefore = view.public.players[0].supply.food;
  view = await api("/api/play", {
    space: "pig_market",
    detail: {Animals: {animal: "boar", to_pastures: [], to_stables: [stable], pet: false, cook: 0, discard: 0, to_cards: []}},
  });
  assert.equal(view.decision?.type, "boar_spear_convert", "the boar gain opens the Boar Spear decision");
  assert.equal(view.decision.source_card, "E053");
  await page.reload();
  await page.waitForFunction(() => state?.decision?.source_card === "E053" && !busy);
  const convert = page.locator("#actions").getByRole("button").filter({hasText: /4/}).first();
  assert.equal(await convert.count() > 0, true, "the browser shows the convert-to-4-food button");
  const resolved = await ctx.uiPost("/api/decision", () => convert.click());
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view.public.players[0];
  assert.equal(after.supply.food, foodBefore + 4, "the boar is converted into 4 food");
  assert.equal(animalCount(after, "boar"), 0, "the converted boar is gone");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E053"));
  });
  assert.deepEqual(errors, []);
});
