"use strict";

const assert = require("node:assert/strict");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./verify-batch7.cjs");
const {BASE} = require("./verify-batch2.cjs");

async function readGame(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return JSON.parse(saved.save_text).game;
}

function chooseAvoiding(spaces) {
  return view => {
    const space = ["clay_pit", "reed_bank", "hollow", "resource_market", "meeting_place",
      "day_laborer", "fishing", "farmland", "copse", "grove"].find(id => !spaces.includes(id) && view.legal.includes(id));
    if (!space) return null;
    if (space === "farmland") {
      const cell = view.public.players[0].farm.findIndex(item => item.tile === "Empty");
      return cell >= 0 ? ["farmland", {Plow: {cell}}] : null;
    }
    return [space, "None"];
  };
}

async function growSecondWorker(ctx, view) {
  const {api} = ctx;
  let current = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0,
    idle);
  const roomCell = current.detail_hints.farm_expansion.room_cells[0];
  current = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [roomCell], stables: []}},
  });
  current = await driveUntil(api, current,
    v => v.legal.includes("family_growth_with_room") && v.public.workers_placed[0] === 0 && !v.decision,
    idle);
  current = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  const round = current.public.round;
  current = await driveUntil(api, current, v => v.public.round > round && !v.decision, idle, 400);
  assert.ok(current.public.players[0].family >= 2, "the family grew to two workers");
  return current;
}

async function playOccupationAt(ctx, cardId, space = "lessons") {
  return playOccupation(ctx, cardId, space);
}

module.exports = {
  BASE,
  chooseAvoiding,
  driveUntil,
  finishHarvest,
  growSecondWorker,
  idle,
  playMinor,
  playOccupation,
  playOccupationAt,
  readGame,
  safe,
  saveReload,
  setupOccupation,
  start,
};
