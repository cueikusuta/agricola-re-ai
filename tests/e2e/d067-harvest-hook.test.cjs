"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D067: place grain on the next three listed rounds", {timeout: 120000}, async () => {
  await runCase("D067");
});
