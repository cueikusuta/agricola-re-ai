"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, finishTurnsUntilHarvest, playMinor, playOccupation, saveReload,
  setupOccupation, start,
} = require("./support/verify-batch14.cjs");

const SAFE = ["fishing", "day_laborer", "reed_bank", "clay_pit", "hollow", "copse", "grove",
  "forest", "traveling_players"];

function safePick(view) {
  const space = SAFE.find(id => view.legal.includes(id));
  if (space) return [space, "None"];
  if (view.legal.includes("resource_market")) return ["resource_market", "None"];
  return null;
}

test("C029: Beer Table pays 1 grain for 2 points and gives every other player 1 food", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C029", {food: 20, wood: 6});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C029", "E2E_SETUP_C029"],
    definitions: {E2E_SETUP_C029: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C029");
  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place") && v.public.players[0].supply.grain === 0,
    safePick, 600);
  view = await playMinor(ctx, "C029");
  assert.ok(view.public.players[0].played_cards.includes("C029"), "C029 requires no grain at play time");

  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] + 1 < v.public.work_quota[0] &&
      v.legal.includes("grain_seeds"), safePick, 600);
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.ok(view.public.players[0].supply.grain >= 1, "grain is in stock before the harvest");

  view = await finishTurnsUntilHarvest(ctx, view, 900,
    v => v.harvest || v.decision?.source_card === "C029");
  assert.equal(view.decision?.source_card, "C029",
    "the Web offers the Beer Table's 1 grain for 2 points exchange");
  const otherFood = view.public.players[1].supply.food;
  await ctx.reload();
  const accepted = await ctx.uiPost("/api/decision", () => page.locator("#acceptCubeCutter").click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.equal(accepted.view.decision ?? null, null, "the Beer Table decision resolves");
  const preview = accepted.view.harvest?.preview?.players;
  assert.ok(preview, "the harvest continues to feeding after the decision");
  assert.equal(preview[0].bonus_points ?? 0, 2, "the owner gains 2 bonus points");
  assert.equal(preview[0].supply.grain, 0, "the owner pays 1 grain");
  assert.equal(preview[1].supply.food, otherFood + 1, "the other player gains 1 food");

  await ctx.reload();
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const fed = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  assert.equal(fed.ok, true, fed.text);
  const finished = await finishHarvest(api, fed.view);
  assert.equal(finished.harvest ?? null, null, "the harvest finishes");
  assert.equal(finished.public.players[0].bonus_points ?? 0, 2);
  const loaded = await saveReload(ctx);
  assert.equal(loaded.public.players[0].bonus_points ?? 0, 2,
    "save and reload keep the bonus points");
  assert.deepEqual(errors, []);
});
