"use strict";

const batch23 = require("./verify-batch23.cjs");

const SAFE_SPACES = ["clay_pit", "reed_bank", "fishing", "day_laborer", "traveling_players"];
const RENOVATE = {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}};

async function driveQuiet(api, view, done, choose, maxSteps = 1500) {
  let cur = view;
  for (let i = 0; i < maxSteps; i++) {
    if (done(cur)) return cur;
    if (cur.harvest) {
      cur = await batch23.finishHarvest(api, cur);
      continue;
    }
    if (cur.public.finished) throw new Error("the game finished before the requested state");
    if (cur.decision) {
      throw new Error(`unexpected decision ${cur.decision.type} at round ${cur.public.round}`);
    }
    const action = (choose && choose(cur)) ||
      (() => {
        const space = SAFE_SPACES.find(id => cur.legal.includes(id));
        return space ? [space, "None"] : null;
      })() ||
      batch23.idle(cur);
    if (!action) throw new Error(`no quiet action at round ${cur.public.round}`);
    cur = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("driveQuiet did not reach the requested state");
}

async function openHand(ctx, setupId, card) {
  const {api} = ctx;
  let view = await batch23.driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest &&
      v.hand.includes(setupId),
    batch23.idle, 400);
  view = await batch23.playOccupation(ctx, setupId);
  view = await batch23.driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes(card) &&
      v.public.workers_placed[0] === 0,
    batch23.idle, 800);
  return view;
}

module.exports = {
  ...batch23,
  RENOVATE,
  SAFE_SPACES,
  driveQuiet,
  openHand,
};
