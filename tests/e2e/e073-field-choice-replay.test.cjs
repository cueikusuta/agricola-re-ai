"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {FEED, playMinor, playOccupation, richOccupation, start} =
  require("./support/verify-batch24.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E073", SETUP = "E2E_SETUP_E073_TRUE";
const owner = v => v.public.players[0];
const field = (p, i) => p.farm[i].tile?.Field;
const grains = p => p.farm.map((c, i) => [i, c.tile?.Field])
  .filter(([, f]) => f?.crop === "grain" && f.remaining > 0);
const quiet = ["day_laborer", "fishing", "reed_bank", "forest", "clay_pit", "grain_seeds", "copse", "grove", "hollow"];

async function reject(ctx, endpoint, payload) {
  const read = async () => (await ctx.page.request.get(new URL("/api/state", BASE).href)).json();
  const before = await read();
  const response = await ctx.page.request.post(new URL(endpoint, BASE).href, {data: payload});
  assert.equal(response.ok(), false, "invalid field decision must reject");
  assert.deepEqual(await read(), before, "invalid field decision is atomic");
}

async function clickPost(ctx, endpoint, click) {
  const [sent, result] = await Promise.all([
    ctx.page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === endpoint),
    ctx.uiPost(endpoint, click),
  ]);
  assert.equal(result.ok, true, result.text);
  return {view: result.view, payload: sent.postDataJSON()};
}

async function settleDefault(ctx, v) {
  for (let i = 0; i < 10 && (v.harvest || v.decision); i++) {
    if (v.decision) {
      assert.equal(v.decision.type, "cube_cutter");
      v = await ctx.api("/api/decision", {
        cube_cutter: true, decision_id: v.decision.decision_id, confirmed: false,
      });
    } else {
      const stage = typeof v.harvest.decision_id === "number"
        ? {cube_cutter: true, decision_id: v.harvest.decision_id} : {};
      v = await ctx.api("/api/harvest", v.harvest.phase === "feeding"
        ? {...stage, feeding: FEED} : {...stage, breeding: {births: []}});
    }
  }
  assert.equal(v.decision, null);
  assert.equal(v.harvest, null);
  return v;
}

async function reachHarvest(ctx, cards) {
  let v = ctx.view;
  for (let i = 0; i < 200 && !v.public.finished; i++) {
    const p = owner(v);
    if (v.harvest || v.decision) {
      if (v.harvest?.phase === "feeding" &&
          cards.every(card => p.played_cards.includes(card)) &&
          grains(p).filter(([, f]) => f.remaining >= 2).length >= 2 &&
          (v.harvest.e073_fields ?? []).length >= 2) return v;
      v = await settleDefault(ctx, v);
      continue;
    }
    const occ = [SETUP, ...cards.filter(id => id !== CARD)]
      .find(id => v.hand.includes(id) && !p.played_cards.includes(id));
    if (occ && v.legal.includes("lessons")) {
      v = await playOccupation(ctx, occ);
      continue;
    }
    if (v.hand.includes(CARD) && p.supply.wood >= 1) {
      const minorSpace = ["meeting_place", "major_improvement"].find(id => v.legal.includes(id));
      if (minorSpace) {
        v = await playMinor(ctx, CARD, minorSpace);
        continue;
      }
    }
    const fields = p.farm.map((c, id) => [id, c.tile?.Field]).filter(([, f]) => !!f);
    if (fields.length < 2 && v.legal.includes("farmland")) {
      const cell = p.farm.findIndex(c => c.tile === "Empty" && !c.stable);
      v = await ctx.api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
      continue;
    }
    const empty = fields.filter(([, f]) => !f.crop || f.remaining === 0);
    // Sow before the last human person so the saved public snapshot already
    // includes the actual crops when the harvest is staged.
    if (empty.length && p.supply.grain >= empty.length &&
        v.public.workers_placed[0] + 1 < v.public.work_quota[0] &&
        v.legal.includes("grain_utilization")) {
      v = await ctx.api("/api/play", {space: "grain_utilization", detail: {
        Sow: {plantings: empty.map(([cell]) => ({cell, crop: "grain", extra: false})), bake: 0},
      }});
      continue;
    }
    const measurement = ["day_laborer", "fishing", "reed_bank", "clay_pit"];
    const ready = cards.every(card => p.played_cards.includes(card)) && grains(p).length >= 2;
    const space = (ready ? measurement : quiet).find(s => v.legal.includes(s));
    assert.ok(space, "legal quiet work remains");
    v = await ctx.api("/api/play", {space, detail: "None"});
  }
  throw new Error("genuine E073 harvest with two planted grain fields not reached");
}

