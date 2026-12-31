"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, richSetup, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// E030 子供のおもちゃ (Child's Toy): each newborn requires 2 food at each
// harvest feeding phase instead of 1.
test("E030: the harvest feeding owes 2 food for the newborn with the card played", {
  timeout: 400000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E030", "E2E_SETUP_E030"],
    definitions: {E2E_SETUP_E030: richSetup("E2E_SETUP_E030", {wood: 24, clay: 24, reed: 24})},
  });
  const {api, errors} = ctx;
  const safe = ["day_laborer", "fishing", "reed_bank", "clay_pit", "forest", "copse", "grove", "hollow"];
  const step = async (view, pred) => {
    let cur = view;
    for (let i = 0; i < 800 && !pred(cur); i++) {
      if (cur.harvest) { cur = await finishHarvest(api, cur); continue; }
      assert.equal(cur.decision, null);
      const id = safe.find(s => cur.legal.includes(s));
      assert.ok(id, `a filler action exists at round ${cur.public.round}`);
      cur = await api("/api/play", {space: id, detail: "None"});
    }
    return cur;
  };
  let view = await step(ctx.view, v => v.legal.includes("meeting_place") &&
    v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
    v.hand.includes("E2E_SETUP_E030"));
  view = await playOccupation(ctx, "E2E_SETUP_E030");
  view = await step(view, v => v.legal.includes("meeting_place") &&
    v.public.active_player === 0 && v.hand.includes("E030") && !v.harvest);
  view = await playMinor(ctx, "E030");
  assert.ok(owner(view).played_cards.includes("E030"));
  view = await step(view, v => v.legal.includes("farm_expansion") &&
    v.public.active_player === 0 && !v.harvest &&
    (v.detail_hints?.farm_expansion?.room_cells ?? []).length >= 1);
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [view.detail_hints.farm_expansion.room_cells[0]], stables: []}},
  });
  view = await step(view, v => v.legal.includes("family_growth_with_room") &&
    v.public.active_player === 0 && !v.harvest);
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(owner(view).newborns, 1, "a newborn joined the family");
  const family = owner(view).family;

  let cur = view;
  for (let i = 0; i < 400 && !cur.harvest; i++) {
    assert.equal(cur.decision, null);
    const id = safe.find(s => cur.legal.includes(s));
    assert.ok(id, `a filler action exists at round ${cur.public.round}`);
    cur = await api("/api/play", {space: id, detail: "None"});
  }
  assert.ok(cur.harvest, "a harvest feeding phase is reached");
  const owed = cur.feeding_hints?.owed_food;
  assert.equal(owed, family * 2,
    "the newborn costs 2 food like an adult, so the whole family owes 2 per person");
  assert.deepEqual(errors, []);
});
