"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, isField, playMinor, playOccupation, setupOccupation, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D079: Carrot Museum gains stone per vegetable field and wood per stored vegetable at round 8 end", {
  timeout: 420000,
}, async t => {
  const initial = setupOccupation("E2E_SETUP_D079", {
    food: 25, wood: 10, clay: 10, reed: 10, stone: 10, grain: 3, vegetable: 2,
  }, [
    {OnPlayPlowField: {fields: 1, adjacent: false, vegetable_only: false}},
  ]);
  const sow = {
    id: "E2E_SOW_D079",
    kind: "occupation",
    cost: [],
    points: 0,
    effects: [
      {OnPlayGain: {good: "vegetable", amount: 2}},
      {OnPlaySowCrop: {crop: "vegetable", max_fields: 1}},
    ],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D079", "E2E_SETUP_D079", "E2E_SOW_D079"],
    definitions: {E2E_SETUP_D079: initial, E2E_SOW_D079: sow},
  });
  const {api, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "resource_market"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D079");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D079") && !v.decision && !v.harvest,
    choose, 500);
  view = await playMinor(ctx, "D079");
  assert.ok(view.public.players[0].played_cards.includes("D079"));
  view = await driveUntil(api, view,
    v => v.public.round === 8 && v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("E2E_SOW_D079") && !v.decision && !v.harvest,
    choose, 1200);
  view = await playOccupation(ctx, "E2E_SOW_D079");
  let owner = view.public.players[0];
  const vegetableFields = owner.farm.filter(cell =>
    isField(cell) && cell.tile.Field.crop === "vegetable").length;
  assert.ok(vegetableFields >= 1, "a vegetable field is sown in round 8");
  const noStoneWood = filler([
    "lessons", "meeting_place", "forest", "copse", "grove", "hollow", "resource_market",
  ]);
  let current = view;
  let last = null;
  for (let step = 0; step < 200 && current.public.round === 8; step++) {
    assert.equal(current.decision ?? null, null, "no decision interrupts round 8");
    assert.equal(current.harvest ?? null, null, "round 8 has no harvest");
    const p = current.public.players[0];
    last = {
      stone: p.supply.stone,
      wood: p.supply.wood,
      vegetables: p.supply.vegetable,
      vegetableFields: p.farm.filter(cell =>
        isField(cell) && cell.tile.Field.crop === "vegetable").length,
    };
    const action = noStoneWood(current);
    assert.ok(action, `no filler action at round 8 for player ${current.public.active_player}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(current.public.round, 9, "round 8 ends");
  assert.equal(last.vegetableFields, vegetableFields);
  owner = current.public.players[0];
  assert.equal(owner.supply.stone - last.stone, last.vegetableFields,
    "round 8 end grants 1 stone per vegetable field");
  assert.equal(owner.supply.wood - last.wood, last.vegetables,
    "round 8 end grants 1 wood per vegetable in stock");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D079"));
    assert.equal(loaded.public.players[0].supply.stone, owner.supply.stone);
    assert.equal(loaded.public.players[0].supply.wood, owner.supply.wood);
  });
  assert.deepEqual(errors, []);
});
