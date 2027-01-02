"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, FEED, finishHarvest, loadSaveText, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {state} = require("./support/web-card-batch.cjs");

// Exact registry definition from band_e.rs, only used if normal pool holds E146.
// All hands are dealt at game creation; no live game state is injected.
const E146 = {id: "E146", kind: "occupation", cost: [], points: 0,
  effects: ["AfterImprovementGainPrintedCost"]};
const setupId = "E2E_SETUP_E146";
const owner = v => v.public.players[0];
const harvestRounds = [4, 7, 9, 11, 13, 14];
const stock = (v, g) => owner(v).supply[g] ?? 0;
const legalOwner = (v, s) => v.public.active_player === 0 && !v.decision && !v.harvest && v.legal.includes(s);
const lastWorker = v => v.public.workers_placed.every((n, i) => n + Number(i === 0) === v.public.work_quota[i]);

async function snapshot(ctx) {
  return (await ctx.api("/api/save", {})).save_text;
}
async function replay(ctx, expected) {
  const text = await snapshot(ctx);
  assert.ok(JSON.parse(text).game.log.integrity_hash);
  const restored = await loadSaveText(ctx, text);
  assert.deepEqual(restored.public, expected.public);
  assert.deepEqual(restored.decision, expected.decision);
  assert.equal(await snapshot(ctx), text);
  return restored;
}
function quiet(v) {
  const space = ["forest", "clay_pit", "reed_bank", "day_laborer", "fishing", "grain_seeds"]
    .find(s => v.legal.includes(s));
  return space;
}
async function reach(ctx, view, final, ui) {
  for (let step = 0; step < 100; step++) {
    if (view.harvest) { view = await finishHarvest(ctx.api, view); continue; }
    if (view.decision || view.public.finished) return null;
    if (legalOwner(view, "lessons")) {
      const id = [setupId, "E146"].find(id => view.hand.includes(id));
      if (id) {
        view = ui ? await playOccupation(ctx, id) :
          await ctx.api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: id}}});
        continue;
      }
    }
    if (owner(view).played_cards.includes("E146") && owner(view).played_cards.includes(setupId)) {
      if (!final && view.public.workers_placed[0] === 0 && legalOwner(view, "major_improvement") &&
          view.public.improvement_market.includes("fireplace2") && stock(view, "clay") >= 2) return view;
      if (final && view.public.round < 14 && harvestRounds.includes(view.public.round) && lastWorker(view) &&
          legalOwner(view, "meeting_place") && view.hand.includes("B010") &&
          stock(view, "wood") >= 3 && stock(view, "food") >= 3) return view;
    }
    const s = quiet(view);
    if (!s) return null;
    view = await ctx.api("/api/play", {space: s, detail: "None"});
  }
  return null;
}
async function prepare(t, final) {
  const ctx = await start(t, {players: 2, cardIds: ["E146", "B010", setupId],
    definitions: {E146, [setupId]: setupOccupation(setupId, {wood: 10, clay: 10, food: 30})}});
  // Probe actual deterministic deals, then repeat exactly that history with
  // both occupations played through the visible UI. No board edits.
  const original = ctx.deal.card_set;
  for (let seed = 1; seed <= 24; seed++) {
    let view = await ctx.api("/api/new", {players: 2, seed, budget: 1, card_set: original});
    let cardSet = original;
    if (!["E146", "B010", setupId].every(id => view.hand.includes(id))) {
      const before = [...view.hand];
      const replace = new Map();
      for (const id of ["E146", setupId, "B010"].filter(id => !before.includes(id))) {
        const kind = id === "B010" ? "minor_improvement" : "occupation";
        const slot = before.find(x => x.startsWith("E2E_" + kind + "_") && !replace.has(x));
        assert.ok(slot);
        replace.set(slot, id); replace.set(id, slot);
      }
      const defs = original.definitions;
      cardSet = {definitions: defs.map(d => replace.has(d.id) ?
        defs.find(x => x.id === replace.get(d.id)) : d)};
      view = await ctx.api("/api/new", {players: 2, seed, budget: 1, card_set: cardSet});
      assert.ok(["E146", "B010", setupId].every(id => view.hand.includes(id)));
    }
    if (await reach(ctx, view, final, false)) {
      const initial = await ctx.api("/api/new", {players: 2, seed, budget: 1, card_set: cardSet});
      const ready = await reach(ctx, initial, final, true);
      assert.ok(ready, "same legal game must reach the purchase through actual Lessons UI");
      t.diagnostic("E146 seed=" + seed + ", round=" + ready.public.round + ", final=" + final);
      return {ctx, view: ready};
    }
  }
  assert.fail("no legal controlled deal reached the required E146 window");
}
async function assertInvalid(ctx, decision, before) {
  for (const invalid of [
    {decision_id: decision.decision_id + 1, e146_accept: true},
    {decision_id: decision.decision_id, e146_accept: "yes"},
    {decision_id: decision.decision_id, e146_accept: true, gains: [["clay", 99]]},
  ]) {
    const rejected = await ctx.page.request.post(new URL("/api/decision", BASE).href, {data: invalid});
    assert.equal(rejected.ok(), false);
    const v = await state(ctx.page);
    assert.deepEqual(v.public, before.public);
    assert.deepEqual(v.decision, decision);
  }
}
async function answer(ctx, d, accept) {
  await ctx.reload();
  const [request, response] = await Promise.all([
    ctx.page.waitForRequest(r => new URL(r.url()).pathname === "/api/decision" && r.method() === "POST"),
    ctx.uiPost("/api/decision", () => ctx.page.locator(accept ? "#e146Accept" : "#e146Decline").click()),
  ]);
  assert.equal(response.ok, true, response.text);
  assert.deepEqual(request.postDataJSON(), {decision_id: d.decision_id, e146_accept: accept});
  return response.view;
}
async function buyMajor(ctx) {
  await ctx.reload(); await ctx.openSpace("major_improvement");
  await ctx.page.locator("#buyKind").selectOption("major");
  await ctx.page.locator("#buy").selectOption("fireplace2");
  const bought = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  return bought.view;
}

