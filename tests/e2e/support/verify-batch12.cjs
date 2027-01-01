"use strict";

const assert = require("node:assert/strict");
const batch11 = require("./verify-batch11.cjs");

const {driveUntil, finishHarvest, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start} = batch11;

async function readGame(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return JSON.parse(saved.save_text).game;
}

async function advanceUntil(ctx, view, predicate, choose = idle, maxSteps = 400) {
  let current = view;
  for (let i = 0; i < maxSteps; i++) {
    if (predicate(current)) return current;
    if (current.harvest) { current = await finishHarvest(ctx.api, current); continue; }
    if (current.public.finished || current.decision) return current;
    const action = choose(current);
    assert.ok(action, `no legal action at round ${current.public.round}`);
    current = await ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  return current;
}

async function revealActionButton(ctx, space) {
  const found = await ctx.page.evaluate(target => {
    const visible = element => {
      const rect = element.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0 && getComputedStyle(element).visibility !== "hidden";
    };
    for (let i = 0; i < 15; i++) {
      const button = document.querySelector(`#actions button[data-space="${target}"]`);
      if (button && visible(button)) return true;
      const next = [...document.querySelectorAll("#actionNav button")]
        .find(candidate => candidate.textContent.trim() === "次へ");
      if (!next || next.disabled) return false;
      next.click();
    }
    return false;
  }, space);
  return found ? ctx.page.locator(`#actions button[data-space="${space}"]`) : null;
}

async function playOccupationAt(ctx, cardId, space = "lessons") {
  return playOccupation(ctx, cardId, space);
}

const {track} = require("./e2e-helper-probe.cjs");

module.exports = {
  ...batch11,
  advanceUntil,
  playOccupation,
  playOccupationAt,
  readGame,
  revealActionButton: track("b12.revealActionButton", revealActionButton),
  driveUntil,
  finishHarvest,
  idle,
  playMinor,
  playOccupation,
  safe,
  saveReload,
  setupOccupation,
  start,
};
