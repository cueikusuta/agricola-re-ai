"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  confirmHarvestUi, driveUntil, openHarvestEditor, playMinor, playOccupation, reachFeeding,
  safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch15.cjs");

test("C055: Studio offers to turn wood or clay into 2 food or stone into 3 food in the feeding phase", {
  timeout: 240000,
  todo: "the Web feeding form has no control for C055's wood/clay/stone conversion; the harvest plan never sends c055_convert",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C055", {food: 20, clay: 3, reed: 3, wood: 2, stone: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C055", "E2E_SETUP_C055"],
    definitions: {E2E_SETUP_C055: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C055");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe, 400);
  view = await playMinor(ctx, "C055");
  assert.ok(view.public.players[0].played_cards.includes("C055"));

  view = await reachFeeding(api, view, safe);
  const editor = await openHarvestEditor(page);
  const text = await editor.textContent();
  assert.match(text, /C055|アトリエ/, "the feeding form must offer C055's cooking conversions");
  const before = view.public.players[0].supply;
  const confirmed = await confirmHarvestUi(page);
  assert.equal(confirmed.ok, true, confirmed.text);
  const after = confirmed.view.public.players[0].supply;
  assert.notDeepEqual({wood: after.wood, food: after.food}, {wood: before.wood, food: before.food},
    "C055 converts one resource into food");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C055"));
  });
  assert.deepEqual(errors, []);
});
