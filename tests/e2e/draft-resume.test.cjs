"use strict";

const assert = require("node:assert/strict");
const {spawn} = require("node:child_process");
const {once} = require("node:events");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const binary = process.env.AGRICOLA_WEB_BINARY || "./target/debug/agricola-re-ai";
const route = "/api/draft/checkpoint/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;

async function launch(t, directory) {
  const env = {...process.env, AGRICOLA_WEB_PORT: "0"};
  delete env.AGRICOLA_WEB_DRAFT_CHECKPOINT_DIR;
  if (directory) env.AGRICOLA_WEB_DRAFT_CHECKPOINT_DIR = directory;
  const child = spawn(binary, ["--web"], {env, stdio: ["ignore", "pipe", "pipe"]});
  let output = "";
  let errors = "";
  child.stderr.on("data", chunk => { errors += chunk; });
  async function stop() {
    if (child.exitCode !== null || child.signalCode !== null || !child.pid) return;
    const ended = once(child, "exit");
    child.kill();
    await ended;
  }
  t.after(stop);
  const base = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error("local Web server not ready: " + errors)), 15000);
    child.once("error", err => { clearTimeout(timer); reject(err); });
    child.once("exit", () => { clearTimeout(timer); reject(Error("local Web server stopped: " + errors)); });
    child.stdout.on("data", chunk => {
      output += chunk;
      const match = output.match(/Agricola local UI: (http:\/\/127\.0\.0\.1:\d+\/)/);
      if (match) { clearTimeout(timer); resolve(match[1]); }
    });
  });
  return {base, stop};
}

async function seedDraft(page, pool = "test_fixture") {
  await page.locator("#draftMode").selectOption("draft_7_7");
  await page.locator("#draftPlayers").selectOption(pool === "implemented" ? "2" : "3");
  await page.locator("#draftSeed").fill("87711");
  await page.locator("#draftPool").selectOption(pool);
  await page.locator("#draftAi").selectOption("synergy");
  await page.locator("#draftNew").click();
  await page.waitForFunction(() => state?.draft?.phase === "drafting");
}

async function takePick(page) {
  const token = await page.evaluate(() => state.draft.request_token);
  await page.locator("#draftOffered button:not([disabled])").first().click();
  await page.locator("#draftConfirm").click();
  await page.waitForFunction(previous => Boolean(state?.draft) && state.draft.request_token != null && state.draft.request_token !== previous, token);
}

async function clickRequest(page, selector, endpoint) {
  const result = page.waitForResponse(response =>
    new URL(response.url()).pathname === endpoint && response.request().method() === "POST");
  await page.locator(selector).click();
  return result;
}

async function readState(page) {
  const response = await page.request.get(new URL("/api/state", page.url()).href);
  return response.json();
}

async function post(page, endpoint, data = {}) {
  return page.request.post(new URL(endpoint, page.url()).href, {data});
}

