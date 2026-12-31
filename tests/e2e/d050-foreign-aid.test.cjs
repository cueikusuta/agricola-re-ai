"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D050: gain 6 food on play at Meeting Place", {timeout: 120000}, async () => {
  await runCase("D050");
});
