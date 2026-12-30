"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {chromium} = require("playwright-core");
const {
  BASE, apiFor, fillPasture, finishHarvestApi, openSpace, owner,
  placeWithUi, playOccupationWithUi, reload, state, uiPost,
} = require("./support/card-batch1.cjs");

// D165: use the same 4p geometry as tests/d165_pig_stalker.rs.
// Round 3 reveals Fencing and round 4 reveals Sheep Market: Fencing is
// immediately above Sheep Market, whereas Clay Pit is horizontally adjacent.
// Extra Lessons is directly above the *non-accumulation* Animal Market.
// Seed selection is only for legal setup/CPU availability, not card outcomes.
const chrome = process.env.AGRICOLA_CHROME_BIN;
const woodSpaces = ["forest", "grove", "copse"];
const idle = ["day_laborer", "fishing", "reed_bank", "clay_pit",
  "hollow", "grain_seeds", "traveling_players", ...woodSpaces];
const boars = p => p.pastures.filter(q => q.animal === "boar")
  .reduce((sum, q) => sum + q.quantity, 0)
  + p.farm.filter(c => c.stable_animal === "boar")
    .reduce((sum, c) => sum + 1 + (c.stable_extra ?? 0), 0)
  + Number(p.pet === "boar");
const sheep = p => p.pastures.filter(q => q.animal === "sheep")
  .reduce((sum, q) => sum + q.quantity, 0)
  + p.farm.filter(c => c.stable_animal === "sheep")
    .reduce((sum, c) => sum + 1 + (c.stable_extra ?? 0), 0)
  + Number(p.pet === "sheep");

