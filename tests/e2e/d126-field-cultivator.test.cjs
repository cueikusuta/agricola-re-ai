"use strict";

const {test} = require("node:test");
const {runCase} = require("./de-card-batch-helpers.cjs");

test("D126: load the seven-good stack on play", {timeout: 120000}, async () => {
  await runCase("D126");
});
