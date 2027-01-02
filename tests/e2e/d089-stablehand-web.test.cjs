"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

const CARD = "D089";
const harvestRounds = new Set([4, 7, 9, 11, 13, 14]);
const sum = xs => xs.reduce((a,b) => a+b, 0);
const lastHarvestWorker = v => harvestRounds.has(v.public.round) &&
  sum(v.public.workers_placed) + 1 === sum(v.public.work_quota);
const stableCells = p => p.farm.flatMap((c,i) => c.stable ? [i] : []);
let uiMs = 0;
const timed = async fn => { const t0 = Date.now(); try { return await fn(); } finally { uiMs += Date.now() - t0; } };

async function show(page, view) {
  await page.evaluate(next => {
    const editor = document.querySelector("#editor");
    if (editor && editor.open) editor.close();
    state = next;
    busy = false;
    selectedSpace = null;
    mode = null;
    actionPage = 0;
    render();
  }, view);
}

async function play(page, space, selector, value) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/play" && response.request().method() === "POST");
  await page.waitForFunction(([space, selector, value]) => {
    const editor = document.querySelector("#editor");
    if (!editor.open) {
      const tile = document.querySelector(`#actions button[data-space="${space}"]`);
      if (!tile) {
        const next = [...document.querySelectorAll("#actionNav button")]
          .find(button => button.textContent.trim() === "次へ");
        if (!next || next.disabled) throw new Error(`${space} is available`);
        next.click();
        return false;
      }
      if (tile.disabled) return false;
      tile.click();
      return false;
    }
    const control = document.querySelector(selector);
    if (!control || control.disabled) return false;
    control.value = value;
    control.dispatchEvent(new Event("input", {bubbles: true}));
    control.dispatchEvent(new Event("change", {bubbles: true}));
    const confirm = document.querySelector("#confirm");
    if (!confirm || confirm.disabled) return false;
    confirm.click();
    return true;
  }, [space, selector, value]);
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), text);
  const payload = response.request().postDataJSON();
  const view = JSON.parse(text);
  await page.waitForFunction(() => !busy);
  return {view, payload};
}

async function decide(page, selector) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/decision" && response.request().method() === "POST");
  await page.waitForFunction(selector => {
    const button = document.querySelector(selector);
    if (!button || button.disabled) return false;
    button.click();
    return true;
  }, selector);
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), text);
  const payload = response.request().postDataJSON();
  const view = JSON.parse(text);
  await page.waitForFunction(() => !busy);
  return {view, payload};
}

async function reachFence(send, view, last) {
  for (let i=0; i<32; i++) {
    if (view.harvest) { view = await h.resolveHarvest(send, view); continue; }
    if (view.public.finished || view.public.round > 11 || view.decision) return null;
    const owner = h.player(view);
    if (view.public.active_player === 0 && view.legal.includes("fencing") &&
        owner.supply.wood >= 4 && lastHarvestWorker(view) === last) return view;
    // Do not take Meeting Place unless no other quiet placement is possible:
    // allowing the rival to start a round makes the human's last worker
    // genuinely last on a harvest round.
    const choices = owner.supply.wood < 4
      ? ["forest","day_laborer","fishing","reed_bank","clay_pit","grain_seeds","meeting_place"]
      : ["day_laborer","fishing","forest","reed_bank","clay_pit","grain_seeds","meeting_place"];
    const space = choices.find(s => view.legal.includes(s));
    if (!space) return null;
    view = await h.play(send, space);
    assert.equal(view.decision, null, "no stable offer without a fence build");
  }
  return null;
}

async function read(page) {
  const response = await page.request.get(h.endpoint("/api/state"));
  assert.ok(response.ok(), await response.text());
  return response.json();
}

async function load(page, raw) {
  const response = await page.request.post(h.endpoint("/api/load"), {
    headers: {"content-type":"application/json"}, data: raw,
  });
  const text = await response.text();
  assert.ok(response.ok(), text);
  return JSON.parse(text);
}

