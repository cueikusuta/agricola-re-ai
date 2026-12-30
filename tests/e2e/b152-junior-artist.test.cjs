"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B152: Junior Artist moves the Day Laborer worker to Lessons for E145 with the chosen doubling", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B152", {food: 20, clay: 3});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B152", "E145", "E2E_SETUP_B152"],
    definitions: {E2E_SETUP_B152: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B152");
  view = await driveUntil(api, view,
    v => v.legal.includes("extra_lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B152", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("B152"));
  view = await driveUntil(api, view,
    v => v.legal.includes("day_laborer") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 400);
  const workersBefore = view.public.workers_placed[0];
  const foodBeforeDayLabor = view.public.players[0].supply.food;
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  assert.equal(view.decision?.type, "b152_junior_artist", "B152 offers the optional move");
  assert.equal(view.decision?.source_card, "B152");
  assert.ok(view.decision?.targets?.includes("lessons"), "the empty Lessons space is offered");
  const before = view.public.players[0];
  const clayBefore = before.supply.clay;
  assert.ok(clayBefore >= 1, "the setup supplied clay to double");

  await ctx.reload();
  const occupation = page.locator('.b152Occupation[data-space="lessons"]');
  await occupation.selectOption("E145");
  const choice = page.locator('.b152Extra[data-space="lessons"] .b152Choice');
  assert.equal(await choice.count(), 1, "E145 exposes its doubling choice");
  await choice.selectOption("0");
  const accepted = await ctx.uiPost("/api/decision", () =>
    page.locator('.b152Submit[data-space="lessons"]').click());
  const after = accepted.view.public.players[0];
  assert.ok(after.played_cards.includes("E145"), "E145 is played through the moved worker");
  assert.equal(after.supply.clay, clayBefore * 2, "E145 doubles the chosen clay stock");
  assert.equal(after.supply.food, foodBeforeDayLabor + 2 - 1 - 1,
    "Day Laborer adds 2 food, then the 1-food move and 1-food Lessons fee are paid");
  assert.equal(accepted.view.public.workers_placed[0], workersBefore + 1,
    "the same worker is committed on the target space");
  const acceptedUsed = accepted.view.public.used_by_player?.[0] ?? [];
  assert.ok(acceptedUsed.includes("lessons"),
    "the moved worker finishes on Lessons");
  assert.ok(!acceptedUsed.includes("day_laborer"),
    "Day Laborer is vacated by the move");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E145"));
    assert.equal(loaded.public.players[0].supply.clay, after.supply.clay);
  });
  assert.deepEqual(errors, []);
});

test("B152: declining leaves the Day Laborer worker, food, and hand untouched", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B152", {food: 20, clay: 3});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B152", "E145", "E2E_SETUP_B152"],
    definitions: {E2E_SETUP_B152: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B152");
  view = await driveUntil(api, view,
    v => v.legal.includes("extra_lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B152", "extra_lessons");
  view = await driveUntil(api, view,
    v => v.legal.includes("day_laborer") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 400);
  const workersBefore = view.public.workers_placed[0];
  const foodBeforeDayLabor = view.public.players[0].supply.food;
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  assert.equal(view.decision?.type, "b152_junior_artist");
  const before = view.public.players[0];

  await ctx.reload();
  const declined = await ctx.uiPost("/api/decision", () => page.locator("#b152Decline").click());
  const after = declined.view.public.players[0];
  assert.equal(after.supply.food, foodBeforeDayLabor + 2,
    "declining keeps the Day Laborer 2 food and pays no move or lesson cost");
  assert.equal(after.supply.clay, before.supply.clay);
  assert.ok(!after.played_cards.includes("E145"));
  assert.equal(declined.view.public.workers_placed[0], workersBefore + 1);
  const declinedUsed = declined.view.public.used_by_player?.[0] ?? [];
  assert.ok(declinedUsed.includes("day_laborer"),
    "declining leaves the worker on Day Laborer");
  assert.ok(!declinedUsed.includes("lessons"));
  assert.deepEqual(errors, []);
});
