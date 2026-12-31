"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D105: gain 1 food on the clay pit and 1 grain on a stone quarry", {timeout: 120000}, async () => {
  await runCase("D105");
});
