"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D120: place 1 clay on rounds 6 through 14", {timeout: 120000}, async () => {
  await runCase("D120");
});
