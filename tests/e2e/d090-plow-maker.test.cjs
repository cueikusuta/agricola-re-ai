"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, isField, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D090: Plow Maker offers an optional 1-food extra plow after using Farmland", {
  timeout: 300000,
  todo: "農地使用後の任意追加耕作（食料1）が選択肢として表示されず、decision null のまま自動適用される",
}, async t => {
  const setup = richSetup("E2E_SETUP_D090");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D090", "E2E_SETUP_D090"],
    definitions: {E2E_SETUP_D090: setup},
  });
  const {api, page, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "farmland"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D090");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.round >= 2 && v.hand.includes("D090") && !v.decision && !v.harvest,
    choose, 600);
  view = await playOccupation(ctx, "D090");
  assert.ok(view.public.players[0].played_cards.includes("D090"));
  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0] && !v.decision && !v.harvest,
    choose, 600);
  const before = view.public.players[0];
  const fieldsBefore = before.farm.filter(isField).length;
  const cell = view.detail_hints.farmland.plow_cells[0];
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.equal(view.decision?.type, "farmland_plow",
    "the optional 1-food extra plow must be offered as a decision");
  assert.equal(view.decision.source_card, "D090");
  await page.reload();
  await page.waitForFunction(() => state?.decision?.type === "farmland_plow" && !busy);
  const site = view.decision.valid_sites[0];
  const accept = page.locator("#actions").getByRole("button", {name: `マス${site}に畑`, exact: true});
  assert.equal(await accept.isVisible(), true, "a field site button is offered");
  const resolved = await ctx.uiPost("/api/decision", () => accept.click());
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view.public.players[0];
  assert.equal(after.farm.filter(isField).length, fieldsBefore + 2,
    "the ordinary Farmland plow and D090's extra plow both land");
  assert.equal(before.supply.food - after.supply.food, 1, "the extra plow costs 1 food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D090"));
    assert.equal(loaded.public.players[0].farm.filter(isField).length, fieldsBefore + 2);
  });
  assert.deepEqual(errors, []);
});
