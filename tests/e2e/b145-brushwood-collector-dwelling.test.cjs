"use strict";

const {test} = require("node:test");
const {planCase, startSession} = require("./support/b145-brushwood.cjs");

test("B145: D002 dwelling plan payment, cancellation and decline", async t => {
  const run = await startSession(t);

  for (const [name, last, pick] of [
    ["d002", false, "wood"],
    ["d002last", true, "wood"],
    ["d002both", true, "wood"],
    ["d002both", true, "renovate"],
    ["d002both", true, "decline"],
  ]) {
    await run(name + " " + pick, name, async (page, v, save0) => {
      await planCase(page, v, save0, {artist: false, last, pick});
    });
  }
});
