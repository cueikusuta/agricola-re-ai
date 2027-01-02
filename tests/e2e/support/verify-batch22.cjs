"use strict";

const batch21 = require("./verify-batch21.cjs");

function richSetup22(id, extra = {}) {
  return batch21.richSetup(id, extra);
}

module.exports = {
  ...batch21,
  richSetup22,
};
