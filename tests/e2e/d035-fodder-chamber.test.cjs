"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

// Printed D035 scoring table is 1/2/3/4+ players -> 7/5/4/3 animals.
// Each ordinary 2/3/4p game reaches threshold-1, then threshold exactly,
// via a real paid pasture and rendered Sheep Market action. The setup
// occupation has only resource gains; no livestock, farm or score injection.
const SETUP = "E2E_SETUP_D035";
const uiTime = {total: 0, parts: {}};
const timed = async (name, fn) => { const t0 = Date.now(); try { return await fn(); } finally { const ms = Date.now() - t0; uiTime.total += ms; uiTime.parts[name] = (uiTime.parts[name] ?? 0) + ms; } };
const owner = v => v.public.players[0];
const sheep = p => p.pastures.filter(x => x.animal === "sheep")
  .reduce((sum, x) => sum + x.quantity, 0);
const ordinary = ["meeting_place", "day_laborer", "fishing", "clay_pit",
  "reed_bank", "forest", "hollow", "copse", "grove", "traveling_players",
  "western_quarry", "eastern_quarry", "grain_seeds", "vegetable_seeds"];
function quiet(v) {
  const choices = owner(v).supply.food < 6
    ? ["day_laborer", "fishing", "meeting_place", ...ordinary] : ordinary;
  const space = choices.find(x => v.legal.includes(x));
  return space ? [space, "None"] : null;
}
function verifyScore(v, threshold, animals) {
  const p = owner(v);
  assert.equal(sheep(p), animals);
  // Only sheep in the deliberately created pasture; no other animals or
  // card storage can inflate the known total.
  assert.equal(p.pastures.reduce((sum, x) => sum + x.quantity, 0), animals);
  assert.equal(p.pet ?? null, null);
  assert.ok(p.farm.every(c => c.stable_animal == null));
  const score = v.standings.scores[0];
  assert.equal(score.categories.cards, 2, "D035 printed points remain separate");
  assert.equal(score.categories.card_bonus, Math.floor(animals / threshold),
    "correct player-count livestock bonus");
  for (const rival of v.standings.scores.slice(1)) assert.equal(rival.categories.card_bonus, 0);
}

for (const [players, threshold] of [[2, 5], [3, 4], [4, 3]]) {
  test(`D035: ${players}p ${threshold - 1}/${threshold} livestock boundary, real final score and replay`, {
    timeout: 360000,
  }, async t => {
    const setup = setupOccupation(SETUP, {wood: 15, food: 30, grain: 3, stone: 3});
    const ctx = await start(t, {
      players, cardIds: ["D035", SETUP], definitions: {[SETUP]: setup},
    });
    const {api, page, errors} = ctx;
    let v = await timed("playOcc", () => playOccupation(ctx, SETUP));
    const ready = x => !x.decision && !x.harvest && x.public.active_player === 0 &&
      x.public.workers_placed[0] === 0;
    const wait = (current, pred) => driveUntil(api, current, x => ready(x) && pred(x), quiet, 400);
    v = await wait(v, x => x.legal.includes("meeting_place") && x.hand.includes("D035"));
    const before = owner(v);
    v = await timed("playMinor", () => playMinor(ctx, "D035"));
    assert.ok(owner(v).played_cards.includes("D035"));
    assert.equal(owner(v).supply.stone, before.supply.stone - 3);
    assert.equal(owner(v).supply.grain, before.supply.grain - 3);
    assert.equal(owner(v).card_points, before.card_points + 2);
    verifyScore(v, threshold, 0);

    v = await wait(v, x => x.legal.includes("fencing"));
    const wood = owner(v).supply.wood;
    // Existing B168 browser geometry: four empty adjacent cells, eight paid
    // boundary fences, capacity eight; no new animal-capacity contract.
    v = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[6, 7, 11, 12]]}}});
    assert.equal(owner(v).pastures.length, 1);
    assert.deepEqual([...owner(v).pastures[0].cells].sort((a,b)=>a-b), [6,7,11,12]);
    assert.equal(owner(v).supply.wood, wood - 8);
    assert.equal(sheep(owner(v)), 0);

    async function acquire(target) {
      for (let guard = 0; guard < 12 && sheep(owner(v)) < target; guard++) {
        v = await wait(v, x => x.legal.includes("sheep_market") &&
          (x.public.animal_accumulations.sheep_market ?? 0) > 0);
        const existing = sheep(owner(v));
        const pile = v.public.animal_accumulations.sheep_market;
        const n = Math.min(pile, target - existing);
        assert.ok(n > 0);
        const pastureId = owner(v).pastures[0].id;
        await timed("reload", () => ctx.reload());
        await timed("open", () => ctx.openSpace("sheep_market"));
        await timed("fill", () => page.locator("#animalPastures").fill(`${pastureId}:${n}`));
        await timed("fill", () => page.locator("#discard").fill(String(pile - n)));
        const played = await timed("post", () => ctx.uiPost("/api/play", () => page.locator("#confirm").click()));
        assert.equal(played.ok, true, played.text);
        v = played.view;
        assert.equal(sheep(owner(v)), existing + n, "real allocated sheep increase exactly");
      }
      assert.equal(sheep(owner(v)), target, "target reached through actual market placements");
      verifyScore(v, threshold, target);
    }
    await acquire(threshold - 1);
    await acquire(threshold);
    // Discard all offspring using the existing legal breeding helper,
    // and prioritize food when needed so the counted sheep are not eaten.
    for (let step = 0; step < 400 && !v.public.finished; step++) {
      if (v.harvest) v = await finishHarvest(api, v);
      else {
        assert.equal(v.decision, null);
        const action = quiet(v);
        assert.ok(action, "an ordinary legal work action is available");
        v = await api("/api/play", {space: action[0], detail: action[1]});
      }
    }
    assert.equal(v.public.finished, true, "actual R14 end scoring");
    verifyScore(v, threshold, threshold);
    await timed("saveReload", () => saveReload(ctx, restored => {
      assert.equal(restored.public.finished, true);
      assert.deepEqual(restored.public, v.public);
      assert.deepEqual(restored.standings, v.standings);
      verifyScore(restored, threshold, threshold);
    }));
    t.diagnostic("UI_TIMING D035 " + JSON.stringify(uiTime));
    assert.deepEqual(errors, []);
  });
}
