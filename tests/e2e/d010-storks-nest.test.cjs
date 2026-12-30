"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, start,
} = require("./support/verify-batch17.cjs");
const {plainOccupation, richSetup} = require("./support/verify-batch19.cjs");

test("D010: Stork's Nest offers an optional family growth at round end when rooms exceed people", {
  timeout: 360000,
  todo: "帰宅フェイズの D010 任意家族増員が Web に提示されず、部屋が家族より多い状態でもラウンドを自動で通過する",
}, async t => {
  const setup = richSetup("E2E_SETUP_D010");
  const occupations = ["S1", "S2", "S3", "S4", "S5"];
  const definitions = {E2E_SETUP_D010: setup};
  for (const id of occupations) definitions[id] = plainOccupation(id);
  const ctx = await start(t, {players: 2, cardIds: ["D010", "E2E_SETUP_D010", ...occupations], definitions});
  const {api, errors} = ctx;
  let view = ctx.view;
  for (const id of ["E2E_SETUP_D010", ...occupations]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && v.hand.includes(id) && !v.decision,
      idle, 500);
    view = await playOccupation(ctx, id, "lessons");
  }
  assert.equal(view.public.players[0].played_cards.length, 6);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D010") && !v.decision,
    idle, 500);
  view = await playMinor(ctx, "D010");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [roomCell], stables: []}}});
  const rooms = view.public.players[0].farm.filter(c => c.tile === "Room").length;
  assert.ok(rooms > view.public.players[0].family, "rooms exceed people at the round end");
  const round = view.public.round;
  let offer = null;
  for (let step = 0; step < 60 && view.public.round === round; step++) {
    if (view.harvest) {
      const {finishHarvest} = require("./support/verify-batch17.cjs");
      view = await finishHarvest(api, view);
      continue;
    }
    if (view.decision) { offer = view.decision; break; }
    const action = idle(view);
    assert.ok(action, "no idle action at round " + view.public.round);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(offer?.source_card, "D010", "the returning-home family growth offer is presented");
  assert.deepEqual(errors, []);
});
