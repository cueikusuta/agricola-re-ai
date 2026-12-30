"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playMinor, playOccupation, setupOccupation} = require("./support/verify.cjs");

// Web failure: the +1 food on play works, but the printed occupation-cost
// substitution (up to 2 food for 1 building resource) has no path in the Web
// UI. The Lessons editor only sends PlayOccupation without
// WithCostSubstitution, so the substitution option is never shown.
test("E060: Working Gloves substitutes 1 building resource for up to 2 food of an occupation cost", {
  timeout: 120000,
}, async t => {
  const firstSetup = setupOccupation("E2E_SETUP_E060_A", {wood: 1});
  const secondSetup = setupOccupation("E2E_SETUP_E060_B", {});
  const ctx = await prepare(t, ["E060", firstSetup, secondSetup],
    ["E060", "E2E_SETUP_E060_A", "E2E_SETUP_E060_B"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E060");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = await advanceUntil(api, played.view, v => v.legal.includes("lessons") && !v.decision);
  view = await playOccupation(api, page, ctx, "E2E_SETUP_E060_A");
  view = await advanceUntil(api, view, v =>
    v.public.round >= 2 && v.legal.includes("lessons") && !v.decision);
  await reload();
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("E2E_SETUP_E060_B");
  const controls = await page.locator("#fields input, #fields select, #fields checkbox").count();
  assert.ok(controls > 1, "a payment option for the occupation cost is offered");
  await page.locator("#occupationTender").selectOption("wood");
  const before = view.public.players[0].supply;
  const paid = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(paid.ok, true, paid.text);
  const after = paid.view.public.players[0].supply;
  assert.equal(after.wood, before.wood - 1);
  assert.equal(after.food, before.food);
  assert.deepEqual(errors, []);
});

test("E060: Working Gloves pays a two-food Extra Lessons fee with one building resource", {
  timeout: 150000,
}, async t => {
  const woodSetup = setupOccupation("E2E_SETUP_E060_WOOD", {wood: 2});
  const freeSetup = setupOccupation("E2E_SETUP_E060_FREE", {});
  const ctx = await prepare(t, ["E060", woodSetup, freeSetup],
    ["E060", "E2E_SETUP_E060_WOOD", "E2E_SETUP_E060_FREE"], 3);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view,
    v => v.legal.includes("lessons") && !v.decision);
  view = await playOccupation(api, page, ctx, "E2E_SETUP_E060_WOOD");
  view = await advanceUntil(api, view,
    v => v.legal.includes("meeting_place") && !v.decision);
  view = await playMinor(api, page, ctx, "E060");
  view = await advanceUntil(api, view,
    v => v.legal.includes("extra_lessons") && !v.decision);
  await reload();
  await ctx.openSpace("extra_lessons");
  await page.locator("#occupation").selectOption("E2E_SETUP_E060_FREE");
  await page.locator("#occupationTender").selectOption("wood");
  const before = view.public.players[0].supply;
  const paid = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(paid.ok, true, paid.text);
  const after = paid.view.public.players[0].supply;
  assert.equal(after.wood, before.wood - 1, "one wood covers the two-food fee");
  assert.equal(after.food, before.food, "no food is paid");
  assert.ok(paid.view.public.players[0].played_cards.includes("E2E_SETUP_E060_FREE"));
  assert.deepEqual(errors, []);
});

const SAFE_SPACES = [
  "clay_pit", "reed_bank", "forest", "copse", "grove", "hollow",
  "resource_market", "western_quarry", "eastern_quarry", "traveling_players",
];

async function driveWithoutFoodGain(api, view, done, maxSteps = 120) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) throw new Error("unexpected harvest before the occupation fee check");
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type}`);
    if (done(current)) return current;
    const space = SAFE_SPACES.find(id => current.legal.includes(id));
    assert.ok(space, `no resource action at round ${current.public.round}`);
    current = await api("/api/play", {space, detail: "None"});
  }
  throw new Error("did not reach the next occupation turn within the step budget");
}

test("E060: an occupation fee with no food and no selected substitution is rejected", {
  timeout: 150000,
}, async t => {
  const firstSetup = setupOccupation("E2E_SETUP_E060_SHORT_A", {});
  const secondSetup = setupOccupation("E2E_SETUP_E060_SHORT_B", {});
  const thirdSetup = setupOccupation("E2E_SETUP_E060_SHORT_C", {});
  const ctx = await prepare(t, ["E060", firstSetup, secondSetup, thirdSetup],
    ["E060", "E2E_SETUP_E060_SHORT_A", "E2E_SETUP_E060_SHORT_B",
      "E2E_SETUP_E060_SHORT_C"], 3);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view,
    v => v.legal.includes("meeting_place") && !v.decision);
  view = await playMinor(api, page, ctx, "E060");
  view = await driveWithoutFoodGain(api, view,
    v => v.legal.includes("extra_lessons") && !v.decision);

  await reload();
  await ctx.openSpace("extra_lessons");
  await page.locator("#occupation").selectOption("E2E_SETUP_E060_SHORT_A");
  await page.locator("#occupationTender").selectOption("food");
  const firstBefore = view.public.players[0].supply;
  const firstPaid = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(firstPaid.ok, true, firstPaid.text);
  const firstAfter = firstPaid.view.public.players[0].supply;
  assert.equal(firstAfter.food, firstBefore.food - 2, "Extra Lessons charges two food");

  view = await driveWithoutFoodGain(api, firstPaid.view,
    v => v.public.round <= 3 && v.legal.includes("lessons") && !v.decision);
  const lessonBefore = view.public.players[0].supply;
  assert.ok(lessonBefore.food >= 1, "a first occupation is affordable");
  await reload();
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("E2E_SETUP_E060_SHORT_C");
  await page.locator("#occupationTender").selectOption("food");
  const lessonPaid = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(lessonPaid.ok, true, lessonPaid.text);
  assert.equal(lessonPaid.view.public.players[0].supply.food, lessonBefore.food - 1,
    "Lessons charges one food once an occupation is already played");

  view = await driveWithoutFoodGain(api, lessonPaid.view,
    v => v.legal.includes("extra_lessons") && !v.decision);
  const before = view.public.players[0].supply;
  assert.ok(before.food < 2, "only part of the next two-food fee is affordable");
  await reload();
  await ctx.openSpace("extra_lessons");
  await page.locator("#occupation").selectOption("E2E_SETUP_E060_SHORT_B");
  await page.locator("#occupationTender").selectOption("food");
  const denied = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(denied.ok, false, "the server rejects an underpaid occupation fee");
  await reload();
  const after = await page.evaluate(() => state.public.players[0].supply);
  assert.deepEqual(after, before);
  assert.deepEqual(errors, []);
});
