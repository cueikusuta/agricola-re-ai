"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D118: place 6 wood and take 1 on each card played", {timeout: 120000}, async () => {
  await runCase("D118");
});
