"use strict";

const {test} = require("node:test");
const {runKindCases, startSession} = require("./support/e018-seed-almanac.cjs");

test("E018: only an explicit paid plow or decline may finish a minor play (R7, C098)", async t => {
  const page = await startSession(t);
  await runKindCases(t, page, ["R7", "C098"]);
});