for (const last of [false,true]) {
  test("D089: ordinary " + (last ? "harvest-final" : "nonfinal") +
    " fencing offers exactly one free stable, accept or decline and replay", {timeout:360000}, async t => {
    const {page,send,errors} = await h.openPage(t);
    // Use real registry D089, ordinary seeded deal and legal resource
    // placements only. The inert fillers control unrelated card effects.
    const cardSet = await h.cardSetFor(send,2,[CARD]);
    let seed = null;
    for(let trial=1; trial<=80; trial++){
      let probe = await h.startGame(send,2,cardSet,trial,true);
      if (!probe.hand.includes(CARD) || !probe.legal.includes("lessons") ||
          probe.public.active_player !== 0) continue;
      probe = await h.play(send,"lessons",{PlayOccupation:{card_id:CARD}});
      if (!h.player(probe).played_cards.includes(CARD)) continue;
      if (await reachFence(send,probe,last)) { seed=trial; break; }
    }
    assert.ok(seed !== null,"find a legal seeded fence turn with the requested harvest boundary");
    let view = await h.startGame(send,2,cardSet,seed,true);
    await timed(() => show(page,view));
    view = (await timed(() => play(page,"lessons","#occupation",CARD))).view;
    assert.ok(h.player(view).played_cards.includes(CARD));
    assert.ok(!h.player(view,1).played_cards.includes(CARD));
    assert.equal(view.decision,null);
    view = await reachFence(send,view,last);
    assert.ok(view,"real UI setup reaches the same legal state");
    const before = h.player(view), stableBefore = stableCells(before);
    assert.equal(lastHarvestWorker(view),last);
    assert.equal(before.fences.length,0);
    assert.ok(before.supply.wood>=4);
    const saved = (await send("/api/save",{})).save_text;
    for(const accept of [false,true]) {
      const start = await load(page,saved);
      assert.deepEqual(start.public,view.public);
      await timed(() => show(page,start));
      const fence = await timed(() => play(page,"fencing","#pastures","6"));
      assert.equal(fence.payload.space,"fencing");
      const offered = fence.view;
      const offer = offered.decision;
      assert.equal(offer?.type,"build_stable");
      assert.equal(offer.source_card,CARD);
      assert.equal(offer.wood_cost,0,"additional stable is free");
      assert.ok(offer.valid_sites.length>=2);
      const index = offer.valid_sites.length-1, cell=offer.valid_sites[index];
      assert.ok(!stableBefore.includes(cell));
      for(const bad of [
        {decision_id:offer.decision_id+1,build_stable_site:index},
        {decision_id:offer.decision_id,build_stable_site:offer.valid_sites.length},
        {decision_id:offer.decision_id,build_stable_site:index,wood_cost:1},
      ]) {
        const unchanged=await read(page);
        const response=await page.request.post(h.endpoint("/api/decision"),{data:bad});
        assert.equal(response.ok(),false);
        assert.deepEqual(await read(page),unchanged,"bad answer is atomic");
      }
      const exit=await timed(() => decide(page,accept?"#buildStable_"+cell:"#buildStableDecline"));
      assert.deepEqual(exit.payload,{decision_id:offer.decision_id,build_stable_site:accept?index:null});
      let end=exit.view;
      const expected=accept?[...stableBefore,cell].sort((a,b)=>a-b):stableBefore;
      const check = p=>{
        assert.equal(p.fences.length,4,"one square pasture uses four fences");
        assert.equal(p.supply.wood,before.supply.wood-4,"only fences cost wood");
        assert.deepEqual(stableCells(p),expected,"exactly one free stable or none");
      };
      if(last){
        assert.equal(end.harvest?.phase,"feeding");
        check(end.harvest.preview.players[0]);
        end=await h.resolveHarvest(send,end);
        assert.equal(end.public.round,view.public.round+1);
      }
      assert.equal(end.decision,null);
      check(h.player(end));
      const raw=(await send("/api/save",{})).save_text;
      const loaded=await load(page,raw);
      assert.deepEqual(loaded.public,end.public);
      assert.equal((await send("/api/save",{})).save_text,raw,"canonical replay and re-save");
    }
    console.log("BATCH23_UI_MS d089 " + uiMs);
    assert.deepEqual(errors,[]);
  });
}
