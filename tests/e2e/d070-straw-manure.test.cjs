"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch20.cjs");
const {openHarvestEditor, reachFeeding} = require("./support/verify-batch15.cjs");

test("D070: Straw Manure lets the owner pay 1 grain to put vegetables on up to 2 vegetable fields", {
  timeout: 300000,
  todo: "収穫エディタに D070（わら肥料）の任意支払いと野菜配置を指定する UI が無く、選択できない",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D070", {
    food: 24, grain: 3, vegetable: 2,
  }, [
    {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
    {OnPlaySowCrop: {crop: "vegetable", max_fields: 2}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D070", "E2E_SETUP_D070"],
    definitions: {E2E_SETUP_D070: setup},
  });
  const {api, page, errors} = ctx;
  const choose = filler(["lessons", "meeting_place"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D070");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D070") && !v.decision && !v.harvest,
    choose, 400);
  view = await playMinor(ctx, "D070");
  assert.ok(view.public.players[0].played_cards.includes("D070"));
  view = await reachFeeding(api, view, choose);
  const editor = await openHarvestEditor(page);
  const text = await editor.textContent();
  assert.match(text, /D070|わら肥料/, "the harvest editor must offer D070's straw-manure choice");
  assert.deepEqual(errors, []);
});
