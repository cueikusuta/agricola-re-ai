"use strict";

const {test} = require("node:test");

// B161's printed condition needs an unused cumulative space holding 5+ goods.
// In the shipped 4-player board the accumulation caps never reach 5, and the
// Web save validation rejects hand-edited states, so this card stays not_run
// (no pass or fail judgement was made in the browser).
test("B161: Weakling stays not_run because a 5+ accumulation space is unreachable through normal Web play", {
  timeout: 30000,
  skip: "5+ accumulation space cannot occur in the 4-player Web game without state injection",
}, async () => {});
