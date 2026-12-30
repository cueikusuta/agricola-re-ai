"use strict";

const batch19 = require("./verify-batch19.cjs");
const batch17 = require("./verify-batch17.cjs");

function richSetup(id, extra = {}) {
  return batch17.setupOccupation(id, {
    food: 25, wood: 10, clay: 10, reed: 10, stone: 10, grain: 3, vegetable: 2, ...extra,
  });
}

module.exports = {
  ...batch17,
  ...batch19,
  richSetup,
};
