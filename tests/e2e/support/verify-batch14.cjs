"use strict";

const assert = require("node:assert/strict");
const batch13 = require("./verify-batch13.cjs");

const {driveUntil} = batch13;

const PICK_SPACES = [
  "fishing", "day_laborer", "grain_seeds", "reed_bank", "clay_pit", "hollow",
  "copse", "grove", "forest", "traveling_players",
];

// A filler action for turn pacing that never touches the spaces a scenario
// under test needs (Lessons, Meeting Place, the round cards and the markets).
function pick(view) {
  const space = PICK_SPACES.find(id => view.legal.includes(id));
  if (space) return [space, "None"];
  if (view.legal.includes("resource_market")) {
    return view.public.players.length === 3
      ? ["resource_market", {MarketChoice: "wood"}]
      : ["resource_market", "None"];
  }
  return null;
}

async function readGame(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return JSON.parse(saved.save_text).game;
}

async function neighborHand(ctx, seat = 1) {
  const game = await readGame(ctx);
  return game.cards.hands[seat];
}

function fields(player) {
  return player.farm.filter(cell => cell.tile && typeof cell.tile === "object" && cell.tile.Field);
}

function fieldCells(player) {
  return player.farm
    .map((cell, index) => (cell.tile && typeof cell.tile === "object" && cell.tile.Field ? index : -1))
    .filter(index => index >= 0);
}

function emptyCells(player) {
  return player.farm
    .map((cell, index) => (cell.tile === "Empty" && !cell.stable ? index : -1))
    .filter(index => index >= 0);
}

function animalCount(player, species) {
  let count = 0;
  for (const pasture of player.pastures || []) {
    if (pasture.animal === species) count += pasture.quantity;
  }
  for (const cell of player.farm || []) {
    if (cell.stable_animal === species) count += 1;
  }
  if (player.pet === species) count += 1;
  for (const holding of player.card_animal_holdings || []) {
    for (const animal of holding.animals || []) {
      if (animal === species) count += 1;
    }
  }
  return count;
}

async function finishTurnsUntilHarvest(ctx, view, maxSteps = 900, stop = current => current.harvest) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (stop(current)) return current;
    assert.equal(current.decision ?? null, null, `unexpected decision ${current.decision?.type}`);
    assert.equal(current.public.finished, false, "game finished before the harvest");
    const action = pick(current);
    assert.ok(action, `no filler action at round ${current.public.round}`);
    current = await ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("harvest did not start within the step budget");
}

async function driveQuiet(ctx, view, done, maxSteps = 600) {
  return driveUntil(ctx.api, view, done, pick, maxSteps);
}

module.exports = {
  ...batch13,
  animalCount,
  driveQuiet,
  emptyCells,
  fieldCells,
  fields,
  finishTurnsUntilHarvest,
  neighborHand,
  pick,
  readGame,
};
