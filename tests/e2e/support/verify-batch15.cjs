"use strict";

const assert = require("node:assert/strict");
const batch12 = require("./verify-batch12.cjs");

async function reachFeeding(api, view, choose, maxSteps = 600) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.decision) {
      throw new Error(`unexpected decision ${current.decision.type} at round ${current.public.round}`);
    }
    if (current.harvest) {
      if (current.harvest.phase === "feeding") return current;
      current = await batch12.finishHarvest(api, current);
      continue;
    }
    if (current.public.finished) break;
    const action = choose(current);
    assert.ok(action, `no quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  throw new Error("feeding phase was not reached");
}

async function openHarvestEditor(page) {
  await page.reload();
  await page.waitForFunction(() => state?.harvest?.phase === "feeding" && !busy);
  const opened = await page.evaluate(() => new Promise(resolve => {
    const started = performance.now();
    const tick = () => {
      const button = [...document.querySelectorAll("#actions button")]
        .find(candidate => candidate.textContent.trim() === "収穫の詳細を指定");
      if (button) {
        button.click();
        resolve(document.querySelector("#editor").open);
        return;
      }
      if (performance.now() - started > 12000) return resolve(false);
      setTimeout(tick, 5);
    };
    tick();
  }));
  assert.ok(opened, "the harvest detail editor should open");
  return page.locator("#editor");
}

async function confirmHarvestUi(page) {
  const [response] = await Promise.all([
    page.waitForResponse(r => r.request().method() === "POST" &&
      new URL(r.url()).pathname === "/api/harvest"),
    page.evaluate(() => document.querySelector("#confirm").click()),
  ]);
  const text = await response.text();
  return {ok: response.ok(), status: response.status(), text, view: response.ok() ? JSON.parse(text) : null};
}

const {track} = require("./e2e-helper-probe.cjs");

module.exports = {
  ...batch12,
  confirmHarvestUi: track("b15.confirmHarvestUi", confirmHarvestUi),
  openHarvestEditor: track("b15.openHarvestEditor", openHarvestEditor),
  reachFeeding,
};
