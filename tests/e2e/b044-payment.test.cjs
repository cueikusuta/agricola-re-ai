"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const cardId = "B044";
const resources = ["day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank", "forest", "copse"];
const harvestRounds = [4, 7, 9, 11, 13, 14];
const sum = values => values.reduce((a, b) => a + b, 0);
const ready = (view, space) => !view.harvest && !view.decision && view.legal.includes(space) &&
  !(harvestRounds.includes(view.public.round) && sum(view.public.workers_placed) + 1 === sum(view.public.work_quota));
const funded = view => view.public.players[0].supply.wood >= 1 && view.public.players[0].supply.clay >= 1;

test("B044: ordinary minor purchases and growth offer and charge the selected material", { timeout: 120000 }, async t => {
  const executablePath = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser({ ...(executablePath ? { executablePath } : { channel: "chrome" }), headless: true });
  const page = await browser.newPage({ locale: "ja-JP", viewport: { width: 390, height: 844 } });

  async function post(path, data) {
    const response = await page.request.post(new URL(path, origin).href, { data });
    assert.ok(response.ok(), await response.text());
    return response.json();
  }
  async function uiPost(path, act) {
    const [response] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
      act(),
    ]);
    assert.ok(response.ok(), await response.text());
    const result = await response.json();
    await page.waitForFunction(() => !busy);
    return { result, request: path === "/api/play" ? response.request().postDataJSON() : null };
  }
  const save = async () => (await post("/api/save", {})).save_text;
  const load = async bytes => (await uiPost("/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "b044-payment.json", mimeType: "application/json", buffer: Buffer.from(bytes),
  }))).result;
  const play = (space, detail = "None") => post("/api/play", { space, detail });

  async function finishHarvest(view) {
    await page.reload();
    await page.waitForFunction(phase => state?.harvest?.phase === phase && !busy, view.harvest.phase);
    while (view.harvest) {
      await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定" }).click();
      view = (await uiPost("/api/harvest", () => page.locator("#confirm").click())).result;
    }
    return view;
  }

  try {
    await page.goto(origin);
    await page.waitForFunction(() => !!state && !busy);
    const standard = await post("/api/new", { players: 2, seed: 42, budget: 1, preset: "implemented" });
    const actual = standard.card_definitions.find(card => card.id === cardId);
    assert.ok(actual, "use B044 from the real two-player card pool");
    const filler = (kind, index) => ({
      id: `B044_${kind}_${index}`, kind, cost: [], points: 0,
      effects: [{ Prerequisite: { rule: { minimum_round: 14 } } }],
    });
    const card_set = { definitions: [
      actual,
      ...Array.from({ length: 14 }, (_, i) => filler("occupation", i)),
      ...Array.from({ length: 13 }, (_, i) => filler("minor_improvement", i)),
    ] };
    const reset = (seed, extra) => post("/api/new", { players: 2, seed, budget: 1, extra, card_set });

    let ordinary, ordinarySeed;
    for (let seed = 1; seed <= 32; seed++) {
      let view = await reset(seed, false);
      if (!view.hand.includes(cardId)) continue;
      const first = ["forest", "clay_pit"].find(space => view.legal.includes(space));
      if (!first) continue;
      const second = first === "forest" ? "clay_pit" : "forest";
      view = await play(first);
      if (!view.legal.includes(second)) continue;
      view = await play(second);
      if (view.public.round === 2 && funded(view) &&
          ready(view, "meeting_place") && ready(view, "major_improvement")) {
        ordinary = await save();
        ordinarySeed = seed;
        break;
      }
    }
    assert.ok(ordinary, "reach a real R2 human decision with both normal purchase actions and both tenders");

    // Build the room in the running game. Use the existing additional growth
    // space so availability does not depend on the exact revealed round card.
    async function growthSave() {
      for (const seed of new Set([ordinarySeed, ...Array.from({ length: 8 }, (_, i) => i + 1)])) {
        let view = await reset(seed, true);
        if (!view.hand.includes(cardId)) continue;
        let built = false;
        for (let steps = 0; steps < 14 && view.public.round <= 6; steps++) {
          if (view.harvest) {
            view = await finishHarvest(view);
            continue;
          }
          assert.equal(view.decision, null, "no card-specific setup decision expected");
          if (built && funded(view) && ready(view, "modest_family_growth")) return save();
          const { wood, reed, clay } = view.public.players[0].supply;
          const cells = view.detail_hints?.farm_expansion?.room_cells ?? [];
          if (!built && wood >= 5 && reed >= 2 && cells.length && view.legal.includes("farm_expansion")) {
            view = await play("farm_expansion", { Build: { rooms: [cells[0]], stables: [] } });
            built = true;
            continue;
          }
          const priorities = [
            ...(!built && reed < 2 ? ["reed_bank"] : []),
            ...(wood < (built ? 1 : 5) ? ["forest", "copse"] : []),
            ...(clay === 0 ? ["clay_pit"] : []),
            ...resources,
          ];
          const space = priorities.find(value => view.legal.includes(value));
          assert.ok(space, "ordinary setup action unavailable");
          view = await play(space);
        }
      }
      throw Error("no real funded Modest Family Growth checkpoint");
    }
    const growth = await growthSave();

    for (const [space, checkpoint, grows] of [
      ["meeting_place", ordinary, false],
      ["major_improvement", ordinary, false],
      ["modest_family_growth", growth, true],
    ]) {
      for (const [index, material] of [[0, "wood"], [1, "clay"]]) {
        await t.test(`${space}: ${material}`, async () => {
          const before = await load(checkpoint);
          assert.ok(ready(before, space) && funded(before));
          const pick = page.locator(`#actions button[data-space="${space}"]`);
          for (let pageIndex = 0; pageIndex < 8 && !await pick.isVisible(); pageIndex++) {
            const next = page.locator("#actionNav").getByRole("button", { name: "次へ", exact: true });
            if (!await next.isEnabled()) break;
            await next.click();
          }
          await pick.click();
          await page.locator("#editor").waitFor({ state: "visible" });
          if (space === "major_improvement") await page.locator("#buyKind").selectOption("minor");
          await page.locator("#minor").selectOption(cardId);
          const payment = page.locator("#coopPayment");
          await payment.waitFor({ state: "visible" });
          assert.deepEqual(await payment.locator("option").allTextContents(), ["資材を選ぶ", "木1", "レンガ1"]);
          assert.equal(await page.evaluate(() => {
            try { editorPayload(); return null; }
            catch (error) { return error.message; }
          }), "小改善の支払いを選んでください。");
          await payment.selectOption(String(index));
          const { result, request } = await uiPost("/api/play", () => page.locator("#confirm").click());
          assert.equal(request.space, space);
          assert.deepEqual(request.detail, { PlayMinorChoice: { card_id: cardId, option: index } });
          const old = before.public.players[0], owner = result.public.players[0];
          assert.ok(owner.played_cards.includes(cardId));
          assert.equal(owner.family, old.family + Number(grows));
          for (const good of ["wood", "clay"]) {
            assert.equal(owner.supply[good], old.supply[good] - Number(good === material));
          }
          for (const offset of [3, 4]) {
            const entries = owner.round_space_deliveries[before.public.round + offset];
            assert.deepEqual(entries.filter(entry => entry.card_id === cardId).map(entry => entry.payload),
              [{ good: { good: "food", amount: 2 } }]);
          }
          const resumed = await load(await save());
          assert.deepEqual(resumed.public, result.public);
          assert.deepEqual(resumed.hand, result.hand);
        });
      }
    }
  } finally {
    try { await post("/api/new", { players: 2, seed: 42, budget: 1 }); }
    finally { await browser.close(); }
  }
});
