"use strict";

const assert = require("node:assert/strict");
const batch2 = require("./verify-batch2.cjs");
const {setupOccupation} = require("./verify.cjs");

const FEED = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
  extra_crafting: [],
};

const IDLE_SPACES = [
  "forest", "clay_pit", "reed_bank", "hollow", "farmland", "resource_market",
  "meeting_place", "copse", "grove", "day_laborer", "fishing", "grain_seeds",
  "traveling_players", "sheep_market",
];

const SAFE_SPACES = [
  "forest", "clay_pit", "reed_bank", "hollow", "farmland", "resource_market",
  "meeting_place", "copse", "grove",
];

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

async function finishHarvest(api, view) {
  let current = view;
  while (current.harvest) {
    const stage = typeof current.harvest.decision_id === "number"
      ? {decision_id: current.harvest.decision_id, cube_cutter: true}
      : {};
    if (current.harvest.phase === "feeding") {
      current = await api("/api/harvest", {...stage, feeding: FEED});
    } else if (current.harvest.phase === "breeding") {
      const player = current.public.players[0];
      const births = ["sheep", "boar", "cattle"]
        .filter(species => animalCount(player, species) >= 2)
        .map(species => ({species, destination: "Discard"}));
      current = await api("/api/harvest", {...stage, breeding: {births}});
    } else {
      throw new Error(`unexpected harvest phase ${current.harvest.phase}`);
    }
  }
  return current;
}

function idle(view) {
  const space = IDLE_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

function safe(view) {
  const space = SAFE_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function driveUntil(api, view, done, choose = idle, maxSteps = 600) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.decision) {
      throw new Error(`unexpected decision ${current.decision.type} at round ${current.public.round}: ${JSON.stringify(current.decision)}`);
    }
    if (current.harvest) {
      current = await finishHarvest(api, current);
      continue;
    }
    if (current.public.finished) return current;
    if (done(current)) return current;
    const action = choose(current);
    assert.ok(action, `no setup action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("driveUntil did not reach the requested state");
}

async function playOccupationWhenReady(ctx, view, cardId, choose = safe) {
  let current = view;
  for (let step = 0; step < 600; step++) {
    if (current.decision) {
      throw new Error(`unexpected decision ${current.decision.type} at round ${current.public.round}: ${JSON.stringify(current.decision)}`);
    }
    if (current.harvest) {
      current = await finishHarvest(ctx.api, current);
      continue;
    }
    assert.equal(current.public.finished, false, `game finished before playing ${cardId}`);
    const space = ["lessons", "extra_lessons"].find(id => current.legal.includes(id));
    if (space && current.hand.includes(cardId)) {
      return batch2.playOccupation(ctx, cardId, space);
    }
    const action = choose(current);
    assert.ok(action, `no setup action at round ${current.public.round}`);
    current = await ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error(`could not play ${cardId}`);
}

module.exports = {
  ...batch2,
  FEED,
  IDLE_SPACES,
  SAFE_SPACES,
  animalCount,
  driveUntil,
  finishHarvest,
  idle,
  playOccupationWhenReady,
  safe,
  setupOccupation,
};
