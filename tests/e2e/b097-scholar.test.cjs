"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

// B097 学者 (Scholar): at each round start, while living in a stone house,
// pay 1 food to play an occupation or pay its normal cost to play a minor
// improvement from hand.
const b097 = {
  id: "B097",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{StartRoundPlayCardIfStoneHouse: {occupation_food_cost: 1}}],
};
// E013 石の家再建 (Stone House Reconstruction, cost 1 stone) grants an anytime
// clay->stone renovation at the normal price, used to reach the stone house.
const e013 = {
  id: "E013",
  kind: "minor_improvement",
  cost: [["stone", 1]],
  points: 1,
  effects: [{
    Anytime: {
      action: "renovate_clay_to_stone",
      allowed_windows: ["own_turn_before_work", "own_turn_after_work"],
      commit_boundary: "hard_commit_immediate",
      frequency: "unlimited",
      triggers_downstream: true,
    },
  }],
};
const filler = (kind, i) => ({
  id: `FILL_B097_${kind}_${i}`, kind, cost: [], points: 0, effects: [],
});
const card_set = {
  definitions: [
    b097, e013,
    ...Array.from({length: 13}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 13}, (_, i) => filler("minor_improvement", i)),
  ],
};
const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};
const renovate = {
  RenovateDetailed: {
    bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null,
  },
};

test("B097: a stone house round start offers the browser play choice and charges 1 food", {timeout: 120000}, async t => {
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  page.setDefaultTimeout(12000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));

  async function api(path, data) {
    const response = await page.request.post(new URL(path, base).href, {data});
    const text = await response.text();
    assert.equal(response.ok(), true, `${path}: ${text}`);
    return JSON.parse(text);
  }
  async function uiPost(path, act) {
    const [response] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
      act(),
    ]);
    const text = await response.text();
    return {ok: response.ok(), status: response.status(), text, view: response.ok() ? JSON.parse(text) : null};
  }

  let view = await api("/api/new", {players: 2, seed: 1, budget: 1, card_set});
  assert.ok(view.hand.includes("B097"));
  assert.ok(view.hand.includes("E013"));
  view = await api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: "B097"}}});
  assert.ok(view.public.players[0].played_cards.includes("B097"));

  let e013Played = false;
  for (let guard = 0; guard < 400; guard++) {
    if (view.decision?.type === "b097_play") break;
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) {
      view = view.harvest.phase === "feeding"
        ? await api("/api/harvest", {feeding: feed})
        : await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    assert.equal(view.public.finished, false, "game finished before the stone-house round start");
    const player = view.public.players[0];
    const has = id => view.legal.includes(id);
    const freeHints = view.free_action_hints || {};
    let space = null;
    let detail = "None";
    if (player.house === "wood") {
      if (player.supply.clay < 2 && has("clay_pit")) space = "clay_pit";
      else if (player.supply.reed < 1 && has("reed_bank")) space = "reed_bank";
      else if (player.supply.clay >= 2 && player.supply.reed >= 1 && has("house_redevelopment")) {
        space = "house_redevelopment";
        detail = renovate;
      }
    } else if (player.house === "clay") {
      if (!e013Played) {
        if (player.supply.stone < 1) {
          space = has("western_quarry") ? "western_quarry" : (has("eastern_quarry") ? "eastern_quarry" : null);
        } else if (has("meeting_place")) {
          space = "meeting_place";
          detail = {PlayMinor: {card_id: "E013"}};
          e013Played = true;
        }
      } else if (freeHints.e013_renovation) {
        view = await api("/api/free", {action: freeHints.e013_renovation});
        continue;
      } else if (player.supply.stone < 2 && has("western_quarry")) {
        space = "western_quarry";
      } else if (player.supply.stone < 2 && has("eastern_quarry")) {
        space = "eastern_quarry";
      } else if (player.supply.reed < 1 && has("reed_bank")) {
        space = "reed_bank";
      }
    }
    if (!space && player.supply.food < player.family * 2 + 1) {
      space = has("day_laborer") ? "day_laborer" : (has("fishing") ? "fishing" : null);
    }
    if (!space) {
      space = ["fishing", "day_laborer", "meeting_place", "grain_seeds", "farmland", "forest",
        "copse", "grove", "hollow", "clay_pit", "reed_bank", "lessons", "major_improvement"]
        .find(id => has(id));
    }
    assert.ok(space, `no legal space at round ${view.public.round}`);
    view = await api("/api/play", {space, detail});
  }
  assert.equal(view.decision?.type, "b097_play", "the stone-house round start opens the Scholar choice");
  assert.equal(view.public.players[0].house, "stone");
  const decision = view.decision;
  const chosen = decision.options.find(id => id.startsWith("FILL_B097_occupation_"));
  assert.ok(chosen, "an occupation is offered");
  const before = view.public.players[0];

  await page.goto(base);
  await page.waitForFunction(() => state?.decision?.type === "b097_play" && !busy);
  assert.match(await page.locator("#notice").textContent(), /学者/);
  assert.ok(await page.locator("#actions").getByRole("button", {name: "見送る", exact: true}).isVisible());

  const resolved = await uiPost("/api/decision", () =>
    page.locator("#actions").getByRole("button", {name: chosen, exact: true}).click());
  assert.equal(resolved.ok, true, resolved.text);
  assert.equal(resolved.view.decision, null);
  const after = resolved.view.public.players[0];
  assert.ok(after.played_cards.includes(chosen), "the chosen occupation is played");
  assert.equal(after.supply.food, before.supply.food - 1, "the occupation branch costs 1 food");
  assert.deepEqual(errors, []);
});