for (const [compound, accept] of [[false, true], [false, false], [true, true]]) {
  test("E073: " + (compound ? "C098 + E112 frozen choices" : accept ? "ordinary chosen full harvest" : "ordinary decline") +
    " and actual Web replay", {timeout: 360000}, async t => {
    const cards = compound ? [CARD, "C098", "E112"] : [CARD];
    const ctx = await start(t, {
      players: 2, cardIds: [...cards, SETUP],
      definitions: {[SETUP]: richOccupation(SETUP, [], {food: 30, grain: 12})},
    });
    let v = await reachHarvest(ctx, cards);
    const p = owner(v);
    const planted = grains(p).filter(([, f]) => f.remaining >= 2);
    const [[a, first], [b, second]] = planted;
    assert.ok(v.harvest.e073_fields.includes(a) && v.harvest.e073_fields.includes(b));
    const round = v.public.round;
    assert.ok(p.supply.food >= 5, "feeding will not consume the grain being measured");
    await ctx.reload();
    // Full harvest and E112 retention must not be accepted on the same tile.
    if (compound) {
      assert.ok(v.harvest.e112_fields.includes(a) && v.harvest.e112_fields.includes(b));
      await reject(ctx, "/api/harvest", {feeding: {...FEED, e073_full_harvest_field: a, e112_leave_crop_fields: [a]}});
    }
    await reject(ctx, "/api/harvest", {feeding: {...FEED, e073_full_harvest_field: 99}});
    await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    assert.equal(await ctx.page.locator("#e073Field").inputValue(), "");
    if (accept) await ctx.page.locator("#e073Field").selectOption(String(a));
    if (compound) {
      assert.equal(await ctx.page.locator("#e112_" + a).isDisabled(), true);
      await ctx.page.locator("#e112_" + b).check();
    }
    const firstPost = await clickPost(ctx, "/api/harvest", () => ctx.page.locator("#confirm").click());
    assert.equal(firstPost.payload.feeding.e073_full_harvest_field, accept ? a : undefined);
    if (compound) assert.deepEqual(firstPost.payload.feeding.e112_leave_crop_fields, [b]);
    v = firstPost.view;
    if (compound) {
      assert.equal(v.decision?.type, "cube_cutter", "C098 still asks after the true E073 field plan");
      assert.equal(v.decision.source_card, "C098");
      assert.equal(v.decision.e112_fields, undefined, "frozen field choices cannot be reopened");
      const id = v.decision.decision_id;
      await reject(ctx, "/api/decision", {cube_cutter: true, decision_id: id, confirmed: true,
        e073_full_harvest_field: b});
      await reject(ctx, "/api/decision", {cube_cutter: true, decision_id: id, confirmed: true,
        e112_leave_crop_fields: [a]});
      v = (await clickPost(ctx, "/api/decision", () => ctx.page.locator("#acceptCubeCutter").click())).view;
    }
    assert.equal(v.harvest?.phase, "breeding");
    const staged = v.harvest.preview.players[0];
    assert.equal(field(staged, a).remaining, accept ? 0 : first.remaining - 1);
    assert.equal(field(staged, b).remaining, compound ? second.remaining : second.remaining - 1);
    assert.equal(staged.supply.grain, p.supply.grain + (accept ? first.remaining : 1) + 1);
    if (compound) {
      assert.equal(staged.bonus_points ?? 0, (p.bonus_points ?? 0) + 1);
      assert.equal(staged.supply.wood, p.supply.wood - 1);
    }
    await ctx.reload();
    await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    v = (await clickPost(ctx, "/api/harvest", () => ctx.page.locator("#confirm").click())).view;
    assert.equal(v.public.round, round + 1);
    assert.equal(field(owner(v), a).remaining, accept ? 0 : first.remaining - 1);
    assert.equal(field(owner(v), b).remaining, compound ? second.remaining : second.remaining - 1);
    assert.equal(owner(v).supply.grain, staged.supply.grain);
    if (compound) {
      assert.equal(owner(v).bonus_points ?? 0, (p.bonus_points ?? 0) + 1);
      assert.equal(owner(v).supply.wood, staged.supply.wood);
    }
    const saved = (await ctx.api("/api/save", {})).save_text;
    assert.deepEqual((await loadSaveText(ctx, saved)).public, v.public);
    assert.equal((await ctx.api("/api/save", {})).save_text, saved);
    assert.deepEqual(ctx.errors, []);
  });
}
