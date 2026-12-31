"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const ordinary = ["day_laborer", "fishing", "grain_seeds", "reed_bank", "clay_pit", "forest"];
const url = path => new URL(path, base).href;

test("#2064: timed-out and obsolete forms are distinct, and a new legal work form recovers", async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    // Ensure the first visible render is untimed. After it, freeze only the
    // two client polling gates so the real Rust play POST sees the expiry.
    // No stale or simulated success response can clear a displayed alert.
    const started = await page.request.post(url("/api/new"), {
      data: { players: 2, seed: 44, budget: 1, clock_preset: "unlimited" },
    });
    assert.equal(started.ok(), true, await started.text());
    await page.goto(base);
    await page.waitForFunction(() => !!state && !document.querySelector("#new").disabled);
    await page.evaluate(() => {
      clockRefreshAt = Number.POSITIVE_INFINITY;
      clockSyncAt = Number.POSITIVE_INFINITY;
    });

    async function post(path, data) {
      const result = await page.request.post(url(path), { data });
      assert.equal(result.ok(), true, await result.text());
      return result.json();
    }
    function browserPost(path, action) {
      return Promise.all([
        page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
        action(),
      ]).then(([response]) => response);
    }
    function reset(clock_preset) {
      return post("/api/new", { players: 2, seed: 44, budget: 1, clock_preset });
    }
    async function load(text) {
      const result = await browserPost("/api/load", () =>
        page.locator("#loadGame").setInputFiles({
          name: "clock-recovery.json", mimeType: "application/json", buffer: Buffer.from(text),
        }));
      assert.equal(result.ok(), true, await result.text());
      const restored = await result.json();
      await page.waitForFunction(() => !document.querySelector("#new").disabled);
      return restored;
    }
    async function timedSave() {
      const view = await reset("fast");
      assert.equal(view.clock.active_player, 0);
      return (await post("/api/save", {})).save_text;
    }
    function atDeadline(saved, manual) {
      // Keep the canonical game and all 64-bit seed bytes untouched. Only
      // pre-bank time in the paused clock, eliminating a five-minute sleep.
      const time = /("accumulated_turn_ms"\s*:\s*)\d+/g;
      assert.equal([...saved.matchAll(time)].length, 1);
      let adjusted = saved.replace(time, (_, key) => key + "300000");
      if (manual) {
        assert.match(adjusted, /"timeout_policy"\s*:\s*"provisional_auto_legal_move"/);
        adjusted = adjusted.replace(
          /("timeout_policy"\s*:\s*)"provisional_auto_legal_move"/,
          '$1"record_only"'
        );
      }
      return adjusted;
    }
    async function openWork(view) {
      const space = ordinary.find(id => view.legal.includes(id));
      assert.ok(space, "an ordinary resource action must be legal");
      await page.locator(`#actions button[data-space="${space}"]`).click();
      await page.locator("#editor").waitFor({ state: "visible" });
      return space;
    }
    const submit = () => browserPost("/api/play", () => page.locator("#confirm").click());
    const alert = page.locator("#alert");

    const expiring = await load(atDeadline(await timedSave(), false));
    await openWork(expiring);
    const timed = await submit();
    assert.equal(timed.status(), 409);
    const timeout = await timed.json();
    assert.equal(timeout.reason, "work_timeout");
    assert.equal(timeout.state.clock.players[0].timeouts, 1);
    assert.notEqual(timeout.state.clock.work_revision, expiring.clock.work_revision);
    await page.locator("#editor").waitFor({ state: "hidden" });
    await page.waitForFunction(() => !document.querySelector("#alert").hidden &&
      document.querySelector("#alert").textContent.includes("時間切れ"));
    assert.match(await alert.innerText(), /時間切れ/);

    const old = await load(await timedSave());
    await openWork(old);
    const replacement = await reset("unlimited");
    const stale = await submit();
    assert.equal(stale.status(), 409);
    const rejected = await stale.json();
    assert.equal(rejected.reason, "stale_work");
    assert.deepEqual(rejected.state.public, replacement.public);
    await page.locator("#editor").waitFor({ state: "hidden" });
    await page.waitForFunction(() => !document.querySelector("#alert").hidden &&
      document.querySelector("#alert").textContent.includes("手番が変わりました"));
    assert.match(await alert.innerText(), /手番が変わりました/);
    assert.doesNotMatch(await alert.innerText(), /時間切れ/);
    const space = await openWork(rejected.state);
    const recovered = await submit();
    assert.equal(recovered.ok(), true, await recovered.text());
    const fresh = await recovered.json();
    assert.ok(fresh.last_actions.some(action => action.player === 0 && action.space === space));

    // The supported RecordOnly clock policy leaves the choice to the player.
    // Provisional CPU failure rollback has its own injected Rust regression.
    const manual = await load(atDeadline(await timedSave(), true));
    const chosen = await openWork(manual);
    const played = await submit();
    assert.equal(played.ok(), true, await played.text());
    const result = await played.json();
    assert.equal(result.clock.players[0].timeouts, 1);
    assert.ok(result.last_actions.some(action => action.player === 0 && action.space === chosen));
    await page.waitForFunction(() => !document.querySelector("#alert").hidden &&
      document.querySelector("#alert").textContent.includes("時間切れ"));
    assert.match(await alert.innerText(), /時間切れ/);
    assert.doesNotMatch(await alert.innerText(), /自動で指/);
  } finally {
    await browser.close();
  }
});
