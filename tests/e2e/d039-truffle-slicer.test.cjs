"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, start,
} = require("./support/verify-batch21.cjs");

// D039 トリュフスライサー (Truffle Slicer): after using a wood accumulation
// space while owning at least 1 wild boar, may pay 1 food for 1 bonus point.
test("D039: a wood space use offers the optional 1 food for 1 bonus point", {
  timeout: 300000,
  todo: "木材累積スペース使用時の SpendResource 任意オファーが Web で提示されず decision null のまま（D039 の食料1→ボーナス1点を購入できない）",
}, async t => {
  const setup = richSetup("E2E_SETUP_D039");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D039", "E2E_SETUP_D039"],
    definitions: {E2E_SETUP_D039: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D039"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D039");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 600);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("pig_market") &&
      (v.public.animal_accumulations?.pig_market ?? 0) >= 1 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    idle, 600);
  view = await api("/api/play", {
    space: "pig_market",
    detail: {Animals: {animal: "boar", to_pastures: [[0, 1]], to_stables: [], pet: false, cook: 0, discard: 0, to_cards: []}},
  });
  assert.equal(view.public.players[0].pastures[0].quantity, 1, "the owner holds a boar");
  view = await driveUntil(api, view,
    v => v.public.round >= 8 && v.legal.includes("meeting_place") &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("D039"),
    idle, 1600);
  view = await playMinor(ctx, "D039");
  assert.ok(view.public.players[0].played_cards.includes("D039"));
  view = await driveUntil(api, view,
    v => v.legal.includes("forest") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 600);
  const before = view.public.players[0].supply.food;
  view = await api("/api/play", {space: "forest", detail: "None"});
  assert.equal(view.decision?.type, "spend_resource",
    "the optional Truffle Slicer purchase is presented after a wood space use");
  assert.equal(view.decision.source_card, "D039");
  const resolved = await ctx.uiPost("/api/decision",
    () => ctx.page.locator("#spendResourceOption_0").click());
  assert.equal(resolved.ok, true, resolved.text);
  assert.equal(resolved.view.public.players[0].supply.food, before - 1, "1 food is paid");
  assert.deepEqual(errors, []);
});
