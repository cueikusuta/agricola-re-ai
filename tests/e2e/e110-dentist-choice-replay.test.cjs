"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {FEED, playOccupation, richOccupation, start} = require("./support/verify-batch25.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E110", SETUP = "E2E_SETUP_E110_TRUE";
const owner = v => (v.public ?? v).players[0];
const reserve = v => (v.public ?? v).card_accumulations?.["0"]?.E110?.wood ?? 0;

async function clickPost(ctx, endpoint, click) {
  const [sent, result] = await Promise.all([
    ctx.page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === endpoint),
    ctx.uiPost(endpoint, click),
  ]);
  assert.equal(result.ok, true, result.text);
  return {view: result.view, payload: sent.postDataJSON()};
}
async function reject(ctx, endpoint, data) {
  const url = p => new URL(p, BASE).href;
  const read = async () => (await ctx.page.request.get(url("/api/state"))).json();
  const before = await read();
  const response = await ctx.page.request.post(url(endpoint), {data});
  assert.equal(response.ok(), false);
  assert.deepEqual(await read(), before);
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
  assert.equal(v.harvest, null);
  assert.equal(v.decision, null);
  return v;
}
async function reachHarvest(ctx, v, cards) {
  for (let i = 0; i < 250 && !v.public.finished; i++) {
    if (v.harvest || v.decision) {
      if (v.harvest?.phase === "feeding" && cards.every(id =>
        owner(v.harvest.preview).played_cards.includes(id))) return v;
      v = await settleDefault(ctx, v);
      continue;
    }
    const occ = [SETUP, ...cards].find(id => v.hand.includes(id) && !owner(v).played_cards.includes(id));
    if (occ && v.legal.includes("lessons")) {
      v = await playOccupation(ctx, occ);
      continue;
    }
    const space = ["day_laborer", "fishing", "reed_bank", "clay_pit", "grain_seeds", "traveling_players"]
      .find(id => v.legal.includes(id));
    assert.ok(space, "a legal non-wood work remains");
    v = await ctx.api("/api/play", {space, detail: "None"});
  }
  throw Error("E110 did not reach genuine harvest");
}

async function submit(ctx, v, accept, compound, noWood) {
  const before = v.harvest.preview;
  const p = owner(before);
  const prior = reserve(before);
  const owed = v.feeding_hints.owed_food;
  assert.ok(p.supply.food >= owed + Number(compound));
  assert.equal(v.harvest.e110_deposit_available ?? false, !noWood);
  if (noWood) {
    assert.equal(p.supply.wood, 0);
    await reject(ctx, "/api/harvest", {feeding: {...FEED, e110_deposit_wood: true}});
  } else {
    assert.ok(p.supply.wood >= 1 + Number(compound));
    await reject(ctx, "/api/harvest", {feeding: {...FEED, e110_deposit_wood: 2}});
  }
  await ctx.reload();
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  if (noWood) {
    assert.equal(await ctx.page.locator("#e110Deposit").count(), 0);
  } else {
    assert.equal(await ctx.page.locator("#e110Deposit").isChecked(), false);
    if (accept) await ctx.page.locator("#e110Deposit").check();
  }
  const submitted = await clickPost(ctx, "/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(submitted.payload.feeding.e110_deposit_wood, accept ? true : undefined);
  v = submitted.view;
  if (compound) {
    assert.equal(v.decision?.source_card, "C098");
    await reject(ctx, "/api/decision", {
      cube_cutter: true, decision_id: v.decision.decision_id,
      confirmed: true, e110_deposit_wood: !accept,
    });
    v = (await clickPost(ctx, "/api/decision", () => ctx.page.locator("#acceptCubeCutter").click())).view;
  }
  assert.equal(v.harvest?.phase, "breeding");
  const after = v.harvest.preview;
  assert.equal(reserve(after), prior + Number(accept));
  assert.equal(owner(after).supply.wood, p.supply.wood - Number(accept) - Number(compound));
  assert.equal(owner(after).supply.food, p.supply.food - owed + reserve(after) - Number(compound));
  if (compound) assert.equal(owner(after).bonus_points ?? 0, (p.bonus_points ?? 0) + 1);
  await ctx.reload();
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  v = (await clickPost(ctx, "/api/harvest", () => ctx.page.locator("#confirm").click())).view;
  assert.equal(reserve(v), reserve(after));
  assert.equal(owner(v).supply.wood, owner(after).supply.wood);
  assert.equal(owner(v).supply.food, owner(after).supply.food);
  const saved = (await ctx.api("/api/save", {})).save_text;
  assert.deepEqual((await loadSaveText(ctx, saved)).public, v.public);
  assert.equal((await ctx.api("/api/save", {})).save_text, saved);
  return v;
}

for (const scenario of ["cumulative", "no wood", "C098 frozen"]) {
  test("E110: actual " + scenario + " harvest and canonical replay", {timeout: 360000}, async t => {
    const noWood = scenario === "no wood", compound = scenario === "C098 frozen";
    const cards = compound ? [CARD, "C098"] : [CARD];
    const ctx = await start(t, {
      players: 2, cardIds: [...cards, SETUP],
      definitions: {[SETUP]: richOccupation(SETUP, [], {food: 30, wood: noWood ? 0 : 10})},
    });
    let v = await reachHarvest(ctx, ctx.view, [SETUP, ...cards]);
    v = await submit(ctx, v, !noWood, compound, noWood);
    assert.equal(reserve(v), noWood ? 0 : 1);
    if (scenario === "cumulative") {
      v = await reachHarvest(ctx, v, cards);
      v = await submit(ctx, v, false, false, false);
      assert.equal(reserve(v), 1);
      v = await reachHarvest(ctx, v, cards);
      v = await submit(ctx, v, true, false, false);
      assert.equal(reserve(v), 2);
    }
    assert.deepEqual(ctx.errors, []);
  });
}
