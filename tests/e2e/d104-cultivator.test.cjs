"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D104: gain 1 wood and 1 food when plowing a new field", {timeout: 120000}, async () => {
  await runCase("D104");
});
