"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D043: place 0/1/2/3 food on the next four round spaces", {timeout: 120000}, async () => {
  await runCase("D043");
});
