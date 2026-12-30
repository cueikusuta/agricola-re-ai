"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, filler, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch20.cjs");
const {openHarvestEditor, reachFeeding} = require("./support/verify-batch15.cjs");

test("D072: Stable Manure offers an extra harvest from fields equal to the unfenced stables", {
  timeout: 300000,
  todo: "収穫エディタに D072（厩舎肥料）の追加収穫フィールドが無く、選択できない",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D072", {
    food: 24, wood: 6, grain: 3, vegetable: 2,
  }, [
    {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
    {OnPlaySowCrop: {crop: "vegetable", max_fields: 2}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D072", "E2E_SETUP_D072"],
    definitions: {E2E_SETUP_D072: setup},
  });
  const {api, page, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "farm_expansion"]);
  let view = await playOccupation(ctx, "E2E_SETUP_D072");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D072") && !v.decision && !v.harvest,
    choose, 400);
  view = await playMinor(ctx, "D072");
  assert.ok(view.public.players[0].played_cards.includes("D072"));
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      (v.detail_hints?.farm_expansion?.stable_cells ?? []).length > 0 &&
      !v.decision && !v.harvest,
    choose, 500);
  const stableCell = view.detail_hints.farm_expansion.stable_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [], stables: [stableCell]}},
  });
  assert.equal(view.public.players[0].farm[stableCell].stable, true);
  view = await reachFeeding(api, view, choose);
  const editor = await openHarvestEditor(page);
  const text = await editor.textContent();
  assert.match(text, /D072|厩舎肥料/, "the harvest editor must offer D072's extra-harvest choice");
  assert.deepEqual(errors, []);
});
