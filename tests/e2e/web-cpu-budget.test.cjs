"use strict";
const {test} = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;

function postTo(page, path) {
  return page.waitForResponse(response =>
    new URL(response.url()).pathname === path && response.request().method() === "POST");
}

async function save(page) {
  const response = await page.request.post(new URL("api/save", baseUrl).href, {data: {}});
  assert.equal(response.ok(), true);
  return (await response.json()).save_text;
}

test("#167: both Web CPU policies leave a replayable move and return control", async t => {
  const browser = await connectBrowser({
    ...(chromeBin ? {executablePath: chromeBin} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  for (const [mode, players] of [["eval", "2"], ["mcts", "4"]]) {
    await t.test(`${mode}, ${players} players`, async () => {
      const page = await browser.newPage({locale: "ja-JP"});
      try {
        await page.goto(baseUrl);
        await page.locator("#players").selectOption(players);
        await page.locator("#cards").selectOption("none");
        await page.locator("#ai").selectOption(mode);
        await page.locator("#seed").fill("42");
        const created = postTo(page, "/api/new");
        await page.locator("#new").click();
        assert.equal((await created).ok(), true);
        await page.waitForFunction(expectMcts =>
          state?.seed === 42 && state?.mcts === expectMcts &&
          state?.public?.active_player === 0 && state.available.length > 0, mode === "mcts");

        const before = JSON.parse(await save(page)).game;
        const spaces = [
          "day_laborer", "forest", "grain_seeds", "reed_bank", "fishing", "clay_pit",
        ];
        const candidate = page.locator(spaces.map(space =>
          `#actions button[data-space="${space}"]:not([disabled])`).join(", ")).first();
        const played = postTo(page, "/api/play");
        await candidate.click();
        const editor = page.locator("#editor");
        await editor.waitFor({state: "visible"});
        await page.locator("#confirm").click();
        const reply = await played;
        assert.equal(reply.ok(), true);
        assert.equal((await reply.json()).public.active_player, 0);
        await editor.waitFor({state: "hidden"});

        const saveText = await save(page);
        const game = JSON.parse(saveText).game;
        const newEvents = game.log.events.slice(before.log.events.length);
        const workers = newEvents.filter(event => event.kind === "work");
        assert.equal(workers[0].player, 0, "the human action is committed first");
        assert.ok(workers.some(event => event.player > 0), "a CPU actually took its turn");
        assert.equal(game.public.active_player, 0, "control returned to the human");
        // The real upload sends exact bytes, including the 64-bit replay
        // seeds that would be rounded by JavaScript serialization.
        const reloaded = postTo(page, "/api/load");
        await page.locator("#loadGame").setInputFiles({
          name: "cpu-turn.json",
          mimeType: "application/json",
          buffer: Buffer.from(saveText),
        });
        const loaded = await reloaded;
        assert.equal(loaded.ok(), true, await loaded.text());
        assert.equal(await save(page), saveText, "restore adds no phantom CPU work");
      } finally {
        await page.close();
      }
    });
  }
});
