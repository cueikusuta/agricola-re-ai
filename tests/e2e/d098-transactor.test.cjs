"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, finishHarvest, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

const BUILDING_KIND = {
  forest: "wood", copse: "wood", grove: "wood",
  clay_pit: "clay", reed_bank: "reed",
  western_quarry: "stone", eastern_quarry: "stone",
};

test("D098: Transactor collects all building resources on the board before the final harvest", {
  timeout: 480000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D098");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D098", "E2E_SETUP_D098"],
    definitions: {E2E_SETUP_D098: setup},
  });
  const {api, errors} = ctx;
  const safe = filler([
    "lessons", "meeting_place", "forest", "copse", "grove", "clay_pit",
    "reed_bank", "hollow", "resource_market", "western_quarry", "eastern_quarry",
  ]);
  let view = await playOccupation(ctx, "E2E_SETUP_D098");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.round >= 2 && v.hand.includes("D098") && !v.decision && !v.harvest,
    safe, 800);
  view = await playOccupation(ctx, "D098");
  assert.ok(view.public.players[0].played_cards.includes("D098"));
  view = await driveUntil(api, view, v => v.public.round === 14, safe, 2500);
  assert.equal(view.public.round, 14);
  let current = view;
  for (let step = 0; step < 100 && !current.harvest; step++) {
    assert.equal(current.decision ?? null, null, "no decision before the final harvest");
    assert.equal(current.public.finished, false, "the game is not finished before the final harvest");
    const action = safe(current);
    assert.ok(action, `no safe filler action at round 14 for player ${current.public.active_player}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(current.harvest, "the final harvest begins");
  const board = JSON.parse(JSON.stringify(current.public.accumulations ?? {}));
  const expected = {wood: 0, clay: 0, reed: 0, stone: 0};
  for (const [space, amount] of Object.entries(board)) {
    if (BUILDING_KIND[space]) expected[BUILDING_KIND[space]] += amount;
  }
  assert.ok(expected.wood + expected.clay + expected.reed + expected.stone > 0,
    "building resources remain on the board before the final harvest");
  const before = {...current.public.players[0].supply};
  view = await finishHarvest(api, current);
  const after = view.public.players[0];
  for (const good of ["wood", "clay", "reed", "stone"]) {
    assert.equal(after.supply[good], before[good] + expected[good],
      `D098 collects all ${good} from the board before the final harvest`);
  }
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D098"));
    for (const good of ["wood", "clay", "reed", "stone"]) {
      assert.equal(loaded.public.players[0].supply[good], after.supply[good]);
    }
  });
  assert.deepEqual(errors, []);
});
