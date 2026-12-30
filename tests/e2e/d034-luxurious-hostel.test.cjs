"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

const SETUP = "E2E_SETUP_D034";
const owner = v => v.public.players[0];
const rooms = p => p.farm.filter(c => c.tile === "Room").length;
const quietSpaces = ["day_laborer", "fishing", "reed_bank", "clay_pit",
  "grain_seeds", "forest", "meeting_place", "western_quarry", "eastern_quarry"];
function quiet(v) {
  const space = quietSpaces.find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

// Same regular deal/renovation and end scoring route as the proved C030
// browser test. Both actual scoring cards can be played; the setup occupation
// supplies only resources. Rooms, family and house material are never injected.
async function scenario(t, {number, companion, first, expected}) {
  const setup = setupOccupation(SETUP, {food: 30, wood: 20, clay: 20, stone: 20, reed: 20});
  const ctx = await start(t, {
    players: 2, cardIds: companion ? ["D034", "C030", SETUP] : ["D034", SETUP],
    definitions: {[SETUP]: setup},
  });
  const {api, errors} = ctx;
  let v = await playOccupation(ctx, SETUP);
  const ready = x => !x.decision && !x.harvest && x.public.active_player === 0 &&
    x.public.workers_placed[0] === 0;
  const wait = (x, pred) => driveUntil(api, x, y => ready(y) && pred(y), quiet, 600);
  async function buy(id, cost) {
    v = await wait(v, x => x.legal.includes("meeting_place") && x.hand.includes(id));
    const before = owner(v);
    v = await playMinor(ctx, id);
    const after = owner(v);
    assert.ok(after.played_cards.includes(id), "genuine card bought through Web UI");
    for (const [good, amount] of Object.entries(cost)) {
      assert.equal(after.supply[good], before.supply[good] - amount, id + " pays printed " + good);
    }
    assert.equal(after.card_points, before.card_points, "printed points are zero");
  }
  const cost = {D034: {wood: 1, clay: 2}, C030: {wood: 1, clay: 1, stone: 2, reed: 1}};
  for (const id of companion ? [first, first === "D034" ? "C030" : "D034"] : ["D034"]) {
    await buy(id, cost[id]);
  }
  assert.equal(v.standings.scores[0].categories.card_bonus, 0, "wood house cannot score");
  while (rooms(owner(v)) < number) {
    v = await wait(v, x => x.legal.includes("farm_expansion") &&
      x.detail_hints.farm_expansion.room_cells.length > 0);
    const cell = v.detail_hints.farm_expansion.room_cells[0];
    const before = owner(v);
    await ctx.reload();
    await ctx.openSpace("farm_expansion");
    await ctx.page.locator("#rooms").fill(String(cell));
    const built = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(built.ok, true, built.text);
    v = built.view;
    assert.equal(rooms(owner(v)), rooms(before) + 1);
    assert.equal(owner(v).supply.wood, before.supply.wood - 5);
    assert.equal(owner(v).supply.reed, before.supply.reed - 2);
  }
  assert.equal(owner(v).family, 2, "ordinary starting family never received extra people");
  const renovate = async (material, next) => {
    v = await wait(v, x => x.legal.includes("house_redevelopment"));
    const before = owner(v);
    assert.equal(rooms(before), number);
    v = await api("/api/play", {
      space: "house_redevelopment",
      detail: {RenovateDetailed: {
        bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null,
      }},
    });
    assert.equal(owner(v).house, next);
    assert.equal(owner(v).supply[material], before.supply[material] - number,
      "actual renovation pays one material per room");
    assert.equal(owner(v).supply.reed, before.supply.reed - 1);
  };
  await renovate("clay", "clay");
  assert.equal(v.standings.scores[0].categories.card_bonus, 0, "even spare clay rooms score zero");
  await renovate("stone", "stone");

  function verify(final) {
    const p = owner(final);
    assert.equal(p.house, "stone");
    assert.equal(rooms(p), number);
    assert.equal(p.family, 2);
    assert.ok(p.played_cards.includes("D034"));
    assert.equal(p.played_cards.includes("C030"), companion);
    const score = final.standings.scores[0];
    assert.equal(score.categories.cards, 0);
    assert.equal(score.categories.card_bonus, expected, "one stone-house card, never the sum");
    assert.equal(final.standings.scores[1].categories.card_bonus, 0, "rival has neither bonus card");
  }
  verify(v);
  for (let guard = 0; guard < 800 && !v.public.finished; guard++) {
    if (v.harvest) v = await finishHarvest(api, v);
    else {
      assert.equal(v.decision, null);
      const action = quiet(v);
      assert.ok(action, "normal legal work action remains");
      v = await api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.equal(v.public.finished, true, "actual game-end scoring");
  verify(v);
  await saveReload(ctx, restored => {
    assert.equal(restored.public.finished, true);
    assert.deepEqual(restored.public, v.public);
    assert.deepEqual(restored.standings, v.standings);
    verify(restored);
  });
  assert.deepEqual(errors, []);
}

for (const options of [
  {number: 2, companion: false, expected: 0, label: "two stone rooms equal two persons -> 0"},
  {number: 3, companion: false, expected: 4, label: "three stone rooms exceed two persons -> 4"},
  {number: 3, companion: true, first: "D034", expected: 4, label: "both cards, D034 wins 4 not 7"},
  {number: 5, companion: true, first: "C030", expected: 5, label: "both cards, C030 wins 5 not 9"},
]) {
  test("D034: " + options.label + ", canonical final score/replay", {timeout: 360000},
    t => scenario(t, options));
}
