"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {finishHarvest, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");
const {openHarvestEditor} = require("./support/verify-batch15.cjs");

const CARD = "E133";
const SETUP = "E2E_SETUP_E133";
const species = ["sheep", "boar", "cattle"];
const markets = ["sheep_market", "pig_market", "cattle_market"];
const regions = [[2, 3], [7, 8], [12, 13]];
const owner = v => v.public.players[0];
const bonus = player => player.bonus_points ?? 0;
const pastureFor = (p, i) => p.pastures.find(pasture =>
  regions[i].every(cell => pasture.cells.includes(cell)) && pasture.cells.length === regions[i].length);
const quiet = v => {
  const space = ["meeting_place", "day_laborer", "fishing", "forest", "clay_pit", "reed_bank", "grain_seeds",
    "western_quarry", "eastern_quarry"].find(s => v.legal.includes(s));
  return space ? [space, "None"] : null;
};

async function actualPairs(ctx) {
  let v = ctx.view;
  for (let step = 0; step < 180 && !v.public.finished; step++) {
    if (v.harvest) {
      // Until the measured harvest, return every offspring so each parent
      // pair occupies exactly two slots; never inject or rearrange animals.
      v = await finishHarvest(ctx.api, v);
      continue;
    }
    assert.equal(v.decision, null);
    const p = owner(v);
    const card = [SETUP, CARD].find(id => v.hand.includes(id) && !p.played_cards.includes(id));
    if (card && v.legal.includes("lessons")) {
      v = await playOccupation(ctx, card);
      continue;
    }
    if (p.played_cards.includes(SETUP) && !p.pastures.length && v.legal.includes("fencing")) {
      assert.ok(p.supply.wood >= 14);
      await ctx.reload();
      await ctx.openSpace("fencing");
      await ctx.page.locator("#pastures").fill(regions.map(cells => cells.join(",")).join(";"));
      const built = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
      assert.equal(built.ok, true, built.text);
      v = built.view;
      assert.equal(owner(v).pastures.length, 3);
      assert.equal(owner(v).supply.wood, p.supply.wood - 14, "actual 14-fence enclosure");
      assert.ok(regions.every((_, i) => pastureFor(owner(v), i)));
      continue;
    }
    if (p.played_cards.includes(CARD) && regions.every((_, i) =>
      pastureFor(p, i)?.animal === species[i] && pastureFor(p, i).quantity === 2)) return v;

    let taken = false;
    for (let i = 0; i < species.length; i++) {
      const pasture = pastureFor(p, i);
      const pile = v.public.animal_accumulations?.[markets[i]] ?? 0;
      const have = pasture?.quantity ?? 0;
      if (!pasture || have >= 2 || !pile || !v.legal.includes(markets[i])
          || v.public.workers_placed[0] + 1 >= v.public.work_quota[0]) continue;
      const count = Math.min(pile, 2 - have);
      const next = await ctx.api("/api/play", {
        space: markets[i],
        detail: {Animals: {animal: species[i], to_pastures: [[pasture.id, count]],
          to_stables: [], to_cards: [], pet: false, cook: 0, discard: pile - count}},
      });
      // AnimalPlan's pasture entries assign the newly gained animals, not
      // the total resident count; test the actual resulting pair count.
      v = next;
      assert.equal(pastureFor(owner(v), i).quantity, have + count);
      taken = true;
      break;
    }
    if (taken) continue;
    const action = quiet(v);
    assert.ok(action, "ordinary setup action");
    v = await ctx.api("/api/play", {space: action[0], detail: action[1]});
  }
  throw Error("could not reach three legal parent pairs before a harvest");
}

test("E133: three actual pasture pairs yield 0/0/1/2 points for 0/1/2/3 retained newborns", {timeout: 360000}, async t => {
  const ctx = await start(t, {players: 2, cardIds: [CARD, SETUP],
    definitions: {
      // Exact no-effect E133 occupation definition if the unknown-eligibility
      // card is excluded from the public pool; actual scoring is in harvest.
      [CARD]: {id: CARD, kind: "occupation", cost: [], points: 0, effects: []},
      [SETUP]: setupOccupation(SETUP, {wood: 18, food: 30}),
    }});
  let v = await actualPairs(ctx);
  assert.ok(owner(v).played_cards.includes(CARD));
  assert.equal(bonus(owner(v)), 0, "earlier discarded births did not score");
  const checkpoint = (await ctx.api("/api/save", {})).save_text;
  const goodsBefore = species.map((_, i) => pastureFor(owner(v), i).quantity);
  assert.deepEqual(goodsBefore, [2, 2, 2]);

  for (const keep of [0, 1, 2, 3]) {
    v = await loadSaveText(ctx, checkpoint);
    for (let step = 0; step < 30 && !v.harvest; step++) {
      assert.equal(v.decision, null);
      const action = quiet(v);
      assert.ok(action);
      v = await ctx.api("/api/play", {space: action[0], detail: action[1]});
    }
    assert.equal(v.harvest?.phase, "feeding");
    const rd = v.public.round;
    const before = v.harvest.preview.players[0];
    const beforeBonus = bonus(before);
    const beforeCpu = bonus(v.harvest.preview.players[1]);
    assert.deepEqual(species.map((_, i) => pastureFor(before, i).quantity), [2, 2, 2]);
    assert.ok(before.supply.food >= before.family * 2);
    await openHarvestEditor(ctx.page);
    const fed = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
    assert.equal(fed.ok, true, fed.text);
    v = fed.view;
    assert.equal(v.harvest?.phase, "breeding");
    assert.deepEqual(v.breeding_hints.eligible.map(e => e.species).sort(), [...species].sort());
    const staged = v.harvest.preview.players[0];
    assert.equal(bonus(staged), beforeBonus, "no award before actual breeding");
    // Use the fresh authoritative breeding view, not the pre-feeding cached
    // view from the setup API. Both UI posts go through the same client.
    await ctx.page.waitForFunction(() => state?.harvest?.phase === "breeding" && !busy);
    await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    assert.equal(await ctx.page.locator("#editor").evaluate(el => el.open), true);
    for (let i = 0; i < species.length; i++) {
      const destination = i < keep ? "Pasture:" + pastureFor(staged, i).id : "Discard";
      await ctx.page.locator("#birth_" + species[i]).selectOption(destination);
    }
    const [sent, committed] = await Promise.all([
      ctx.page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/harvest"),
      ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click()),
    ]);
    assert.equal(committed.ok, true, committed.text);
    assert.equal(sent.postDataJSON().breeding.births.length, 3);
    v = committed.view;
    assert.equal(v.harvest, null);
    if (rd === 14) assert.equal(v.public.finished, true);
    else assert.equal(v.public.round, rd + 1);
    assert.deepEqual(species.map((_, i) => pastureFor(owner(v), i).quantity),
      species.map((_, i) => i < keep ? 3 : 2));
    assert.equal(bonus(owner(v)) - beforeBonus, keep < 2 ? 0 : keep - 1);
    assert.equal(bonus(v.public.players[1]), beforeCpu, "other seat receives no E133 award");
    const saved = (await ctx.api("/api/save", {})).save_text;
    await saveReload(ctx, loaded => assert.deepEqual(loaded.public, v.public));
    assert.equal((await ctx.api("/api/save", {})).save_text, saved);
  }
  assert.deepEqual(ctx.errors, []);
});
