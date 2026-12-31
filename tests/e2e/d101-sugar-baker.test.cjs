"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

const owner = v => v.public.players[0];
const ready = (v, s) => v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
  v.legal.includes(s) && !v.harvest && !v.decision;
const marker = v => v.public.space_extra_goods?.grain_utilization?.food ?? 0;
const quiet = v => {
  const s = ["forest", "clay_pit", "reed_bank", "day_laborer", "fishing", "grain_seeds"]
    .find(id => v.legal.includes(id));
  return s ? [s, "None"] : null;
};

test("D101: real Web sow, accept one food for one point, next visitor collects food, decline leaves no new marker and replay", {
  timeout: 360000,
}, async t => {
  const setup = "E2E_SETUP_D101";
  const ctx = await start(t, {players: 2, cardIds: ["D101", setup],
    definitions: {[setup]: setupOccupation(setup, {food: 30, grain: 3})}});
  let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), quiet);
  view = await playOccupation(ctx, setup);
  view = await driveUntil(ctx.api, view, v => ready(v, "lessons"), quiet);
  view = await playOccupation(ctx, "D101");
  assert.ok(owner(view).played_cards.includes("D101"));
  assert.equal((owner(view).bonus_points ?? 0), 0);
  assert.equal(marker(view), 0);

  const cells = [];
  for (let i = 0; i < 2; i++) {
    view = await driveUntil(ctx.api, view, v => ready(v, "farmland") &&
      (v.detail_hints?.farmland?.plow_cells ?? []).length > 0, quiet);
    const cell = view.detail_hints.farmland.plow_cells[0];
    const points = (owner(view).bonus_points ?? 0);
    await ctx.reload();
    await ctx.openSpace("farmland");
    await ctx.page.locator("#cell").fill(String(cell));
    const plowed = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(plowed.ok, true, plowed.text);
    view = plowed.view;
    assert.equal(view.decision, null, "D101 never fires on Farmland");
    assert.equal((owner(view).bonus_points ?? 0), points);
    assert.equal(marker(view), 0);
    cells.push(cell);
  }

  // Own Meeting Place first locks the next round's starting player. Take
  // Grain Utilization with the second worker only if the CPU left it open,
  // and avoid harvest rounds for the explicit post-worker payment test.
  for (let attempt = 0; attempt < 14; attempt++) {
    view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place") &&
      v.legal.includes("grain_utilization") && ![4,7,9,11,13,14].includes(v.public.round), quiet);
    view = await ctx.api("/api/play", {space: "meeting_place", detail: "None"});
    if (!view.harvest && !view.decision && view.public.active_player === 0 &&
      view.legal.includes("grain_utilization")) break;
  }
  assert.equal(view.public.workers_placed[0], 1);
  assert.ok(view.legal.includes("grain_utilization"));
  assert.equal(view.public.start_player, 0);
  const firstRound = view.public.round;
  const pre = {...owner(view).supply};
  const beforePoints = (owner(view).bonus_points ?? 0);

  async function sow(cell) {
    await ctx.reload();
    await ctx.openSpace("grain_utilization");
    await ctx.page.locator("#plants").fill(cell + ":小麦");
    const sown = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(sown.ok, true, sown.text);
    assert.equal(sown.view.decision?.type, "after_worker_optional");
    assert.equal(sown.view.decision?.source_card, "D101");
    const offer = sown.view.decision;
    assert.equal(offer.action, "space_return_or_place_exchange");
    assert.equal(offer.cost_good, "food");
    assert.equal(offer.cost_amount, 1);
    assert.equal(offer.gain_bonus_points, 1);
    const restored = await saveReload(ctx, loaded => assert.deepEqual(loaded.decision, offer));
    assert.match(await ctx.page.locator("#notice").textContent(), /ボーナス1点/);
    return restored;
  }
  view = await sow(cells[0]);
  const accepted = await ctx.uiPost("/api/decision", () =>
    ctx.page.locator("#afterWorkerOptionalAccept").click());
  assert.equal(accepted.ok, true, accepted.text);
  view = accepted.view;
  assert.equal(owner(view).supply.food, pre.food - 1);
  assert.equal((owner(view).bonus_points ?? 0), beforePoints + 1);
  assert.equal(marker(view), 1, "the paid food remains on Grain Utilization");
  assert.equal(owner(view).farm[cells[0]].tile.Field.crop, "grain");
  if (view.harvest) view = await finishHarvest(ctx.api, view);
  view = await driveUntil(ctx.api, view, v => ready(v, "grain_utilization") &&
    v.public.round === firstRound + 1, quiet);
  assert.equal(view.public.round, firstRound + 1);
  assert.equal(marker(view), 1, "no other visitor has consumed the marker");

  // Save between placements and prove the actual next visitor still gets
  // the paid food. The next visitor can legally be the same owner.
  const prevSave = JSON.parse((await ctx.api("/api/save", {})).save_text);
  view = await saveReload(ctx, restored => {
    assert.equal(marker(restored), 1);
    assert.equal((owner(restored).bonus_points ?? 0), beforePoints + 1);
  });
  assert.equal(JSON.parse((await ctx.api("/api/save", {})).save_text).game.log.integrity_hash,
    prevSave.game.log.integrity_hash);
  const nextFood = owner(view).supply.food;
  view = await sow(cells[1]);
  const declined = await ctx.uiPost("/api/decision", () =>
    ctx.page.locator("#afterWorkerOptionalDecline").click());
  assert.equal(declined.ok, true, declined.text);
  view = declined.view;
  assert.equal(owner(view).supply.food, nextFood + 1, "next use collects exactly the old paid food");
  assert.equal((owner(view).bonus_points ?? 0), beforePoints + 1, "decline buys no extra point");
  assert.equal(marker(view), 0, "old marker consumed, decline places none");
  await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public));
  assert.deepEqual(ctx.errors, []);
});
