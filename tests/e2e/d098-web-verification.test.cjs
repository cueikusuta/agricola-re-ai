"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

// Native board accumulation subset of D098's implemented behavior. The
// spec's unresolved extra-space resource scope is not certified here.
const goodsOf = {
  forest:"wood", copse:"wood", grove:"wood", clay_pit:"clay", hollow:"clay",
  reed_bank:"reed", western_quarry:"stone", eastern_quarry:"stone",
};
const goods = ["wood", "clay", "reed", "stone"];
const resources = p => Object.fromEntries(goods.map(g => [g,p.supply[g]]));
const totals = pub => {
  const result = Object.fromEntries(goods.map(g => [g,0]));
  for (const [space,n] of Object.entries(pub.accumulations ?? {})) {
    if (goodsOf[space]) result[goodsOf[space]] += n;
  }
  return result;
};
const quiet = v => {
  const s = ["day_laborer", "grain_seeds", "meeting_place", "fishing", "reed_bank", "clay_pit", "forest"]
    .find(id => v.legal.includes(id));
  return s ? [s, "None"] : null;
};

test("D098: normal board through R13 (no transfer) and final R14 actual building-resource receipt; non-building piles remain; canonical replay", {
  timeout: 480000,
}, async t => {
  const setup = "E2E_SETUP_D098";
  const ctx = await start(t, {players: 2, cardIds: ["D098", setup],
    definitions: {[setup]: setupOccupation(setup, {food: 30})}});
  let view = await driveUntil(ctx.api, ctx.view, v => v.legal.includes("lessons") &&
    v.public.workers_placed[0] === 0, quiet);
  view = await playOccupation(ctx, setup);
  view = await driveUntil(ctx.api, view, v => v.legal.includes("lessons") &&
    v.public.workers_placed[0] === 0, quiet);
  const stock = resources(view.public.players[0]);
  view = await playOccupation(ctx, "D098");
  assert.ok(view.public.players[0].played_cards.includes("D098"));
  assert.deepEqual(resources(view.public.players[0]), stock, "no immediate payout");
  let prior = false;
  let final = false;
  for (let step = 0; step < 400 && !view.public.finished; step++) {
    assert.equal(view.decision, null);
    if (!view.harvest) {
      const action = quiet(view);
      assert.ok(action);
      view = await ctx.api("/api/play", {space: action[0], detail: action[1]});
      continue;
    }
    const round = view.public.round;
    // Current field-only feeding preview omits D098's final transfer. Use
    // these actual last-work board piles as the input to the committed
    // settlement check; this test does not claim the preview is correct.
    const before = view.harvest.preview;
    const expected = totals(before);
    const ownerBefore = resources(before.players[0]);
    const otherBefore = resources(before.players[1]);
    const retained = Object.fromEntries(Object.entries(before.accumulations ?? {})
      .filter(([space]) => !goodsOf[space]));
    view = await finishHarvest(ctx.api, view);
    if (round === 13) {
      assert.ok(Object.values(expected).some(n => n > 0));
      assert.deepEqual(resources(view.public.players[0]), ownerBefore, "R13 no building-material transfer");
      prior = true;
    }
    if (round === 14) {
      assert.equal(view.public.finished, true);
      assert.ok(Object.values(expected).some(n => n > 0), "real board has material to collect");
      assert.deepEqual(resources(view.public.players[0]),
        Object.fromEntries(goods.map(g => [g,ownerBefore[g] + expected[g]])));
      assert.deepEqual(resources(view.public.players[1]), otherBefore);
      for (const space of Object.keys(goodsOf)) {
        assert.equal(view.public.accumulations?.[space] ?? 0, 0, space + " cleared");
      }
      assert.deepEqual(Object.fromEntries(Object.entries(view.public.accumulations ?? {})
        .filter(([space]) => !goodsOf[space])), retained, "food piles remain");
      assert.deepEqual(view.public.animal_accumulations, before.animal_accumulations,
        "animal accumulations remain");
      final = true;
    }
  }
  assert.equal(prior, true);
  assert.equal(final, true);
  const saved = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.ok(saved.game.log.integrity_hash);
  await saveReload(ctx, v => assert.deepEqual(v.public, view.public));
  assert.equal(JSON.parse((await ctx.api("/api/save", {})).save_text).game.log.integrity_hash,
    saved.game.log.integrity_hash);
  assert.deepEqual(ctx.errors, []);
});
