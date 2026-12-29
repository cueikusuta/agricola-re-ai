"use strict";

// Batch 1 card acceptance through the real browser UI. One real engine save is
// generated per card by `tests/card_batch1_fixtures.rs`; every card play and
// card trigger below is performed through the rendered controls.

const assert = require("node:assert/strict");
const {execFileSync} = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
const endpoint = route => new URL(route, base).href;

async function api(page, route, data = {}) {
  const response = await page.request.post(endpoint(route), {data});
  const text = await response.text();
  assert.ok(response.ok(), `${route} rejected: ${text}`);
  return JSON.parse(text);
}

async function getState(page) {
  const response = await page.request.get(endpoint("/api/state"));
  const text = await response.text();
  assert.ok(response.ok(), `/api/state rejected: ${text}`);
  return JSON.parse(text);
}

async function submit(page, route) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === route && response.request().method() === "POST");
  await page.locator("#confirm").click();
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), `${route} rejected: ${text}`);
  const view = JSON.parse(text);
  await page.waitForFunction(() => !busy);
  await page.locator("#editor").waitFor({state: "hidden"}).catch(() => {});
  return {view, payload: response.request().postDataJSON()};
}

async function clickAndRead(page, route, action) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === route && response.request().method() === "POST");
  await action();
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), `${route} rejected: ${text}`);
  const view = JSON.parse(text);
  await page.waitForFunction(() => !busy);
  return {view, payload: response.request().postDataJSON()};
}

async function openSpace(page, space) {
  const previous = page.locator("#actionNav").getByRole("button", {name: "前へ", exact: true});
  for (let i = 0; i < 12 && (await previous.count()) && (await previous.isEnabled()); i++) {
    await previous.click();
  }
  const button = page.locator(`#actions button[data-space="${space}"]`);
  for (let i = 0; i < 12 && !(await button.isVisible()); i++) {
    const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
    if (!(await next.count()) || !(await next.isEnabled())) break;
    await next.click();
  }
  assert.ok(await button.isVisible(), `space ${space} is not offered in the UI`);
  await button.click();
  await page.locator("#editor").waitFor({state: "visible"});
}

async function playSpace(page, space, fill) {
  await openSpace(page, space);
  if (fill) await fill();
  return submit(page, "/api/play");
}

async function fillPasture(page) {
  const chip = page.locator('#fields .chips button[data-kind="new"]').first();
  if (await chip.count()) {
    await chip.click();
  } else {
    await page.locator("#pastures").fill("1");
  }
  assert.notEqual(await page.locator("#pastures").inputValue(), "", "a pasture was selected");
}