test("E146: actual paid major, exact printed clay, native paused save and both answers", {timeout: 300000}, async t => {
  const {ctx, view} = await prepare(t, false);
  const before = stock(view, "clay");
  const paused = await buyMajor(ctx);
  const d = paused.decision;
  assert.equal(d?.type, "e146_printed_cost_gain");
  assert.equal(d.source_card, "E146"); assert.equal(d.player, 0);
  assert.deepEqual(d.gains, [["clay", 2]]);
  assert.ok(owner(paused).improvements.includes("fireplace2"));
  assert.equal(stock(paused, "clay"), before - 2);
  await assertInvalid(ctx, d, paused);
  const raw = await snapshot(ctx);
  assert.equal(JSON.parse(raw).game.public.card_uses_game.E146, 1);
  for (const accept of [false, true]) {
    const restored = await loadSaveText(ctx, raw);
    assert.deepEqual(restored.public, paused.public);
    assert.deepEqual(restored.decision, d);
    assert.equal(await snapshot(ctx), raw);
    const next = await answer(ctx, d, accept);
    assert.equal(stock(next, "clay"), before - 2 + 2 * Number(accept));
    assert.ok(owner(next).improvements.includes("fireplace2"));
    assert.equal(JSON.parse(await snapshot(ctx)).game.public.card_uses_game.E146, 1);
    await replay(ctx, next);
  }
  assert.deepEqual(ctx.errors, []);
});

test("E146: actual final-worker minor, confirmed wood and food, manual harvest and canonical replay", {timeout: 300000}, async t => {
  const {ctx, view} = await prepare(t, true);
  const raw = await snapshot(ctx), wood = stock(view, "wood"), food = stock(view, "food");
  const meetingFood = view.public.accumulations.meeting_place ?? 0;
  const round = view.public.round;
  assert.ok(lastWorker(view) && harvestRounds.includes(round));
  for (const accept of [false, true]) {
    const restored = await loadSaveText(ctx, raw);
    assert.deepEqual(restored.public, view.public);
    const paused = await playMinor(ctx, "B010");
    const d = paused.decision;
    assert.equal(d?.type, "e146_printed_cost_gain"); assert.equal(d.source_card, "E146");
    assert.equal(d.improvement, "B010"); assert.equal(d.player, 0);
    assert.deepEqual(d.gains, [["wood", 3], ["food", 3]]);
    await assertInvalid(ctx, d, paused);
    const answered = await answer(ctx, d, accept);
    assert.equal(answered.public.round, round);
    assert.equal(answered.harvest?.phase, "feeding", "no automatic harvest");
    const p = answered.harvest.preview.players[0];
    assert.ok(p.played_cards.includes("B010"));
    assert.equal(p.supply.wood, wood - 3 + 3 * Number(accept));
    assert.equal(p.supply.food, food + meetingFood - 3 + 3 * Number(accept));
    const fed = await ctx.api("/api/harvest", {feeding: FEED});
    assert.equal(fed.harvest?.phase, "breeding");
    const next = await finishHarvest(ctx.api, fed);
    assert.equal(next.public.round, round + 1);
    assert.equal(stock(next, "wood"), wood - 3 + 3 * Number(accept));
    assert.ok(owner(next).played_cards.includes("B010"));
    assert.equal(JSON.parse(await snapshot(ctx)).game.public.card_uses_game.E146, 1);
    await replay(ctx, next);
  }
  assert.deepEqual(ctx.errors, []);
});
