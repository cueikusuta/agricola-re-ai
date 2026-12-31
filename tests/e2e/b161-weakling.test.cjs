"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, finishHarvest, pick, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

// Judgment basis for the boundaries exercised below:
// - The current printed condition is whether one or more accumulation spaces
//   have 5+ goods standing before the owner's placement and the owner uses
//   none of those qualifying spaces. The revision history at
//   http://playagricola.com/Agricola/Cards/index.php?id=8933 shows the older
//   word "available" was removed on 2018-11-04 when the counted category
//   became "goods" again (food included), so this test applies no
//   availability/occupancy filter to the GET /api/state piles: any standing
//   pile of 5+ is a qualifying space. (In ordinary play an occupied
//   accumulation pile has normally already been taken, so this mainly matters
//   for piles left standing by another effect.)
// - "Do not use any of them" is applied to the whole qualifying set: using
//   one qualifying space pays 0 even if another qualifying space remains,
//   and using a non-qualifying space while several spaces qualify pays
//   exactly 1 vegetable, once for the placement.
// - Only the owner's own placements dispatch the effect; the loop asserts
//   the owner's vegetable stock is unchanged by every opponent placement.
const QUALIFYING_PREFERENCE = [
  "forest", "fishing", "traveling_players", "grove", "copse",
  "clay_pit", "hollow", "reed_bank", "western_quarry", "eastern_quarry",
];
const SAFE_SPACES = [
  "day_laborer", "grain_seeds", "reed_bank", "clay_pit", "hollow", "copse",
  "western_quarry", "eastern_quarry", "resource_market",
];
const PRESERVE_SPACES = ["forest", "fishing", "traveling_players"];

function qualifyingSpaces(view) {
  return Object.entries(view.public.accumulations ?? {})
    .filter(([, count]) => count >= 5)
    .map(([space]) => space);
}

function safeAction(view, avoid = []) {
  const qualifying = qualifyingSpaces(view);
  const space = SAFE_SPACES.find(id =>
    view.legal.includes(id) && !qualifying.includes(id) && !avoid.includes(id));
  if (space) return [space, "None"];
  return pick(view);
}

function qualifyingAction(view, qualifying) {
  const space = QUALIFYING_PREFERENCE.find(id =>
    qualifying.includes(id) && view.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B161: Weakling pays 1 vegetable once per own placement that uses no 5+ accumulation space", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B161", {food: 40});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B161", "E2E_SETUP_B161"],
    definitions: {E2E_SETUP_B161: setup},
  });
  const {api, errors} = ctx;

  let view = await playOccupation(ctx, "E2E_SETUP_B161");
  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("lessons") &&
      !v.decision && !v.harvest, 600);
  const vegetableBeforePlay = view.public.players[0].supply.vegetable;
  view = await playOccupation(ctx, "B161");
  assert.ok(view.public.players[0].played_cards.includes("B161"),
    "B161 was legally played from the dealt hand");
  assert.ok(view.public.players[0].supply.vegetable >= vegetableBeforePlay,
    "playing B161 through Lessons did not remove vegetables");

  const seen = {
    harvest: false,
    opponent: false,
    positive: false,
    multipleOnce: false,
    usedOneOfMultiple: false,
    below: false,
  };
  let guard = 0;
  while (guard++ < 1200 &&
    !(seen.harvest && seen.opponent && seen.positive && seen.multipleOnce &&
      seen.usedOneOfMultiple && seen.below)) {
    assert.equal(view.public.finished, false,
      `game finished before all B161 boundaries were observed: ${JSON.stringify(seen)}`);
    assert.equal(view.decision ?? null, null,
      `unexpected decision ${view.decision?.type} at round ${view.public.round}`);
    if (view.harvest) {
      seen.harvest = true;
      view = await finishHarvest(api, view);
      continue;
    }

    const before = view;
    const qualifying = qualifyingSpaces(before);
    const pilesBefore = {...(before.public.accumulations ?? {})};
    const active = before.public.active_player;
    const vegetableBefore = before.public.players[0].supply.vegetable;

    let action = null;
    if (active !== 0) {
      action = !seen.usedOneOfMultiple
        ? safeAction(before, PRESERVE_SPACES)
        : (qualifyingAction(before, qualifying) ?? safeAction(before));
    } else if (!seen.multipleOnce) {
      action = safeAction(before, PRESERVE_SPACES);
    } else if (!seen.usedOneOfMultiple) {
      action = qualifying.length >= 2
        ? (qualifyingAction(before, qualifying) ?? safeAction(before))
        : safeAction(before, PRESERVE_SPACES);
    } else if (!seen.below) {
      action = qualifyingAction(before, qualifying) ?? safeAction(before);
    } else {
      action = safeAction(before);
    }
    assert.ok(action, `no legal action at round ${before.public.round}`);
    const [space, detail] = action;
    const usedQualifying = qualifying.includes(space);
    const expectedVegetable = active === 0 && qualifying.length > 0 && !usedQualifying
      ? vegetableBefore + 1
      : vegetableBefore;

    view = await api("/api/play", {space, detail: detail ?? "None"});
    const vegetableAfter = view.public.players[0].supply.vegetable;
    assert.ok(view.public.players[0].played_cards.includes("B161"),
      "B161 remains in the owner's played area");
    assert.equal(vegetableAfter, expectedVegetable,
      `B161 boundary mismatch: active=${active} space=${space} ` +
      `qualifying=${JSON.stringify(qualifying)} piles=${JSON.stringify(pilesBefore)} ` +
      `round=${before.public.round} used=${JSON.stringify(before.public.used ?? [])}`);

    if (active !== 0) {
      seen.opponent = true;
    } else if (qualifying.length > 0 && !usedQualifying && vegetableAfter === vegetableBefore + 1) {
      seen.positive = true;
      if (qualifying.length >= 2) seen.multipleOnce = true;
    } else if (qualifying.length >= 2 && usedQualifying && vegetableAfter === vegetableBefore) {
      seen.usedOneOfMultiple = true;
    } else if (qualifying.length === 0 && vegetableAfter === vegetableBefore) {
      seen.below = true;
    }
  }

  assert.deepEqual(seen, {
    harvest: true,
    opponent: true,
    positive: true,
    multipleOnce: true,
    usedOneOfMultiple: true,
    below: true,
  }, `not all B161 boundaries were reached through ordinary play: ${JSON.stringify(seen)}`);

  if (view.harvest) view = await finishHarvest(api, view);
  const vegetableAtSave = view.public.players[0].supply.vegetable;
  const accumulationsAtSave = {...(view.public.accumulations ?? {})};
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B161"),
      "B161 is still played after canonical save/load");
    assert.equal(loaded.public.players[0].supply.vegetable, vegetableAtSave,
      "save -> load preserves the B161 vegetable balance");
    assert.deepEqual(loaded.public.accumulations, accumulationsAtSave,
      "save -> load preserves the standing accumulations");
  });
  assert.deepEqual(errors, []);
});
