"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D109: gain 1 wood on play and 2 food on Grain Utilization", {timeout: 120000}, async () => {
  await runCase("D109");
});
