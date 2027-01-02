"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, animalCount, finishHarvest, loadSaveText, playMinor, playOccupation, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

const CARD = "E016", SETUP = "E2E_SETUP_E016";
const E016 = {id: CARD, kind: "minor_improvement", cost: [], points: 0,
  effects: [{Prerequisite: {rule: "all_animal_types"}}, {Passive: {rule: "free_outer_edge_fences"}}]};
const owner = v => v.public.players[0];
const species = ["sheep", "boar", "cattle"];
const markets = ["sheep_market", "pig_market", "cattle_market"];
const quiet = v => ["meeting_place", "day_laborer", "fishing", "clay_pit", "reed_bank",
  "grain_seeds", "western_quarry", "eastern_quarry"].find(s => v.legal.includes(s));

test("E016: actual three species prerequisite, low-wood legal outer fence quote and canonical replay", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: [CARD, SETUP],
    definitions: {[CARD]: E016, [SETUP]: setupOccupation(SETUP, {wood: 7, food: 30})}});
  const {api, page} = ctx;
  let view = ctx.view, checkedNegative = false, ready = false;
  for (let step = 0; step < 130; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null);
    assert.equal(view.public.finished, false, "reach genuine eligibility before endgame");
    const p = owner(view);
    if (!p.played_cards.includes(SETUP) && view.legal.includes("lessons")) {
      view = await playOccupation(ctx, SETUP);
      continue;
    }
    if (p.played_cards.includes(SETUP) && !p.farm.some(c => c.stable) &&
        view.legal.includes("farm_expansion")) {
      assert.equal(p.supply.wood, 7);
      view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables: [2, 3]}}});
      continue;
    }
    const counts = species.map(s => animalCount(p, s));
    if (!checkedNegative && view.legal.includes("meeting_place") && counts.filter(n => n > 0).length < 3) {
      const raw = (await api("/api/save", {})).save_text;
      const rejected = await page.request.post(new URL("/api/play", BASE).href, {
        data: {space: "meeting_place", detail: {PlayMinor: {card_id: CARD}}},
      });
      assert.equal(rejected.ok(), false, "actual printed prerequisite rejects");
      assert.equal((await api("/api/save", {})).save_text, raw);
      checkedNegative = true;
    }
    if (counts.every(n => n === 1) && !p.played_cards.includes(CARD) && view.legal.includes("meeting_place")) {
      assert.equal(p.supply.wood, 3, "only three actual wood remain after paid stables");
      if (view.public.workers_placed[0] === 0) {
        assert.ok(!view.legal.includes("fencing"), "raw cost cannot buy a fence without the card");
      }
      view = await playMinor(ctx, CARD);
      continue;
    }
    if (p.played_cards.includes(CARD) && view.legal.includes("fencing") &&
        view.public.workers_placed[0] === 0) {
      ready = true; break;
    }
    let took = false;
    if (p.farm[2].stable && p.farm[3].stable) {
      for (let i = 0; i < 3; i++) {
        const pile = view.public.animal_accumulations?.[markets[i]] ?? 0;
        if (counts[i] || !pile || !view.legal.includes(markets[i])) continue;
        view = await api("/api/play", {space: markets[i], detail: {Animals: {
          animal: species[i], to_pastures: [], to_stables: i === 0 ? [] : [i + 1],
          pet: i === 0, cook: 0, discard: pile - 1, to_cards: [],
        }}});
        took = true; break;
      }
    }
    if (took) continue;
    const s = quiet(view);
    assert.ok(s, "actual ordinary setup action exists");
    view = await api("/api/play", {space: s, detail: "None"});
  }
  assert.ok(checkedNegative && ready, "genuine prerequisite and low-wood Fencing reached");
  assert.deepEqual(species.map(s => animalCount(owner(view), s)), [1, 1, 1]);
  assert.equal(owner(view).supply.wood, 3);
  assert.equal(owner(view).free_outer_edge_fences, true);
  assert.equal(owner(view).pastures.length, 0);
  const hints = view.fence_hints;
  assert.ok(hints.proposals.some(p => p.pastures.length === 1 &&
    p.pastures[0].join(",") === "13,14" && p.cost_wood === 3),
  "real six-edge layout needs only three paid interior edges");
  assert.ok(!hints.proposals.some(p => p.pastures.length === 1 && p.pastures[0].join(",") === "6"),
    "interior four-edge pasture remains unaffordable");

  const raw = (await api("/api/save", {})).save_text;
  const bad = await page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "fencing", detail: {Fence: {pastures: [[6]]}}},
  });
  assert.equal(bad.ok(), false);
  assert.equal((await api("/api/save", {})).save_text, raw);
  await loadSaveText(ctx, raw);
  await ctx.openSpace("fencing");
  await page.getByRole("button", {name: "新規 3本 (13,14)", exact: true}).click();
  assert.equal(await page.locator("#pastures").inputValue(), "13,14");
  const posted = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(posted.ok, true, posted.text);
  const after = owner(posted.view);
  assert.equal(after.supply.wood, 0);
  assert.equal(after.fences.length, 6);
  assert.deepEqual(after.pastures[0].cells, [13, 14]);
  assert.deepEqual(species.map(s => animalCount(after, s)), [1, 1, 1]);
  const saved = (await api("/api/save", {})).save_text;
  const restored = await loadSaveText(ctx, saved);
  assert.deepEqual(restored.public, posted.view.public);
  assert.equal((await api("/api/save", {})).save_text, saved);
  assert.deepEqual(ctx.errors, []);
});
