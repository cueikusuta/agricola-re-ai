"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D096: gain 2 wood on play at Lessons", {timeout: 120000}, async () => {
  await runCase("D096");
});
