"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

// E092 村医者 (Field Doctor): once per game, with exactly 2 rooms surrounded
// by 4 fields, may use Family Growth with room. Stays in the played area.
test("E092: 2 rooms surrounded by 4 fields enable family growth without a third room", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E092", "E2E_SETUP_E092"],
    definitions: {E2E_SETUP_E092: richOccupation("E2E_SETUP_E092")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E092", "E092");
  view = await playOccupation(ctx, "E092");
  assert.ok(view.public.players[0].played_cards.includes("E092"));
  for (const cell of [1, 6, 11, 10]) {
    view = await driveQuiet(api, view,
      v => v.legal.includes("farmland") && v.public.active_player === 0 &&
        v.public.workers_placed[0] < v.public.work_quota[0]);
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  }
  assert.equal(view.public.players[0].farm.filter(c => c.tile && c.tile.Field !== undefined).length, 4);
  view = await driveQuiet(api, view,
    v => v.legal.includes("family_growth_with_room") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  const familyBefore = view.public.players[0].family;
  assert.equal(view.public.players[0].farm.filter(c => c.tile === "Room").length, 2);
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(view.public.players[0].family, familyBefore + 1,
    "E092 grows the family with only 2 rooms and 4 surrounding fields");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E092"));
    assert.equal(loaded.public.players[0].family, familyBefore + 1);
  });
  assert.deepEqual(errors, []);
});
