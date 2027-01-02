"use strict";

const assert = require("node:assert/strict");
const {openBrowser, client} = require("../optional-choice-helpers.cjs");
const batch = require("./web-card-batch.cjs");

const {dealWithCards, drive, idleAction, finishHarvestApi, owner, woodAction, BASE} = batch;

async function start(t, {players = 2, cardIds, definitions = {}}) {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ui = client(page);
  const deal = await dealWithCards(ui.api, {players, cardIds, definitions});
  await ui.reload();
  return {page, errors, ...ui, deal, view: deal.view, seed: deal.seed};
}

async function playOccupation(ctx, cardId, space = "lessons") {
  await ctx.reload();
  await ctx.openSpace(space);
  const played = await ctx.uiPost("/api/play", () => ctx.page.evaluate(id => {
    document.querySelector("#occupation").value = id;
    document.querySelector("#confirm").click();
  }, cardId));
  assert.equal(played.ok, true, played.text);
  return played.view;
}

async function playMinor(ctx, cardId, space = "meeting_place") {
  await ctx.reload();
  await ctx.openSpace(space);
  if (space === "major_improvement") {
    await ctx.page.locator("#buyKind").selectOption("minor");
  }
  const played = await ctx.uiPost("/api/play", () => ctx.page.evaluate(id => {
    document.querySelector("#minor").value = id;
    document.querySelector("#confirm").click();
  }, cardId));
  assert.equal(played.ok, true, played.text);
  return played.view;
}

async function readSave(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return JSON.parse(saved.save_text);
}

async function loadSaveText(ctx, saveText) {
  const response = await ctx.page.request.post(new URL("/api/load", BASE).href, {
    headers: {"content-type": "application/json"},
    data: saveText,
  });
  const body = await response.text();
  assert.equal(response.ok(), true, `/api/load: ${body.slice(0, 400)}`);
  const view = JSON.parse(body);
  await ctx.reload();
  return view;
}

async function saveReload(ctx, check) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  const loaded = await loadSaveText(ctx, saved.save_text);
  if (check) check(loaded);
  return loaded;
}

async function leftNeighborHand(ctx) {
  const save = await readSave(ctx);
  return save.game.cards.hands[1];
}

module.exports = {
  ...batch,
  BASE,
  dealWithCards,
  drive,
  finishHarvestApi,
  idleAction,
  leftNeighborHand,
  loadSaveText,
  openBrowser,
  owner,
  playMinor,
  playOccupation,
  readSave,
  saveReload,
  start,
  woodAction,
};
