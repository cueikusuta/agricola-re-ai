"use strict";

// D031 貯蔵部屋 (Storeroom) — supplementary canonical Web verification.
//
// PR #4476 / #4480 already verify the Web path for 5, 3 and 0 pairs (including
// an unharvested field remainder and the status sync). This file pins the
// remaining boundary values of the same formula through the same canonical Web
// operations: pairs 0, 1, 2 and 4 -> 0, 1, 1, 2 points, plus one-sided surplus
// (5 grain vs 1 vegetable and 1 grain vs 5 vegetables -> 1 pair -> 1 point).
// No goods, workers or hands are injected: D031 comes from the real deal, 1
// wood + 2 stone are gathered at ordinary action spaces, and the purchase is
// made through the rendered Meeting Place editor. The existing fixture
// occupation `E2E_SETUP_D031` supplies only food and the crop inputs.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload,
  setupOccupation, start,
} = require("./support/verify-batch12.cjs");

// Crop-neutral action spaces (no grain/vegetable seeds, plow/sow or baking),
// so the fixture's crop totals are the only ones reaching final scoring.
const QUIET_SPACES = [
  "fishing", "day_laborer", "clay_pit", "reed_bank", "forest",
  "western_quarry", "eastern_quarry", "copse", "grove", "hollow",
  "traveling_players",
];