test("card batch1 web acceptance", {timeout: 900000}, async t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "agricola-batch1-"));
  t.after(() => fs.rmSync(dir, {recursive: true, force: true}));
  execFileSync(
    "cargo",
    ["test", "--locked", "--test", "card_batch1_fixtures", "generate_card_batch1_fixtures", "--", "--exact"],
    {
      cwd: path.resolve(__dirname, "../.."),
      env: {...process.env, AGRICOLA_BATCH1_FIXTURE_DIR: dir},
      stdio: "inherit",
      timeout: 420000,
    },
  );
  const browser = await chromium.launch({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  async function newPage() {
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(base);
    await page.waitForFunction(() => !!state && !busy);
    return {page, errors};
  }

  async function loadFixture(page, name) {
    const engine = fs.readFileSync(path.join(dir, name + ".json"), "utf8");
    const save = `{"format":"agricola-web-save","schema_version":1,"game":${engine}}`;
    const loaded = await clickAndRead(page, "/api/load", () =>
      page.locator("#loadGame").setInputFiles({
        name: name + ".json",
        mimeType: "application/json",
        buffer: Buffer.from(save),
      }));
    return loaded.view;
  }

  await t.test("B048: choose the wood cost and trigger a wood/stone space", async () => {
    const {page, errors} = await newPage();
    try {
      const start = await loadFixture(page, "b048_wood");
      const before = start.public.players[0];
      const played = await playSpace(page, "meeting_place", async () => {
        await page.locator("#minor").selectOption("B048");
        await page.locator("#coopPayment").selectOption("0");
      });
      assert.deepEqual(played.payload.detail, {
        PlayMinorCostOption: {card_id: "B048", cost_option: 0},
      });
      let player = played.view.public.players[0];
      assert.equal(player.supply.wood, before.supply.wood - 2);
      assert.equal(played.view.public.players[0].supply.stone, 1);
      assert.equal(played.view.public.card_accumulations["0"]["B048"].food, 2);
      const pile = played.view.public.accumulations.forest;
      const used = await playSpace(page, "forest");
      player = used.view.public.players[0];
      assert.equal(player.supply.wood, before.supply.wood - 2 + pile);
      assert.equal(player.supply.food, before.supply.food + 1);
      assert.equal(used.view.public.card_accumulations["0"]["B048"].food, 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("B048: pay 1 stone and trigger a stone accumulation space", async () => {
    const {page, errors} = await newPage();
    try {
      const start = await loadFixture(page, "b048_stone");
      const before = start.public.players[0];
      const pile = start.public.accumulations.western_quarry;
      assert.equal(pile, 1);
      const played = await playSpace(page, "meeting_place", async () => {
        await page.locator("#minor").selectOption("B048");
        await page.locator("#coopPayment").selectOption("1");
      });
      assert.deepEqual(played.payload.detail, {
        PlayMinorCostOption: {card_id: "B048", cost_option: 1},
      });
      let player = played.view.public.players[0];
      assert.equal(player.supply.stone, 0);
      assert.equal(player.supply.wood, before.supply.wood);
      assert.equal(played.view.public.card_accumulations["0"]["B048"].food, 2);
      const used = await playSpace(page, "western_quarry");
      player = used.view.public.players[0];
      assert.equal(player.supply.stone, pile);
      assert.equal(used.view.public.card_accumulations["0"]["B048"].food, 4);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("B055: place 3 food and move 1 to supply from a wood space", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "b055");
      const played = await playSpace(page, "meeting_place", async () => {
        await page.locator("#minor").selectOption("B055");
      });
      assert.equal(played.view.public.card_accumulations["0"]["B055"].food, 3);
      const used = await playSpace(page, "forest");
      assert.equal(used.view.public.card_accumulations["0"]["B055"].food, 2);
      assert.equal(used.view.public.players[0].supply.food, 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("B124: gain 2 stone from a newly enclosed pasture", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "b124");
      const played = await playSpace(page, "fencing", () => fillPasture(page));
      const player = played.view.public.players[0];
      assert.equal(player.supply.stone, 2);
      assert.equal(player.supply.wood, 0);
      assert.ok(player.pastures.length >= 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("B130: pay 1 food to move the same worker from Grain Utilization to Fencing", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "b130");
      const sown = await playSpace(page, "grain_utilization", async () => {
        await page.locator("#plants").fill("2:小麦");
      });
      assert.equal(sown.view.decision?.type, "b130_fences");
      assert.match(await page.locator("#notice").textContent(), /汎農/);
      await page.locator("#b130FencesDecision").click();
      await page.locator("#editor").waitFor({state: "visible"});
      await fillPasture(page);
      const moved = await submit(page, "/api/decision");
      const player = moved.view.public.players[0];
      assert.equal(moved.view.decision, null);
      assert.equal(player.supply.wood, 0);
      assert.equal(player.supply.food, 1);
      assert.ok(player.pastures.length >= 1);
      assert.ok(moved.view.public.used.includes("fencing"));
      assert.equal(moved.view.public.used.includes("grain_utilization"), false);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("B162: exact 3 and 2 wood takes grant the bonus wood and food", async () => {
    const {page, errors} = await newPage();
    try {
      const start = await loadFixture(page, "b162");
      const forestPile = start.public.accumulations.forest;
      const grovePile = start.public.accumulations.grove;
      assert.equal(forestPile, 3);
      assert.equal(grovePile, 2);
      const forest = await playSpace(page, "forest");
      let player = forest.view.public.players[0];
      assert.equal(player.supply.wood, forestPile + 1);
      assert.equal(player.supply.food, 0);
      const grove = await playSpace(page, "grove");
      player = grove.view.public.players[0];
      assert.equal(player.supply.wood, forestPile + 1 + grovePile + 1);
      assert.equal(player.supply.food, 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("C061: exchange a remaining grain after baking for 2 food and 1 bonus point", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "c061");
      const baked = await playSpace(page, "grain_utilization", async () => {
        await page.locator("#baking").fill("fireplace2:1");
      });
      assert.equal(baked.view.decision?.type, "after_bake_bread_optional_exchange");
      assert.equal(baked.view.decision?.source_card, "C061");
      assert.match(await page.locator("#notice").textContent(), /パンを焼いた後/);
      const accepted = await clickAndRead(page, "/api/decision", () =>
        page.locator("#afterBakeExchangeAccept").click());
      assert.equal(accepted.payload.confirmed, true);
      const player = accepted.view.public.players[0];
      assert.equal(player.supply.grain, 0);
      assert.equal(player.supply.food, 4);
      assert.equal(accepted.view.standings.scores[0].categories.bonus_points, 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("C068: gain 1 vegetable when another occupation is played", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "c068");
      const played = await playSpace(page, "meeting_place", async () => {
        await page.locator("#minor").selectOption("C068");
      });
      assert.ok(played.view.public.players[0].played_cards.includes("C068"));
      assert.equal(played.view.public.players[0].supply.wood, 0);
      const occupation = await playSpace(page, "lessons", async () => {
        await page.locator("#occupation").selectOption("FIXTURE_OCC2");
      });
      const player = occupation.view.public.players[0];
      assert.equal(player.supply.vegetable, 1);
      assert.equal(player.supply.food, 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("C120: place 8 clay and move 1 clay out when storing grain", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "c120");
      const played = await playSpace(page, "lessons", async () => {
        await page.locator("#occupation").selectOption("C120");
      });
      assert.equal(played.view.public.card_accumulations["0"]["C120"].clay, 8);
      assert.equal(played.view.public.players[0].supply.food, 0);
      const grain = await playSpace(page, "grain_seeds");
      const player = grain.view.public.players[0];
      assert.equal(player.supply.grain, 1);
      assert.equal(player.supply.clay, 1);
      assert.equal(grain.view.public.card_accumulations["0"]["C120"].clay, 7);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D100: a 4-point scoring category adds a bonus point", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "d100");
      const before = await getState(page);
      assert.equal(before.standings.scores[0].categories.fields, 4);
      assert.equal(before.standings.scores[0].categories.card_bonus, 0);
      const played = await playSpace(page, "lessons", async () => {
        await page.locator("#occupation").selectOption("D100");
      });
      assert.ok(played.view.public.players[0].played_cards.includes("D100"));
      const after = await getState(page);
      assert.equal(after.standings.scores[0].categories.card_bonus, 1);
      assert.equal(after.standings.scores[0].total, before.standings.scores[0].total + 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D108: convert 1 stone into 3 food during the feeding phase", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "d108");
      const round = await playSpace(page, "fishing");
      assert.ok(round.view.harvest, "round 4 must open the harvest");
      assert.equal(round.view.harvest.phase, "feeding");
      const beforeFood = round.view.public.players[0].supply.food;
      await page.locator("#actions").getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
      await page.locator("#editor").waitFor({state: "visible"});
      assert.equal(await page.locator("#d108Exchange").count(), 1);
      await page.locator("#d108Exchange").check();
      const feeding = await submit(page, "/api/harvest");
      assert.equal(feeding.payload.feeding.d108_exchange, true);
      assert.equal(feeding.view.harvest.phase, "breeding");
      await page.locator("#actions").getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
      await page.locator("#editor").waitFor({state: "visible"});
      const done = await submit(page, "/api/harvest");
      assert.equal(done.view.harvest, null);
      const player = done.view.public.players[0];
      assert.equal(player.supply.stone, 0);
      assert.equal(player.supply.food, beforeFood + 3 - 4);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D146: taking 4 forest wood grants 1 wood and 1 food", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "d146");
      const used = await playSpace(page, "forest");
      const player = used.view.public.players[0];
      assert.equal(player.supply.wood, 5);
      assert.equal(player.supply.food, 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D165: using the Sheep Market beside the owner's worker grants 1 boar", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "d165");
      const used = await playSpace(page, "sheep_market", async () => {
        await page.locator("#discard").fill("1");
      });
      const player = used.view.public.players[0];
      assert.equal(player.pet, "boar");
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("E045: schedule 1 food on the remaining even round spaces", async () => {
    const {page, errors} = await newPage();
    try {
      await loadFixture(page, "e045");
      const played = await playSpace(page, "meeting_place", async () => {
        await page.locator("#minor").selectOption("E045");
      });
      const player = played.view.public.players[0];
      assert.equal(player.supply.wood, 0);
      assert.ok(player.played_cards.includes("E045"));
      const deliveries = player.round_space_deliveries;
      const rounds = Object.keys(deliveries).map(Number).sort((a, b) => a - b);
      assert.deepEqual(rounds, [6, 8, 10, 12, 14]);
      for (const round of rounds) {
        const entries = deliveries[String(round)];
        assert.equal(entries.length, 1);
        assert.match(JSON.stringify(entries[0]), /"food"/);
        assert.match(JSON.stringify(entries[0]), /"amount":1/);
      }
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("E056: as last in turn order, move 1 food from the card at round start", async () => {
    const {page, errors} = await newPage();
    try {
      const start = await loadFixture(page, "e056");
      assert.equal(start.public.players[0].played_cards.includes("E056"), true);
      assert.equal(start.public.card_accumulations["0"]["E056"].food, 4);
      const first = await api(page, "/api/play", {space: "forest", detail: "None"});
      const second = await api(page, "/api/play", {space: "clay_pit", detail: "None"});
      const view = (await getState(page));
      assert.equal(view.public.round, 2, "round 2 started");
      const stock = view.public.card_accumulations?.["0"]?.["E056"]?.food ?? 0;
      assert.equal(second.public.players[0].supply.food, 1, "E056 must pay the last player 1 food");
      assert.equal(stock, 3);
      assert.deepEqual(errors, []);
      assert.equal(first.public.round, 1);
    } finally {
      await page.close();
    }
  });

  await t.test("E114: building the first stable grants 1 grain", async () => {
    const {page, errors} = await newPage();
    try {
      const start = await loadFixture(page, "e114");
      const cell = start.detail_hints?.farm_expansion?.stable_cells?.[0] ?? 2;
      const played = await playSpace(page, "farm_expansion", async () => {
        await page.locator("#stables").fill(String(cell));
      });
      const player = played.view.public.players[0];
      assert.equal(player.supply.grain, 1);
      assert.equal(player.supply.wood, 0);
      assert.equal(player.farm[cell].stable, true);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });
});
