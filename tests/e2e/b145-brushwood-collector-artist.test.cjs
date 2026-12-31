"use strict";

const {test} = require("node:test");
const {planCase, startSession} = require("./support/b145-brushwood.cjs");

test("B145: A149 artist room payment, cancellation and decline", async t => {
  const run = await startSession(t);

  for (const [name, pick] of [
    ["a149", "wood"],
    ["a149last", "mixed"],
    ["a149last", "decline"],
  ]) {
    await run(name + " " + pick, name, async (page, v, save0) => {
      await planCase(page, v, save0, {artist: true, last: name === "a149last", pick});
    });
  }
});
