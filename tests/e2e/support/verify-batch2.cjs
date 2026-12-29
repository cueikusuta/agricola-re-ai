"use strict";

const assert = require("node:assert/strict");
const {openBrowser, client} = require("../optional-choice-helpers.cjs");
const batch = require("./web-card-batch.cjs");

const {dealWithCards, drive, idleAction, finishHarvestApi, owner, woodAction, BASE} = batch;

async function start(t, {players = 2, cardIds, definitions = {}}) {
  const {page, errors} = await openBrowser(t);
  const ui = client(page);
  const deal = await dealWithCards(ui.api, {players, cardIds, definitions});
  await ui.reload();
  return {page, errors, ...ui, deal, view: deal.view, seed: deal.seed};
}

async function playOccupation(ctx, cardId, space = "lessons") {
  await ctx.reload();
  await ctx.openSpace(space);
  await ctx.page.locator("#occupation").selectOption(cardId);
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  return played.view;
}

async function playMinor(ctx, cardId, space = "meeting_place") {
  await ctx.reload();
  await ctx.openSpace(space);
  if (space === "major_improvement") {
    await ctx.page.locator("#buyKind").selectOption("minor");
  }
  await ctx.page.locator("#minor").selectOption(cardId);
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  return played.view;
}

module.exports = {
  ...batch,
  BASE,
  dealWithCards,
  drive,
  finishHarvestApi,
  idleAction,
  openBrowser,
  owner,
  playMinor,
  playOccupation,
  start,
  woodAction,
};
