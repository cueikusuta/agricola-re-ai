"use strict";

// D031 貯蔵部屋 (Storeroom) — Web E2E verification.
//
// The card is an automatic end-scoring bonus: 0.5 point, rounded up once as a
// total, per complete grain+vegetable pair, counting every crop in stock and on
// fields (`Player::total_crop`). `src/cards/per_card/d031.rs` already pins the
// arithmetic for 0..8 pairs; this file proves the canonical Web path instead:
// the card is dealt by the real deal, bought through the Meeting Place UI for
// its printed 1 wood + 2 stone, and the bonus is produced by the real end
// scoring and reported in the standings breakdown. Save -> reload -> replay
// must reproduce the same breakdown.
//
// The wood/stone for the purchase are gathered through ordinary action spaces
// (Forest / Western & Eastern Quarry), not injected. The crop inputs use the
// repository's existing batch-test fixture convention (`setupOccupation`), so
// the end state is deterministic; the purchase, the field sowing and the
// scoring all go through the real engine and UI.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload,
  setupOccupation, start,
} = require("./support/verify-batch12.cjs");

// Ordinary, crop-neutral action spaces. grain_seeds / vegetable_seeds and the
// plow/sow spaces are deliberately excluded so the fixture's crop counts are
// the only ones that reach the end scoring.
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

function fieldTile(cell) {
  return cell.tile && cell.tile.Field ? cell.tile.Field : null;
}

/// `Player::total_crop`: supply + planted field tokens + card-field tokens.
function totalCrop(player, crop) {
  let total = crop === "grain" ? player.supply.grain : player.supply.vegetable;
  for (const cell of player.farm) {
    const field = fieldTile(cell);
    if (field && field.crop === crop) total += field.remaining;
  }
  for (const cardField of player.card_fields || []) {
    for (const slot of cardField.slots || []) {
      if (slot && slot.crop === crop) total += slot.remaining;
    }
  }
  return total;
}

function fieldRemainder(player, crop) {
  return player.farm.reduce((sum, cell) => {
    const field = fieldTile(cell);
    return sum + (field && field.crop === crop ? field.remaining : 0);
  }, 0);
}

