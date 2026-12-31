"use strict";

// The E2E web server serves one game session per process, and one worker runs
// many test files against that same server. A pending decision left behind by
// an earlier file used to make the next file's /api/draft/new fail with 400.
// This pins both halves of the contract: the session really does carry a
// pending decision into the next request, and resetSession() ends that
// dependency before a file starts.
const {test} = require("node:test");
const assert = require("node:assert/strict");
const {base, resetSession} = require("./support/session.cjs");

const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};

async function api(path, data) {
  const response = await fetch(new URL(path, base).href, {
    method: "POST",
    headers: {"content-type": "application/json"},
    body: JSON.stringify(data ?? {}),
  });
  const text = await response.text();
  let view = null;
  try {
    view = JSON.parse(text);
  } catch {
    view = null;
  }
  return {ok: response.ok(), status: response.status, text, view};
}

const filler = (kind, i) => ({id: "F_" + kind + "_" + i, kind, cost: [], points: 0, effects: []});

function cardSet(definitions) {
  return {definitions: [
    ...definitions,
    ...Array.from({length: 14}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 14}, (_, i) => filler("minor_improvement", i)),
  ]};
}

function simplified(def) {
  return {...def, cost: [], effects: (def.effects || []).filter(effect => !effect.Prerequisite)};
}

async function deal(definitions, needed) {
  for (let seed = 1; seed <= 20; seed++) {
    const result = await api("/api/new", {players: 2, seed, budget: 1, card_set: cardSet(definitions)});
    assert.equal(result.ok, true, result.text);
    if (needed.every(id => result.view.hand.includes(id))) return result.view;
  }
  throw new Error("no seed dealt " + needed.join(", "));
}

async function play(view, space, detail) {
  let result = await api("/api/play", {space, detail: detail ?? "None"});
  assert.equal(result.ok, true, result.text);
  view = result.view;
  while (view.harvest) {
    const request = view.harvest.phase === "feeding" ? {feeding: feed} : {breeding: {births: []}};
    result = await api("/api/harvest", request);
    assert.equal(result.ok, true, result.text);
    view = result.view;
  }
  return view;
}

const DRAFT_REQUEST = {
  mode: "draft_7_7",
  players: 2,
  seed: 1,
  pool: "implemented",
  draft_ai: "card_value",
  direction_occupation: "right",
  direction_minor: "right",
  occupation_phase_first: true,
};

test("session isolation: a leftover pending decision is cleared before the next file starts", async t => {
  t.after(async () => {
    await resetSession().catch(() => {});
  });

  await resetSession();
  const pool = await api("/api/new", {players: 2, seed: 42, budget: 1, preset: "implemented"});
  assert.equal(pool.ok, true, pool.text);
  const definitions = new Map(pool.view.card_definitions.map(card => [card.id, card]));

  const b028 = simplified(definitions.get("B028"));
  let view = await deal([b028], ["B028"]);
  view = await play(view, "meeting_place", {PlayMinor: {card_id: "B028"}});
  view = await play(view, "forest");
  assert.equal(view.decision?.type, "after_worker_occupation", "B028 opens a pending decision");

  const refused = await api("/api/draft/new", DRAFT_REQUEST);
  assert.equal(refused.ok, false, "the server refuses a draft while a decision is pending");
  assert.match(refused.text, /選択を完了/);

  await resetSession();
  const started = await api("/api/draft/new", DRAFT_REQUEST);
  assert.equal(started.ok, true, started.text);
});