test("Issue #104: a private draft survives restart without replacing or exposing a game", {
  skip: process.platform !== "linux" && "private draft storage is enabled only on Linux",
}, async t => {
  const t0 = Date.now();
  const mark = label => t.diagnostic(`[resume-timing] ${label} +${Date.now() - t0}ms`);
  const root = await fs.mkdtemp(path.join(os.tmpdir(), "agricola-draft-resume-"));
  t.after(() => fs.rm(root, {recursive: true, force: true}));
  const browser = await connectBrowser({
    ...(chromeBin ? {executablePath: chromeBin} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  await t.test("disabled by default and with a nonprivate directory", async sub => {
    const publicDir = path.join(root, "not-private");
    await fs.mkdir(publicDir, {mode: 0o755});
    for (const directory of [undefined, publicDir]) {
      const server = await launch(sub, directory);
      const page = await browser.newPage();
      try {
        await page.goto(server.base);
        await page.waitForFunction(() => state?.draft_checkpoint?.enabled === false);
        assert.equal(await page.locator("#draftCheckpointSave").isDisabled(), true);
        assert.equal(await page.locator("#draftCheckpointRestore").isDisabled(), true);
        for (const action of ["save", "restore"]) {
          const denied = await post(page, route + action);
          assert.equal(denied.ok(), false);
          assert.match((await denied.json()).error, /無効/);
        }
      } finally {
        await page.close();
        await server.stop();
      }
    }
    assert.deepEqual(await fs.readdir(publicDir), []);
    mark("disabled-defaults");
  });

  for (const pool of ["test_fixture", "implemented"]) {
    await t.test(pool + ": save, restart, restore, and play the next draft pick", async sub => {
      const directory = path.join(root, pool);
      await fs.mkdir(directory, {mode: 0o700});
      const slot = path.join(directory, "draft-checkpoint.json");
      let server = await launch(sub, directory);
      const page = await browser.newPage();
      sub.after(() => page.close());
      await page.goto(server.base);
      await page.waitForFunction(() => state?.draft_checkpoint?.can_restore === true);
      mark(pool + ":start");

      const original = await (await post(page, "/api/save")).json();
      assert.equal(typeof original.save_text, "string");
      const missing = await clickRequest(page, "#draftCheckpointRestore", route + "restore");
      assert.equal(missing.ok(), false);
      assert.match((await missing.json()).error, /ありません/);
      assert.deepEqual(await (await post(page, "/api/save")).json(), original);

      const work = {kind: "work", space: "farmland", detail: {Plow: {cell: 2}}};
      const free = {kind: "free", action: {DiscardGood: {good: "food", quantity: 1}}};
      assert.deepEqual(await (await post(page, "/api/preview", work)).json(), {legal: true});
      assert.deepEqual(await (await post(page, "/api/preview", free)).json(), {legal: true});
      await seedDraft(page, pool);
      await takePick(page);
      const before = (await readState(page)).draft;
      assert.equal(before.ai, "synergy");
      assert.equal(before.pool_kind, pool);
      assert.equal(before.own_picked.length, 1);
      assert.equal(await page.locator("#free").isDisabled(), true);
      assert.deepEqual((await readState(page)).legal, []);
      assert.deepEqual(await (await post(page, "/api/preview", work)).json(), {legal: false});
      assert.deepEqual(await (await post(page, "/api/preview", free)).json(), {legal: false});
      assert.equal((await post(page, "/api/play", work)).ok(), false);
      assert.equal((await post(page, "/api/free", free)).ok(), false);
      assert.equal((await post(page, "/api/save")).ok(), false);

      const saved = await clickRequest(page, "#draftCheckpointSave", route + "save");
      assert.equal(saved.ok(), true);
      assert.deepEqual(await saved.json(), {saved: true});
      await page.waitForFunction(() => document.querySelector("#draftCheckpointStatus").textContent.includes("途中保存しました"));
      assert.equal((await fs.stat(slot)).mode & 0o777, 0o600);
      const stored = await fs.readFile(slot);
      assert.equal(typeof JSON.parse(stored).checkpoint, "string");
      assert.equal((await post(page, route + "save", {slot: "unavailable"})).ok(), false);
      assert.equal((await post(page, route + "restore")).ok(), false, "do not replace a live draft");
      // An operator change can make the directory unavailable after startup.
      await fs.chmod(directory, 0o755);
      try {
        const failedSave = await clickRequest(page, "#draftCheckpointSave", route + "save");
        assert.equal(failedSave.ok(), false);
        assert.match((await failedSave.json()).error, /前の保存は変更されていません/);
        assert.deepEqual((await readState(page)).draft, before);
        assert.deepEqual(await fs.readFile(slot), stored);
      } finally {
        await fs.chmod(directory, 0o700);
      }
      assert.deepEqual(await fs.readdir(directory), ["draft-checkpoint.json"]);

      await takePick(page);
      const continuous = (await readState(page)).draft;
      assert.equal(continuous.own_picked.length, 2);
      assert.deepEqual(await fs.readFile(slot), stored, "a pick is not an implicit save");
      mark(pool + ":before-restart");
      await server.stop();
      server = await launch(sub, directory);
      await page.goto(server.base);
      await page.waitForFunction(() => state?.draft_checkpoint?.can_restore === true);
      mark(pool + ":restarted");
      const fresh = await readState(page);
      assert.equal(fresh.draft, null);
      const restored = await clickRequest(page, "#draftCheckpointRestore", route + "restore");
      assert.equal(restored.ok(), true);
      const visible = await restored.json();
      assert.deepEqual(visible.draft, before, "only the unchanged seat 0 draft observation");
      const seat0 = await page.request.get(new URL("/api/draft/state", page.url()).href);
      assert.deepEqual(await seat0.json(), before);
      for (const field of ["checkpoint", "setup", "actions", "state_hash", "content_hash", "card_set_hash", "hands", "packets", "discard"]) {
        assert.equal(Object.hasOwn(visible, field) || Object.hasOwn(visible.draft, field), false, field);
      }
      assert.ok(!(JSON.stringify(visible).includes(directory)));
      assert.deepEqual(visible.public, fresh.public);
      assert.deepEqual(visible.last_actions, fresh.last_actions);
      await page.waitForFunction(() => document.querySelector("#draftCheckpointStatus").textContent.includes("再開しました"));
      await takePick(page);
      assert.deepEqual((await readState(page)).draft, continuous, "same next human and CPU picks");
      assert.deepEqual(await fs.readFile(slot), stored, "a pick is not an implicit save");
      const replaced = await clickRequest(page, "#draftCheckpointSave", route + "save");
      assert.equal(replaced.ok(), true);
      const replacement = await fs.readFile(slot);
      assert.notDeepEqual(replacement, stored);
      assert.deepEqual(await fs.readdir(directory), ["draft-checkpoint.json"]);
      await clickRequest(page, "#draftReset", "/api/draft/reset");
      assert.deepEqual(await (await post(page, "/api/save")).json(), original);

      // Invalid data is rejected without replacing the current game or trying
      // to repair the saved file. Restore from a fresh game is still explicit.
      const changedAi = {...JSON.parse(replacement), draft_ai: "random"};
      for (const corrupt of [Buffer.from('{"version":999}'), Buffer.from(JSON.stringify(changedAi))]) {
        await fs.writeFile(slot, corrupt);
        const failedRestore = await clickRequest(page, "#draftCheckpointRestore", route + "restore");
        assert.equal(failedRestore.ok(), false);
        assert.match((await failedRestore.json()).error, /破損/);
        assert.deepEqual(await fs.readFile(slot), corrupt);
        assert.deepEqual(await (await post(page, "/api/save")).json(), original);
      }
      await fs.writeFile(slot, replacement);

      // Make an actual regular game move. A valid checkpoint must no longer
      // be offered or able to replace it.
      await page.locator('#actions button[data-space="farmland"]').click();
      await page.locator("#cell").fill("2");
      assert.equal((await clickRequest(page, "#confirm", "/api/play")).ok(), true);
      await page.waitForFunction(() => state?.draft_checkpoint?.can_restore === false);
      assert.equal(await page.locator("#draftCheckpointRestore").isDisabled(), true);
      const active = await (await post(page, "/api/save")).json();
      assert.notDeepEqual(active, original);
      assert.equal((await post(page, route + "restore")).ok(), false);
      assert.deepEqual(await (await post(page, "/api/save")).json(), active);
      mark(pool + ":done");
    });
  }
});
