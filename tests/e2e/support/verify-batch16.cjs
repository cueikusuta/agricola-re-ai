"use strict";

const assert = require("node:assert/strict");
const batch12 = require("./verify-batch12.cjs");

const QUIET_SPACES = [
  "day_laborer", "fishing", "reed_bank", "clay_pit", "grain_seeds",
  "forest", "copse", "grove", "hollow", "resource_market",
];

function quietPick(view) {
  const space = QUIET_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function nextRound(api, view, choose = quietPick) {
  const round = view.public.round;
  let current = view;
  for (let step = 0; step < 160 && current.public.round === round; step++) {
    assert.equal(current.decision, null, "no decision interrupts the quiet round");
    if (current.harvest) { current = await batch12.finishHarvest(api, current); continue; }
    const action = choose(current);
    assert.ok(action, `no quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(current.public.round > round, "the game advanced to the next round");
  return current;
}

function emptyCell(view) {
  return view.public.players[0].farm.findIndex(cell => cell.tile === "Empty");
}

function isField(cell) {
  return cell.tile === "Field" ||
    (cell.tile && typeof cell.tile === "object" && Object.prototype.hasOwnProperty.call(cell.tile, "Field"));
}

function fieldCount(player) {
  return player.farm.filter(isField).length;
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

module.exports = {
  ...batch12,
  QUIET_SPACES,
  quietPick,
  nextRound,
  emptyCell,
  fieldCount,
  isField,
  animalCount,
};
