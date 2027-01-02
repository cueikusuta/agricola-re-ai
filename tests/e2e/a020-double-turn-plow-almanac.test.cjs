"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  endpoint,
  exportSave,
  fields,
  load,
  openCard,
  preview,
  read,
  startSession,
  submit,
  unchanged,
  waitPost,
} = require("./support/a020-double-turn-plow.cjs");

test("A020: paid plow order after A020 with E018", async t => {
  const {p, boot, close} = await startSession();
  try {
    for (const [fixture, round, space, chosen, prior] of [
      ["almanac", 5, "meeting_place", [9, 8], [14]],
      ["almanac_final", 4, "major_improvement", [14, 13], []],
    ]) for (const paid of [false, true]) {
      await t.test("R" + round + " A020 then E018 paid=" + paid, async () => {
        await boot();
        {
          const initial = await load(p, fixture), before = await exportSave(p);
          assert.equal(initial.public.round, round);
          await openCard(p, "A020", space);
          for (const cell of chosen) await p.locator(`#farmPicker [data-cell="${cell}"]`).click();
          await preview(p, true);
          const waiting = await submit(p, "/api/play", true);
          assert.equal(waiting.decision.type, "paid_plow");
          unchanged(waiting, initial);
          assert.ok(await p.locator("#saveGame").isDisabled());
          for (const cell of [...chosen, ...prior]) assert.ok(!waiting.decision.valid_sites.includes(cell));
          const firstId = waiting.decision.decision_id;
          const cancelled = waitPost(p, "/api/decision");
          await p.locator("#cancelPaidPlow").click(); assert.ok((await cancelled).ok());
          await p.waitForFunction(() => !busy);
          assert.equal(await exportSave(p), before);
          await openCard(p, "A020", space);
          for (const cell of chosen) await p.locator(`#farmPicker [data-cell="${cell}"]`).click();
          const retry = await submit(p, "/api/play", true);
          assert.notEqual(retry.decision.decision_id, firstId);
          const cell = retry.decision.valid_sites.at(-1);
          const rejected = await p.request.post(endpoint("/api/decision"),
            {data: {paid_plow: true, decision_id: firstId, cell}});
          assert.ok(!rejected.ok()); unchanged(await read(p), initial);
          await p.locator("#paidPlowDecision").click();
          await p.locator("#paidPlowCell").selectOption(paid ? String(cell) : "decline");
          let done = await submit(p, "/api/decision", true);
          assert.equal(done.decision, null);
          const expected = [...chosen, ...prior, ...(paid ? [cell] : [])].sort((a, b) => a - b);
          if (round === 4) {
            for (const phase of ["feeding", "breeding"]) {
              assert.equal(done.harvest.phase, phase);
              unchanged(done, initial);
              assert.deepEqual(fields(done.harvest.preview.players[0]), expected);
              await p.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
              done = await submit(p, "/api/harvest", true);
            }
            assert.equal(done.public.round, 5);
          }
          assert.deepEqual(fields(done.public.players[0]), expected);
          const save = await exportSave(p);
          unchanged(await load(p, save, true), done);
        }
      });
    }
  } finally {
    await close();
  }
});
