"use strict";

const batch12 = require("./verify-batch12.cjs");

const quietSpaces = ["fishing", "day_laborer", "grain_seeds", "reed_bank", "clay_pit", "hollow"];

function quietExcept(avoid = []) {
  return view => {
    const space = quietSpaces.find(id => !avoid.includes(id) && view.legal.includes(id));
    return space ? [space, "None"] : null;
  };
}

function quiet(view) {
  const space = quietSpaces.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function acceptAfterWorker(page) {
  assertVisible(await page.locator("#afterWorkerOptionalAccept").isVisible());
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
    page.locator("#afterWorkerOptionalAccept").click(),
  ]);
  return response;
}

async function declineAfterWorker(page) {
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST"),
    page.locator("#afterWorkerOptionalDecline").click(),
  ]);
  return response;
}

function assertVisible(ok) {
  if (!ok) throw new Error("expected the optional after-worker choice to be visible");
}

module.exports = {
  ...batch12,
  acceptAfterWorker,
  declineAfterWorker,
  quiet,
  quietExcept,
};
