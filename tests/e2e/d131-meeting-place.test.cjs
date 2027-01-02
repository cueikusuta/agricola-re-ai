"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const resources = ["day_laborer", "fishing", "traveling_players", "grain_seeds", "forest", "grove",
  "copse", "reed_bank", "clay_pit", "hollow", "resource_market", "western_quarry", "eastern_quarry"];

test("D131 Meeting Place enables lower-row purchase; D117 food requires an explicit choice", async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    await page.waitForFunction(() => !!state && !busy);

    async function post(path, data) {
      const response = await page.request.post(new URL(path, base).href, { data });
      assert.equal(response.ok(), true, await response.text());
      return response.json();
    }
    async function uiPost(path, act) {
      const [response] = await Promise.all([
        page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
        act(),
      ]);
      assert.equal(response.ok(), true, await response.text());
      const result = await response.json();
      await page.waitForFunction(() => !busy);
      return result;
    }
    const save = async () => Buffer.from((await post("/api/save", {})).save_text);
    const load = buffer => uiPost("/api/load", () => page.locator("#loadGame").setInputFiles({
      name: "d131-meeting-place.json", mimeType: "application/json", buffer,
    }));
    async function finishHarvest(view) {
      await page.reload();
      await page.waitForFunction(phase => state?.harvest?.phase === phase && !busy, view.harvest.phase);
      while (view.harvest) {
        await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定" }).click();
        view = await uiPost("/api/harvest", () => page.locator("#confirm").click());
      }
      return view;
    }

    const standard = await post("/api/new", { players: 4, seed: 42, budget: 1, preset: "implemented" });
    const cards = ["D131", "D117"].map(id => standard.card_definitions.find(card => card.id === id));
    assert.ok(cards.every(Boolean), "use D131 and D117 from the actual four-player card pool");
    function filler(kind, index) {
      return {
        id: `D131_${kind}_${index}`, kind, cost: [], points: 0,
        effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
      };
    }
    const minors = Array.from({ length: 28 }, (_, i) => filler("minor_improvement", i));
    const card_set = { definitions: [
      ...cards, ...Array.from({ length: 26 }, (_, i) => filler("occupation", i)), ...minors,
    ] };
    const reset = seed => post("/api/new", { players: 4, seed, budget: 1, card_set });
    let view, seed;
    for (let candidate = 1; candidate <= 96; candidate++) {
      const start = await reset(candidate);
      if (start.hand.includes("D131") && start.hand.includes("D117") &&
          start.legal.includes("lessons") && start.detail_hints?.lessons?.occupations?.includes("D131")) {
        seed = candidate;
        view = start;
        break;
      }
    }
    assert.ok(view, "find an ordinary deal with both occupations in the human hand");
    const ordinaryMinor = minors.find(card => view.hand.includes(card.id));
    assert.ok(ordinaryMinor);
    ordinaryMinor.effects = [];
    view = await reset(seed); // unchanged IDs/seed preserve the real dealt hands
    const stone = view.public.players[0].supply.stone;
    const playOccupation = id => post("/api/play", {
      space: "lessons", detail: { PlayOccupation: { card_id: id } },
    });
    view = await playOccupation("D131");
    assert.ok(view.public.players[0].played_cards.includes("D131"));
    assert.equal(view.public.players[0].supply.stone, stone + 1);

    const total = xs => xs.reduce((a, b) => a + b, 0);
    function canChooseBoth(current) {
      const p = current.public;
      const lastHarvestWorker = [4, 7, 9, 11, 13, 14].includes(p.round) &&
        total(p.workers_placed) + 1 === total(p.work_quota);
      const options = current.detail_hints?.meeting_place?.d131_payments?.joinery ?? [];
      return current.legal.includes("meeting_place") && !lastHarvestWorker &&
        options.includes(0) && options.includes(2);
    }
    for (let step = 0; step < 24 && !canChooseBoth(view); step++) {
      if (view.harvest) {
        view = await finishHarvest(view);
        continue;
      }
      assert.equal(view.decision, null, "no auxiliary card decision expected");
      const player = view.public.players[0];
      if (!player.played_cards.includes("D117") && view.legal.includes("lessons") &&
          view.detail_hints.lessons.occupations.includes("D117")) {
        view = await playOccupation("D117");
        continue;
      }
      const wantWood = player.supply.wood < 2;
      const wantStone = player.supply.stone < 2;
      const wantFood = player.supply.food < 1;
      const priority = [
        ...(wantWood ? ["forest", "grove", "copse"] : []),
        ...(wantStone ? ["resource_market", "western_quarry", "eastern_quarry"] : []),
        ...(wantFood ? ["day_laborer", "fishing", "traveling_players"] : []),
        ...resources,
      ];
      const space = priority.find(id => view.legal.includes(id));
      assert.ok(space, "ordinary setup placement is legal");
      view = await post("/api/play", { space, detail: "None" });
    }
    assert.ok(canChooseBoth(view), "reach a legal D131 Joinery purchase with wood and food tenders");
    assert.ok(view.public.players[0].played_cards.includes("D117"));
    assert.ok(view.legal.includes("meeting_place"), "the human is ready to place at Meeting Place");
    assert.ok(view.public.players[0].supply.wood >= 2 && view.public.players[0].supply.stone >= 2 &&
      view.public.players[0].supply.food >= 1, "both tenders are actually funded");
    assert.ok(view.public.improvement_market.includes("joinery"), "Joinery is still on the board");
    const fixture = await save();
    await page.reload();
    await page.waitForFunction(() => !!state && !busy);
    async function meeting() {
      await page.locator('#actions button[data-space="meeting_place"]').click();
      await page.locator("#editor").waitFor({ state: "visible" });
    }

    for (const [tender, wood, food] of [["0", 2, 0], ["2", 0, 1]]) {
      const before = await load(fixture);
      assert.ok(before.public.improvement_market.includes("joinery"));
      await meeting();
      assert.ok(await page.locator("#minor").isVisible());
      await page.locator("#buyKind").selectOption("major");
      assert.equal(await page.locator("#minor").isVisible(), false);
      const choices = await page.locator("#d131Major option").evaluateAll(xs => xs.map(x => x.value));
      assert.ok(choices.includes("joinery") && !choices.includes("well") && !choices.includes("hearth4"));
      assert.equal(await page.locator("#mode").count(), 0, "no Fireplace exchange selector");
      await page.locator("#d131Major").selectOption("joinery");
      assert.equal(await page.locator("#d131Tender").inputValue(), "");
      await page.locator("#confirm").click();
      await page.waitForFunction(() => document.querySelector("#editorHint").textContent.includes("支払いを選んで"));
      assert.ok(await page.locator("#editor").isVisible(), "blank is not an automatic food payment");
      const unchanged = await (await page.request.get(new URL("/api/state", base).href)).json();
      assert.deepEqual(unchanged.public, before.public);
      await page.locator("#d131Tender").selectOption(tender);
      const after = await uiPost("/api/play", () => page.locator("#confirm").click());
      const a = before.public.players[0].supply, b = after.public.players[0].supply;
      assert.deepEqual([a.wood - b.wood, a.stone - b.stone, a.food - b.food], [wood, 2, food]);
      assert.ok(after.public.players[0].improvements.includes("joinery"));
      assert.ok(!after.public.improvement_market.includes("joinery"));
      // CPU placements can finish the round even when the human was not the final worker.
      const settled = after.harvest ? await finishHarvest(after) : after;
      assert.ok(settled.public.players[0].improvements.includes("joinery"));
      assert.ok(!settled.public.improvement_market.includes("joinery"));
      assert.deepEqual((await load(await save())).public, settled.public);
    }

    const before = await load(fixture);
    await meeting();
    await page.locator("#buyKind").selectOption("major");
    await page.locator("#d131Major").selectOption("joinery");
    await page.locator("#cancel").click();
    const cancelled = await (await page.request.get(new URL("/api/state", base).href)).json();
    assert.deepEqual(cancelled.public, before.public);
    await meeting();
    assert.equal(await page.locator("#buyKind").inputValue(), "minor");
    await page.locator("#minor").selectOption(ordinaryMinor.id);
    const minor = await uiPost("/api/play", () => page.locator("#confirm").click());
    assert.ok(minor.public.players[0].played_cards.includes(ordinaryMinor.id));
    assert.ok(minor.public.improvement_market.includes("joinery"));
    assert.deepEqual(minor.public.players[0].supply, before.public.players[0].supply);
    // The Hosted suite shares a server; leave no harvest choice blocking its next draft.
    if (minor.harvest) await finishHarvest(minor);
  } finally {
    await browser.close();
  }
});
