"use strict";

const {setupOccupation} = require("./verify-batch17.cjs");

function richSetup(id, extra = {}) {
  return setupOccupation(id, {
    food: 25, wood: 10, clay: 10, reed: 10, stone: 10, grain: 3, vegetable: 2, ...extra,
  });
}

function plainOccupation(id) {
  return {id, kind: "occupation", cost: [], points: 0, effects: []};
}

function woodOnAccumulations(view) {
  const accum = view.public.accumulations || {};
  return ["forest", "copse", "grove"].reduce((sum, id) => sum + (accum[id] || 0), 0);
}

module.exports = {richSetup, plainOccupation, woodOnAccumulations};