test("D165: vertical adjacency on actual 4p Web board, negatives with free housing, canonical replay", {
  timeout: 360000,
}, async t => {
  const browser = await chromium.launch({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto(BASE);
  await page.waitForFunction(() => !!state && !busy);
  const api = apiFor(page);
  const baseline = await api("/api/new", {players: 4, seed: 1, budget: 1, extra: true, preset: "implemented"});
  const real = ["D165", "B117"].map(id => {
    const card = baseline.card_definitions.find(def => def.id === id);
    assert.ok(card, id + " must be available in the real 4p registry");
    return card;
  });
  // Same canonical deal approach as the existing browser support: replace
  // slots in a normally dealt initial set, not midgame hands or resources.
  const fillers = ["occupation", "minor_improvement"].flatMap(kind =>
    Array.from({length: 28}, (_, i) => ({
      id: "E2E_D165_" + kind + "_" + i, kind, cost: [], points: 0,
      effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
    })));
  const init = (seed, definitions) => api("/api/new", {
    players: 4, seed, budget: 1, extra: true, card_set: {definitions},
  });
  const checkpoints = [];
  let seed = 0;
  async function load(raw) {
    const response = await page.request.post(new URL("/api/load", BASE).href, {
      headers: {"content-type": "application/json"}, data: raw,
    });
    const body = await response.text();
    assert.ok(response.ok(), "/api/load rejects canonical save: " + body.slice(0, 300));
    await reload(page);
    return JSON.parse(body);
  }
  async function checkpoint() {
    while (seed < 480 && checkpoints.length < 12) {
      const trial = await init(++seed, fillers);
      if (trial.public.start_player !== 0 || trial.public.active_player !== 0 ||
          trial.decision || trial.harvest) continue;
      const save = JSON.parse((await api("/api/save", {})).save_text);
      assert.ok(Array.isArray(save.game.hidden_round_deck), "canonical save includes round order");
      const revealOrder = [...save.game.public.revealed, ...save.game.hidden_round_deck.slice().reverse()];
      if (revealOrder[2] !== "fencing" || revealOrder[3] !== "sheep_market") continue;
      const slots = trial.hand.filter(id => id.startsWith("E2E_D165_occupation_"));
      assert.ok(slots.length >= 2);
      const map = new Map([[slots[0], real[0]], [slots[1], real[1]]]);
      let view = await init(seed, fillers.map(def => map.get(def.id) ?? def));
      assert.ok(view.hand.includes("D165") && view.hand.includes("B117"), "both are genuinely dealt");
      assert.equal(view.public.active_player, 0);
      assert.ok(view.legal.includes("lessons"));
      await reload(page);
      view = (await playOccupationWithUi(page, "D165")).view;
      assert.ok(owner(view).played_cards.includes("D165"));
      // Stay starter when possible by taking the actual Meeting Place at the
      // start of R2/R3; take wood from real accumulation spaces.
      for (let step = 0; step < 12 && view.public.round < 4; step++) {
        assert.equal(view.decision, null);
        assert.equal(view.harvest, null);
        const r = view.public.round;
        const first = view.public.workers_placed[0] === 0;
        const space = first && r >= 2 && view.legal.includes("meeting_place")
          ? "meeting_place"
          : (owner(view).supply.wood < 4 ? woodSpaces.find(s => view.legal.includes(s)) : null)
            ?? idle.find(s => view.legal.includes(s));
        if (!space) break;
        view = await api("/api/play", {space, detail: "None"});
      }
      if (view.public.round !== 4 || view.public.active_player !== 0 ||
          view.public.workers_placed[0] !== 0 || view.decision || view.harvest ||
          owner(view).supply.wood < 4 || owner(view).pet != null) continue;
      assert.deepEqual(view.public.revealed.slice(2, 4), ["fencing", "sheep_market"]);
      assert.equal(boars(owner(view)), 0);
      assert.equal(sheep(owner(view)), 0);
      const raw = (await api("/api/save", {})).save_text;
      const item = {seed, raw};
      checkpoints.push(item);
      return item;
    }
    return null;
  }

  async function saveRoundTrip(view) {
    if (view.harvest) view = await finishHarvestApi(api, view);
    assert.equal(view.decision, null, "no unresolved card decision");
    const raw = (await api("/api/save", {})).save_text;
    const before = JSON.parse(raw);
    assert.ok(before.game.log.integrity_hash, "saved game carries canonical integrity");
    const restored = await load(raw);
    const after = JSON.parse((await api("/api/save", {})).save_text);
    assert.deepEqual(restored.public, view.public, "Web readback retains game state");
    assert.deepEqual(after.game.public, before.game.public, "canonical game state survives replay");
    assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
    assert.deepEqual((await state(page)).public, restored.public);
    return restored;
  }

  async function exercise(kind) {
    let idx = 0;
    while (true) {
      const item = checkpoints[idx++] ?? await checkpoint();
      assert.ok(item, "no legal " + kind + " route found in bounded normal-deal seed search");
      let view = await load(item.raw);
      const firstSpace = kind === "vertical" ? "fencing" :
        kind === "horizontal" ? "clay_pit" : "extra_lessons";
      const market = kind === "purchase" ? "animal_market" : "sheep_market";
      if (!view.legal.includes(firstSpace) || !view.legal.includes(market)) continue;
      if (kind === "vertical") {
        await openSpace(page, firstSpace);
        await fillPasture(page);
        const built = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
        view = built.view;
        assert.equal(owner(view).pastures.length, 1, "real legal pasture was built");
      } else if (kind === "horizontal") {
        view = (await placeWithUi(page, firstSpace)).view;
      } else {
        view = (await playOccupationWithUi(page, "B117", firstSpace)).view;
        assert.ok(owner(view).played_cards.includes("B117"));
      }
      // CPU may occupy the desired action; only availability, never the
      // resulting D165 effect, determines whether another seed is necessary.
      if (view.public.round !== 4 || view.public.active_player !== 0 ||
          view.decision || view.harvest || !view.legal.includes(market)) continue;
      assert.deepEqual(view.public.used_by_player[0], [firstSpace], "owner has precisely the claimed adjacent action");
      const p = owner(view);
      assert.equal(p.pet ?? null, null, "a free pet slot permits an erroneous extra boar to survive");
      assert.equal(boars(p), 0);
      assert.equal(sheep(p), 0);
      const beforeFood = p.supply.food;
      const n = kind === "purchase" ? 1 : view.public.animal_accumulations.sheep_market;
      assert.ok(n > 0, "real market contains naturally replenished sheep");
      await reload(page);
      await openSpace(page, market);
      if (kind === "purchase") await page.locator("#species").selectOption("sheep");
      await page.locator("#discard").fill(String(n));
      const accepted = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
      assert.equal(accepted.payload.space, market);
      assert.equal(accepted.payload.detail.Animals.animal, "sheep");
      assert.equal(accepted.payload.detail.Animals.discard, n);
      assert.equal(accepted.payload.detail.Animals.pet, false);
      const expected = kind === "vertical" ? 1 : 0;
      assert.equal(boars(owner(accepted.view)), expected, kind + " D165 boar count");
      assert.equal(sheep(owner(accepted.view)), 0, "all accepted sheep are discarded, so no false capacity negative");
      if (kind === "purchase") assert.equal(owner(accepted.view).supply.food, beforeFood + 1, "real sheep purchase grants food");
      if (expected === 0) assert.equal(owner(accepted.view).pet ?? null, null);
      const final = await saveRoundTrip(accepted.view);
      assert.equal(boars(owner(final)), expected, "same result after complete harvest and canonical replay");
      assert.equal(sheep(owner(final)), 0);
      assert.deepEqual(errors, []);
      return;
    }
  }

  await t.test("owner's actual vertical Fencing -> Sheep Market grants exactly one boar", () => exercise("vertical"));
  await t.test("owner's horizontal Clay Pit -> Sheep Market grants zero despite free pet slot", () => exercise("horizontal"));
  await t.test("Extra Lessons -> non-accumulation Animal Market grants zero despite free pet slot", () => exercise("purchase"));
});
