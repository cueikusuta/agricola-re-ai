"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];
const farmUsed = view => owner(view).farm.every(cell => cell.tile !== "Empty" || cell.stable);

// E034 登記簿 (Land Registry): at scoring, 2 bonus points when every farmyard
// space is used.
test("E034: filling every farmyard space grants the printed 2 bonus points", {
  timeout: 500000,
}, async t => {
  const setup = richSetup("E2E_SETUP_E034", {wood: 30, reed: 24});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E034", "E2E_SETUP_E034"],
    definitions: {E2E_SETUP_E034: setup},
  });
  const {api, errors} = ctx;
  const filler = ["day_laborer", "fishing", "reed_bank", "clay_pit", "forest", "copse", "grove", "hollow"];
  let cur = ctx.view;
  const toMeeting = async (view, handCard) => {
    for (let i = 0; i < 600; i++) {
      if (view.harvest) { view = await finishHarvest(api, view); continue; }
      assert.equal(view.decision, null);
      if (view.legal.includes("meeting_place") && view.public.active_player === 0 &&
        view.public.workers_placed[0] === 0 && view.hand.includes(handCard)) {
        return view;
      }
      const id = filler.find(s => view.legal.includes(s));
      assert.ok(id, `a filler action exists at round ${view.public.round}`);
      view = await api("/api/play", {space: id, detail: "None"});
    }
    throw new Error(`meeting_place was not reached for ${handCard}`);
  };
  cur = await toMeeting(cur, "E2E_SETUP_E034");
  cur = await playOccupation(ctx, "E2E_SETUP_E034");
  const playCard = async (view, handCard) => {
    for (let i = 0; i < 600; i++) {
      if (view.harvest) { view = await finishHarvest(api, view); continue; }
      assert.equal(view.decision, null);
      if (view.legal.includes("meeting_place") && view.public.active_player === 0 &&
        view.hand.includes(handCard)) return view;
      const id = filler.find(s => view.legal.includes(s));
      assert.ok(id, `a filler action exists at round ${view.public.round}`);
      view = await api("/api/play", {space: id, detail: "None"});
    }
    throw new Error(`meeting_place was not reached for ${handCard}`);
  };
  cur = await playCard(cur, "E034");
  cur = await playMinor(ctx, "E034");
  assert.ok(owner(cur).played_cards.includes("E034"));
  assert.equal(cur.standings.scores[0].categories.card_bonus, 0, "unused spaces give no bonus yet");

  for (let i = 0; i < 2000 && !farmUsed(cur); i++) {
    if (cur.harvest) { cur = await finishHarvest(api, cur); continue; }
    if (cur.public.finished) break;
    assert.equal(cur.decision, null);
    if (cur.public.active_player === 0) {
      const legal = cur.legal;
      if (legal.includes("family_growth_with_room") && owner(cur).family < 5) {
        cur = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
        continue;
      }
      if (legal.includes("farm_expansion")) {
        const empty = owner(cur).farm.findIndex(cell => cell.tile === "Empty" && !cell.stable);
        if (empty >= 0) {
          const cells = cur.detail_hints?.farm_expansion?.room_cells ?? [];
          const affordable = Math.min(
            cells.length,
            Math.floor(owner(cur).supply.wood / 5),
            Math.floor(owner(cur).supply.reed / 2),
          );
          if (affordable >= 1) {
            cur = await api("/api/play", {
              space: "farm_expansion",
              detail: {Build: {rooms: cells.slice(0, affordable), stables: []}},
            });
            continue;
          }
          const stables = cur.detail_hints?.farm_expansion?.stable_cells ?? [];
          if (stables.length && owner(cur).supply.wood >= 2) {
            try {
              cur = await api("/api/play", {
                space: "farm_expansion",
                detail: {Build: {rooms: [], stables: [stables[0]]}},
              });
              continue;
            } catch (_) { /* fall through to other actions */ }
          }
        }
      }
      if (legal.includes("farmland")) {
        const empty = owner(cur).farm.findIndex(cell => cell.tile === "Empty" && !cell.stable);
        if (empty >= 0) {
          try {
            cur = await api("/api/play", {space: "farmland", detail: {Plow: {cell: empty}}});
            continue;
          } catch (_) { /* fall through to filler */ }
        }
      }
    }
    const id = filler.find(s => cur.legal.includes(s));
    assert.ok(id, `a legal filler action exists at round ${cur.public.round}`);
    cur = await api("/api/play", {space: id, detail: "None"});
  }
  assert.ok(farmUsed(cur), "the farmyard is fully used");
  assert.equal(cur.standings.scores[0].categories.card_bonus, 2,
    "the fully used farmyard grants 2 bonus points");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E034"));
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 2);
  });
  assert.deepEqual(errors, []);
  void idle;
});
