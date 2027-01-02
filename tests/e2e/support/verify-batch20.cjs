"use strict";

const batch17 = require("./verify-batch17.cjs");

function richSetup(id, extra = {}) {
  return batch17.setupOccupation(id, {
    food: 25, wood: 10, clay: 10, reed: 10, stone: 10, grain: 3, vegetable: 2, ...extra,
  });
}

function plainOccupation(id) {
  return {id, kind: "occupation", cost: [], points: 0, effects: []};
}

function plainMinor(id) {
  return {id, kind: "minor_improvement", cost: [], points: 0, effects: []};
}

const FILLER_SPACES = [
  "forest", "copse", "grove", "hollow", "clay_pit", "reed_bank",
  "grain_seeds", "fishing", "day_laborer", "resource_market", "sheep_market",
];

function filler(avoid = []) {
  return view => {
    const space = FILLER_SPACES.find(id => !avoid.includes(id) && view.legal.includes(id));
    return space ? [space, "None"] : null;
  };
}

module.exports = {
  ...batch17,
  FILLER_SPACES,
  filler,
  plainMinor,
  plainOccupation,
  richSetup,
};
