"use strict";

const assert = require("node:assert/strict");
const batch2 = require("./verify-batch2.cjs");

const SAFE_SPACES = ["day_laborer", "fishing", "traveling_players", "grain_seeds"];

const owner = view => view.public.players[0];

function safeIdle(view) {
  const space = SAFE_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

function fieldCount(player) {
  return player.farm.filter(cell => cell.tile && typeof cell.tile === "object" && cell.tile.Field !== undefined).length;
}

function roomCount(player) {
  return player.farm.filter(cell => cell.tile === "Room").length;
}

async function readSavedGame(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return JSON.parse(saved.save_text).game;
}

async function buildRoomViaUi(ctx, cell) {
  await ctx.reload();
  await ctx.openSpace("farm_expansion");
  const resp = await ctx.uiPost("/api/play", () => ctx.page.evaluate(roomCell => {
    document.querySelector("#rooms").value = String(roomCell);
    document.querySelector("#stables").value = "";
    document.querySelector("#confirm").click();
  }, cell));
  assert.equal(resp.ok, true, resp.text);
  return resp.view;
}

async function buyMajorViaUi(ctx, improvement) {
  await ctx.reload();
  await ctx.openSpace("major_improvement");
  const resp = await ctx.uiPost("/api/play", () => ctx.page.evaluate(id => {
    const kind = document.querySelector("#buyKind");
    if (kind) {
      kind.value = "major";
      kind.dispatchEvent(new Event("input", {bubbles: true}));
      kind.dispatchEvent(new Event("change", {bubbles: true}));
    }
    document.querySelector("#buy").value = id;
    document.querySelector("#confirm").click();
  }, improvement));
  assert.equal(resp.ok, true, resp.text);
  return resp.view;
}

async function advanceUntil(ctx, view, predicate, choose = safeIdle, maxSteps = 400) {
  let current = view;
  for (let i = 0; i < maxSteps; i++) {
    if (predicate(current)) return current;
    if (current.harvest) { current = await batch2.finishHarvestApi(ctx.api, current); continue; }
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

const {track} = require("./e2e-helper-probe.cjs");

module.exports = {
  ...batch2,
  advanceUntil,
  buildRoomViaUi: track("b.buildRoomViaUi", buildRoomViaUi),
  buyMajorViaUi: track("b.buyMajorViaUi", buyMajorViaUi),
  fieldCount,
  owner,
  readSavedGame,
  revealActionButton: track("b.revealActionButton", revealActionButton),
  roomCount,
  safeIdle,
};
