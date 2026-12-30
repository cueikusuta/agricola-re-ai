"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richSetup, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D116 樹木検査人 (Tree Inspector): the card is an owner-only accumulation
// space ("wood 1") that gains 1 wood each round and is emptied when a Quarry
// action space card is newly revealed.
test("D116: the owner-only wood accumulation space is offered and usable", {
  timeout: 300000,
  todo: "Web のアクション一覧に D116 の個人累積スペース（card_action_spaces.spaces.D116）が表示されず、通常対局から使用できない",
}, async t => {
  const setup = richSetup("E2E_SETUP_D116");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D116", "E2E_SETUP_D116"],
    definitions: {E2E_SETUP_D116: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D116"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D116");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D116") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D116");
  assert.ok(owner(view).played_cards.includes("D116"));
  const round = view.public.round;
  for (let step = 0; step < 300 && view.public.round === round && !view.public.finished; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = idle(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  const offered = view.legal.some(id => /D116|tree_inspector/i.test(id));
  assert.equal(offered, true,
    "the owner-only D116 accumulation space must be offered in the Web action list");
  assert.deepEqual(errors, []);
});
