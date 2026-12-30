"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch20.cjs");
const {openHarvestEditor, reachFeeding} = require("./support/verify-batch15.cjs");

test("D071: Changeover offers to replace the last crop of a field after harvest", {
  timeout: 300000,
  todo: "収穫エディタに D071（植え替え）の収穫後選択 UI が無く、選択できない",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D071", {
    food: 24, grain: 3, vegetable: 2,
  }, [
    {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
    {OnPlaySowCrop: {crop: "vegetable", max_fields: 2}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D071", "E2E_SETUP_D071"],
    definitions: {E2E_SETUP_D071: setup},
  });
  const {api, page, errors} = ctx;
  const choose = filler(["lessons", "meeting_place"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D071");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D071") && !v.decision && !v.harvest,
    choose, 400);
  view = await playMinor(ctx, "D071");
  assert.ok(view.public.players[0].played_cards.includes("D071"));
  view = await reachFeeding(api, view, choose);
  const editor = await openHarvestEditor(page);
  const text = await editor.textContent();
  assert.match(text, /D071|植え替え/, "the harvest editor must offer D071's replanting choice");
  assert.deepEqual(errors, []);
});
