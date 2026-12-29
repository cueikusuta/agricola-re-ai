"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D122: gain 2 clay on play at Lessons", {timeout: 120000}, async () => {
  await runCase("D122");
});