function quietPick(view) {
  const space = QUIET_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

function atLeast(n, thresholds) {
  return n === 0 ? -1 : thresholds.filter(t => n >= t).length;
}

/// `Player::total_crop`: supply + planted field tokens + card-field tokens.
function totalCrop(player, crop) {
  let total = crop === "grain" ? player.supply.grain : player.supply.vegetable;
  for (const cell of player.farm) {
    const field = cell.tile && cell.tile.Field ? cell.tile.Field : null;
    if (field && field.crop === crop) total += field.remaining;
  }
  for (const cardField of player.card_fields || []) {
    for (const slot of cardField.slots || []) {
      if (slot && slot.crop === crop) total += slot.remaining;
    }
  }
  return total;
}

async function gatherBuildResources(api, view) {
  let current = view;
  for (let step = 0; step < 400; step++) {
    if (current.decision) throw new Error(`unexpected decision ${current.decision.type}`);
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    if (current.public.finished) throw new Error("game ended before D031 was bought");
    const player = current.public.players[0];
    const has = id => current.legal.includes(id);
    let space = null;
    if (player.supply.wood < 1 && has("forest")) space = "forest";
    else if (player.supply.stone < 2 && has("western_quarry")) space = "western_quarry";
    else if (player.supply.stone < 2 && has("eastern_quarry")) space = "eastern_quarry";
    if (space) {
      current = await api("/api/play", {space, detail: "None"});
      continue;
    }
    if (player.supply.wood >= 1 && player.supply.stone >= 2) return current;
    const action = quietPick(current);
    assert.ok(action, `no quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error("could not gather 1 wood and 2 stone through ordinary actions");
}

/// Buy D031 at the Meeting Place through the rendered UI and check the cost.
async function buyD031(ctx, api, view) {
  const current = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      !v.decision && !v.harvest,
    quietPick, 400);
  const before = current.public.players[0];
  const played = await playMinor(ctx, "D031");
  const after = played.public.players[0];
  assert.ok(after.played_cards.includes("D031"), "D031 is in the played area");
  assert.equal(after.supply.wood, before.supply.wood - 1, "1 wood is paid");
  assert.equal(after.supply.stone, before.supply.stone - 2, "2 stone are paid");
  assert.equal(after.card_points, before.card_points + 1, "the printed point is recorded");
  return played;
}

async function scenario(t, {grain, vegetable}) {
  // 30 food covers all six 2-food feedings of a 1-worker family, so stored
  // food is always the feeding source and the crop stock stays untouched.
  const setup = setupOccupation("E2E_SETUP_D031", {food: 30, grain, vegetable});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D031", "E2E_SETUP_D031"],
    definitions: {E2E_SETUP_D031: setup},
  });
  const {api, errors} = ctx;

  // The fixture occupation goes through the Lessons UI; it supplies only food
  // and the crop inputs, never wood or stone.
  let view = await playOccupation(ctx, "E2E_SETUP_D031");
  const seeded = view.public.players[0];
  assert.ok(seeded.played_cards.includes("E2E_SETUP_D031"));
  assert.equal(seeded.supply.grain, grain, "the fixture grain is in stock");
  assert.equal(seeded.supply.vegetable, vegetable, "the fixture vegetables are in stock");

  view = await gatherBuildResources(api, view);
  const gathered = view.public.players[0];
  assert.ok(gathered.supply.wood >= 1 && gathered.supply.stone >= 2,
    "1 wood and 2 stone were gathered through ordinary actions");

  view = await buyD031(ctx, api, view);
  view = await driveUntil(api, view, v => v.public.finished, quietPick, 700);
  assert.equal(view.public.finished, true, "the game reached round 14 end scoring");

  const owner = view.public.players[0];
  const rival = view.public.players[1];
  const totalGrain = totalCrop(owner, "grain");
  const totalVeg = totalCrop(owner, "vegetable");
  const pairs = Math.min(totalGrain, totalVeg);
  const expected = Math.ceil(pairs / 2);
  t.diagnostic(`final totals grain=${totalGrain} vegetable=${totalVeg}; ` +
    `pairs=${pairs} expected_bonus=${expected}`);

  // End-scoring breakdown from the canonical standings calculation.
  const score = view.standings.scores[0];
  assert.equal(score.player_id, 0);
  assert.equal(score.categories.card_bonus, expected,
    `card_bonus is ceil(min(${totalGrain} grain, ${totalVeg} vegetable) / 2)`);
  assert.equal(score.categories.cards, 1, "the printed point stays in `cards`");
  assert.equal(score.categories.grain, atLeast(totalGrain, [1, 4, 6, 8]),
    "the ordinary grain category is unchanged");
  assert.equal(score.categories.vegetables,
    totalVeg === 0 ? -1 : Math.min(totalVeg, 4),
    "the ordinary vegetable category is unchanged");

  // Negative case: the other seat owns neither D031 nor any card bonus.
  assert.equal(view.standings.scores[1].categories.card_bonus, 0);
  assert.equal(view.standings.scores[1].categories.cards, 0);
  assert.equal(rival.played_cards.includes("D031"), false);

  // Save -> load -> event-hash replay keeps both players' breakdowns identical.
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.deepEqual(loaded.standings.scores[0], view.standings.scores[0],
      "the owner's breakdown survives save -> reload -> replay");
    assert.deepEqual(loaded.standings.scores[1], view.standings.scores[1],
      "the rival's breakdown survives save -> reload -> replay");
  });
  assert.deepEqual(errors, [], "no uncaught browser exceptions");
  return {totalGrain, totalVeg, pairs, expected};
}

test("D031: pair boundary values and one-sided surplus through the canonical Web path", {
  timeout: 600000,
}, async t => {
  const cases = [
    {name: "0 pairs -> 0 points (negative baseline)", grain: 0, vegetable: 0, pairs: 0, bonus: 0},
    {name: "1 pair -> 1 point (odd boundary)", grain: 1, vegetable: 1, pairs: 1, bonus: 1},
    {name: "2 pairs -> 1 point (even boundary)", grain: 2, vegetable: 2, pairs: 2, bonus: 1},
    {name: "4 pairs -> 2 points (even boundary)", grain: 4, vegetable: 4, pairs: 4, bonus: 2},
    {name: "grain surplus 5:1 -> 1 pair -> 1 point", grain: 5, vegetable: 1, pairs: 1, bonus: 1},
    {name: "vegetable surplus 1:5 -> 1 pair -> 1 point", grain: 1, vegetable: 5, pairs: 1, bonus: 1},
  ];
  for (const c of cases) {
    await t.test(c.name, async subtest => {
      const result = await scenario(subtest, {grain: c.grain, vegetable: c.vegetable});
      assert.equal(result.totalGrain, c.grain, "all grain reaches scoring");
      assert.equal(result.totalVeg, c.vegetable, "all vegetables reach scoring");
      assert.equal(result.pairs, c.pairs);
      assert.equal(result.expected, c.bonus);
    });
  }
});