/// Gather the printed cost through real action spaces. Forest refills 3 wood a
/// round and each quarry use yields 1 stone, so a handful of ordinary placements
/// covers 1 wood + 2 stone without touching the crop supply.
async function gatherBuildResources(api, view) {
  let current = view;
  for (let step = 0; step < 400; step++) {
    if (current.decision) {
      throw new Error(`unexpected decision ${current.decision.type}`);
    }
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    if (current.public.finished) {
      throw new Error("the game ended before D031 was bought");
    }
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

/// Buy D031 at the Meeting Place through the rendered editor and assert the
/// printed cost is actually deducted.
async function buyD031(ctx, api, view) {
  let current = await driveUntil(api, view,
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

/// Plow one field through the ordinary Farmland action early on. It stays empty
/// until the late sowing, so no harvest touches it before the final rounds.
async function plowOneField(api, view) {
  const current = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 &&
      !v.decision && !v.harvest,
    quietPick, 200);
  const cell = current.public.players[0].farm.findIndex(c => c.tile === "Empty");
  assert.ok(cell >= 0, "an empty farm cell is available");
  const plowed = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.ok(fieldTile(plowed.public.players[0].farm[cell]), "the cell is a field");
  return {view: plowed, cell};
}

/// Sow the pre-plowed grain field late (from round 12) so the field still
/// carries an unharvested remainder at the final scoring. Grain Utilization is
/// the first choice; Cultivation (plow + sow in one action) is the fallback.
async function sowLateGrainField(api, view, cell) {
  let current = view;
  for (let step = 0; step < 300; step++) {
    if (current.decision) {
      throw new Error(`unexpected decision ${current.decision.type}`);
    }
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    if (current.public.finished) {
      throw new Error("the game ended before the late grain sowing");
    }
    const player = current.public.players[0];
    // Harvest rounds in the late game are 11, 13 and 14. Sowing from round 12
    // onward leaves at most two harvests (13 and 14) to draw the 3-token grain
    // field, so at least one token stays unharvested at the final scoring.
    // Harvests only move tokens field -> supply, so the pair count is stable
    // either way; the late timing is what keeps a remainder on the field.
    if (current.public.round >= 12 && player.supply.grain >= 1) {
      const field = fieldTile(player.farm[cell]);
      if (field && field.crop === null && current.legal.includes("grain_utilization")) {
        current = await api("/api/play", {
          space: "grain_utilization",
          detail: {SowDetailed: {plantings: [{cell, crop: "grain", extra: false}], baking: []}},
        });
        return current;
      }
      const fresh = player.farm.findIndex(c => c.tile === "Empty");
      if (fresh >= 0 && current.legal.includes("cultivation")) {
        current = await api("/api/play", {
          space: "cultivation",
          detail: {Cultivate: {plow: fresh, plantings: [{cell: fresh, crop: "grain", extra: false}]}},
        });
        return current;
      }
    }
    const action = quietPick(current);
    assert.ok(action, `no quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  throw new Error("could not sow a grain field from round 12 onward");
}

/// Surface a scenario failure as a workflow annotation as well as the TAP
/// failure, so the CI job page (and its annotations API) shows the cause even
/// when the raw job log cannot be downloaded.
async function scenario(t, options) {
  try {
    return await runScenario(t, options);
  } catch (error) {
    const stack = String(error?.stack ?? error).split("\n").slice(0, 8).join(" | ");
    const escape = text => text.replace(/%/g, "%25").replace(/\r/g, "%0D").replace(/\n/g, "%0A");
    t.diagnostic(`D031 scenario failed: ${stack}`);
    // Plain workflow command (no properties) on both streams: the test
    // runner may prefix stdout lines, while the Actions runner scans stderr
    // for commands as well.
    process.stderr.write(`::error::D031 Storeroom scenario failed: ${escape(stack)}\n`);
    process.stdout.write(`::error::D031 Storeroom scenario failed: ${escape(stack)}\n`);
    throw error;
  }
}

async function runScenario(t, {grain, vegetable, sowLateGrain}) {
  // Effect amounts must stay within the server's structural validation cap
  // of 30 per gain (food: 40 was rejected with "unsupported card cost,
  // points, or effect"). 30 food still covers all six harvests of feeding
  // (2 food each for a 1-person family) with margin, so stored food remains
  // the first feeding source and never touches the crop stock.
  const setup = setupOccupation("E2E_SETUP_D031", {food: 30, grain, vegetable});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D031", "E2E_SETUP_D031"],
    definitions: {E2E_SETUP_D031: setup},
  });
  const {api, errors} = ctx;

  // The fixture occupation is played through the Lessons UI; it only supplies
  // the crop inputs and food, never wood/stone.
  let view = await playOccupation(ctx, "E2E_SETUP_D031");
  const seeded = view.public.players[0];
  assert.ok(seeded.played_cards.includes("E2E_SETUP_D031"));
  assert.equal(seeded.supply.grain, grain, "the fixture grain is in stock");
  assert.equal(seeded.supply.vegetable, vegetable, "the fixture vegetables are in stock");

  view = await gatherBuildResources(api, view);
  const gathered = view.public.players[0];
  assert.ok(gathered.supply.wood >= 1 && gathered.supply.stone >= 2,
    "1 wood and 2 stone were gathered through ordinary actions");
  t.diagnostic(`gathered wood=${gathered.supply.wood} stone=${gathered.supply.stone} ` +
    `at round ${view.public.round}`);

  const bought = await buyD031(ctx, api, view);
  assert.ok(bought, "D031 was bought through the Meeting Place");
  view = bought;
  t.diagnostic(`D031 bought at round ${view.public.round}`);

  let grainCell = null;
  if (sowLateGrain) {
    const plowed = await plowOneField(api, view);
    view = plowed.view;
    grainCell = plowed.cell;
    t.diagnostic(`plowed cell ${grainCell} at round ${view.public.round}`);
    view = await sowLateGrainField(api, view, grainCell);
    t.diagnostic(`sowed the late grain field at round ${view.public.round}`);
  }

  view = await driveUntil(api, view, v => v.public.finished, quietPick, 700);
  assert.equal(view.public.finished, true, "the game reached its end");

  const owner = view.public.players[0];
  const rival = view.public.players[1];
  const totalGrain = totalCrop(owner, "grain");
  const totalVeg = totalCrop(owner, "vegetable");
  const pairs = Math.min(totalGrain, totalVeg);
  const expected = Math.ceil(pairs / 2);
  t.diagnostic(`final totals grain=${totalGrain} (supply ${owner.supply.grain}, ` +
    `field ${fieldRemainder(owner, "grain")}) vegetable=${totalVeg} ` +
    `(supply ${owner.supply.vegetable}); pairs=${pairs} expected_bonus=${expected}`);
  const score = view.standings.scores[0];
  assert.equal(score.player_id, 0);
  assert.equal(score.categories.card_bonus, expected,
    `card_bonus is ceil(min(${totalGrain} grain, ${totalVeg} vegetable) / 2)`);
  // The printed point stays in its own category; the pair bonus is separate.
  assert.equal(score.categories.cards, 1, "D031's printed point is in `cards`");
  // D031 must not disturb the ordinary crop categories.
  assert.equal(score.categories.grain, atLeast(totalGrain, [1, 4, 6, 8]));
  assert.equal(score.categories.vegetables,
    totalVeg === 0 ? -1 : Math.min(totalVeg, 4));
  // The rival seat has no Storeroom and no card bonus.
  assert.equal(view.standings.scores[1].categories.card_bonus, 0);
  assert.equal(view.standings.scores[1].categories.cards, 0);

  if (sowLateGrain) {
    const remainder = fieldRemainder(owner, "grain");
    assert.ok(remainder > 0,
      "the grain field still has an unharvested remainder at the final scoring");
    const stockPairs = Math.min(owner.supply.grain, owner.supply.vegetable);
    assert.notEqual(expected, Math.ceil(stockPairs / 2),
      "the field remainder is counted, so stock-only pairing would score differently");
  }

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.deepEqual(loaded.standings.scores[0], view.standings.scores[0],
      "the owner's end-scoring breakdown survives save -> reload");
    assert.deepEqual(loaded.standings.scores[1], view.standings.scores[1],
      "the rival's breakdown survives save -> reload");
  });
  assert.deepEqual(errors, [], "no uncaught browser exceptions");
  return {totalGrain, totalVeg, pairs, expected};
}

test("D031: Storeroom scores ceil(min(grain, vegetable) / 2) through the canonical Web path", {
  timeout: 600000,
}, async t => {
  await t.test("stock + unharvested field crops count (5 pairs -> 3 points)", async subtest => {
    // 3 grain in stock + one late-sown grain field = 5 grain against 5
    // vegetables. Stock alone would pair only 3-4 grain (2 points), so the
    // field remainder is what raises the bonus to 3.
    const result = await scenario(subtest, {grain: 3, vegetable: 5, sowLateGrain: true});
    assert.equal(result.totalGrain, 5, "3 stock plus one sown grain field");
    assert.equal(result.totalVeg, 5);
    assert.equal(result.pairs, 5);
    assert.equal(result.expected, 3);
  });

  await t.test("odd pair count is rounded up once (3 pairs -> 2 points)", async subtest => {
    const result = await scenario(subtest, {grain: 3, vegetable: 3, sowLateGrain: false});
    assert.equal(result.pairs, 3);
    assert.equal(result.expected, 2, "3 * 0.5 = 1.5 rounds up to 2, not 3");
  });

  await t.test("no crops means no bonus (0 pairs -> 0 points)", async subtest => {
    const result = await scenario(subtest, {grain: 0, vegetable: 0, sowLateGrain: false});
    assert.equal(result.pairs, 0);
    assert.equal(result.expected, 0);
  });
});
