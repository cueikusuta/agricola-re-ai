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
  await ctx.page.locator("#rooms").fill(String(cell));
  await ctx.page.locator("#stables").fill("");
  const resp = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(resp.ok, true, resp.text);
  return resp.view;
}

async function buyMajorViaUi(ctx, improvement) {
  await ctx.reload();
  await ctx.openSpace("major_improvement");
  const kind = ctx.page.locator("#buyKind");
  if (await kind.count()) await kind.selectOption("major");
  await ctx.page.locator("#buy").selectOption(improvement);
  const resp = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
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
  for (let i = 0; i < 15; i++) {
    const button = ctx.page.locator(`#actions button[data-space="${space}"]`);
    if (await button.count() && await button.isVisible()) return button;
    const next = ctx.page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
    if (!(await next.count()) || !(await next.isEnabled())) break;
    await next.click();
  }
  return null;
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
