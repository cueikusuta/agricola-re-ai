"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {FEED, driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");
const {confirmHarvestUi} = require("./support/verify-batch15.cjs");
const {state} = require("./support/card-batch1.cjs");
const owner = v => v.public.players[0];
const ready = (v,s) => v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
  v.legal.includes(s) && !v.decision && !v.harvest;
const QUIET = ["reed_bank", "clay_pit", "forest", "western_quarry", "eastern_quarry", "fishing", "day_laborer"];

async function beginWork(ctx, space, selector, value) {
  await ctx.reload();
  return ctx.uiPost("/api/play", () => ctx.page.waitForFunction(([space, selector, value]) => {
    const editor = document.querySelector("#editor");
    if (!editor.open) {
      const tile = document.querySelector(`#actions button[data-space="${space}"]`);
      if (!tile || tile.disabled) return false;
      tile.click();
      return false;
    }
    if (selector) {
      const input = document.querySelector(selector);
      if (!input || input.disabled) return false;
      input.value = value;
      input.dispatchEvent(new Event("input", {bubbles: true}));
      input.dispatchEvent(new Event("change", {bubbles: true}));
    }
    const confirm = document.querySelector("#confirm");
    if (!confirm || confirm.disabled) return false;
    confirm.click();
    return true;
  }, [space, selector, value]));
}

async function openHarvest(ctx) {
  await ctx.reload();
  await ctx.page.waitForFunction(() => {
    if (!document.querySelector("#editor").open) {
      const button = [...document.querySelectorAll("#actions button")]
        .find(candidate => candidate.textContent.trim() === "収穫の詳細を指定");
      if (!button || button.disabled) return false;
      button.click();
      return false;
    }
    return true;
  });
}

async function harvestOptions(ctx, selector) {
  return ctx.page.evaluate(selector => {
    const select = document.querySelector(selector);
    if (!select) return {count: 0, text: {}};
    return {
      count: select.options.length,
      text: Object.fromEntries([...select.options].map(option => [option.value, option.textContent])),
    };
  }, selector);
}

async function chooseHarvestOption(ctx, selector, value) {
  await ctx.page.waitForFunction(([selector, value]) => {
    const select = document.querySelector(selector);
    if (!select || ![...select.options].some(option => option.value === value)) return false;
    select.value = value;
    select.dispatchEvent(new Event("input", {bubbles: true}));
    select.dispatchEvent(new Event("change", {bubbles: true}));
    return true;
  }, [selector, value]);
}

test("D113: actual two grain harvests, regular/last-grain prices, decline and canonical replay",
  {timeout:360000}, async t => {
  const setup = "E2E_SETUP_D113", card = "D113";
  const ctx = await start(t,{players:2,cardIds:[card,setup],
    definitions:{[setup]:setupOccupation(setup,{food:30,grain:3})}});
  const quiet = v => {
    const id = QUIET.find(s=>v.legal.includes(s));
    return id ? [id,"None"] : null;
  };
  let view=await driveUntil(ctx.api,ctx.view,v=>ready(v,"lessons"),quiet);
  view=await playOccupation(ctx,setup);
  view=await driveUntil(ctx.api,view,v=>ready(v,"lessons"),quiet);
  view=await playOccupation(ctx,card);
  assert.ok(owner(view).played_cards.includes(card));
  const cells=[];
  for(let i=0;i<2;i++){
    view=await driveUntil(ctx.api,view,v=>ready(v,"farmland")&&
      (v.detail_hints?.farmland?.plow_cells??[]).length>0,quiet);
    const cell=view.detail_hints.farmland.plow_cells[0];
    assert.ok(Number.isInteger(cell)&&!cells.includes(cell));
    const plow=await beginWork(ctx,"farmland","#cell",String(cell));
    assert.equal(plow.ok,true,plow.text);
    view=plow.view;
    assert.ok(owner(view).farm[cell].tile.Field);
    cells.push(cell);
  }
  view=await driveUntil(ctx.api,view,v=>ready(v,"grain_utilization"),quiet);
  const planted=await beginWork(ctx,"grain_utilization","#plants",cells.map(cell=>cell+":小麦").join(","));
  assert.equal(planted.ok,true,planted.text);
  view=planted.view;
  for(const cell of cells)assert.equal(owner(view).farm[cell].tile.Field.remaining,3);

  for(const [remaining,buy,cost] of [[3,2,6],[2,0,0],[1,2,4]]){
    for(let i=0;i<120&&!view.harvest;i++){
      assert.equal(view.decision,null);
      assert.equal(view.public.finished,false);
      const action=quiet(view);
      assert.ok(action);
      view=await ctx.api("/api/play",{space:action[0],detail:action[1]});
    }
    assert.equal(view.harvest?.phase,"feeding");
    const before=owner(view), preview=view.harvest.preview.players[0];
    for(const cell of cells){
      assert.equal(before.farm[cell].tile.Field.remaining,remaining);
      assert.equal(preview.farm[cell].tile.Field?.remaining??0,remaining-1);
    }
    assert.equal(preview.supply.grain,before.supply.grain+2);
    const quote=view.feeding_hints?.d113_grain_quote;
    assert.deepEqual(quote.fields.map(f=>f.cell).sort((a,b)=>a-b),[...cells].sort((a,b)=>a-b));
    assert.ok(quote.fields.every(f=>f.remaining===remaining));
    assert.equal(quote.card_grain,0);
    assert.equal(quote.card_last_grain,0);
    const owed=preview.family*2;
    assert.ok(preview.supply.food>=owed+cost);
    // The actual validator must reject purchase counts beyond real field receipts.
    const invalid=await ctx.page.request.post(new URL("/api/harvest",ctx.page.url()).href,{data:{feeding:{...FEED,d113_vegetables:3}}});
    assert.equal(invalid.ok(),false);
    assert.match(await invalid.text(),/D113 allows buying at most 2 vegetables, requested 3/);
    const unchanged=await state(ctx.page);
    assert.deepEqual(unchanged.public,view.public);
    assert.equal(unchanged.harvest.phase,"feeding");
    await openHarvest(ctx);
    const labels=await harvestOptions(ctx,"#d113Vegetables");
    assert.equal(labels.count,3);
    assert.equal(labels.text["2"], "食料"+(remaining===1?4:6)+" → 野菜2");
    await chooseHarvestOption(ctx,"#d113Vegetables",String(buy));
    const sent=ctx.page.waitForRequest(req=>req.method()==="POST"&&new URL(req.url()).pathname==="/api/harvest");
    const fed=await confirmHarvestUi(ctx.page);
    assert.equal(fed.ok,true,fed.text);
    assert.equal((await sent).postDataJSON().feeding.d113_vegetables??0,buy);
    const done=await finishHarvest(ctx.api,fed.view);
    assert.equal(done.harvest??null,null);
    assert.equal(owner(done).supply.food,preview.supply.food-owed-cost);
    assert.equal(owner(done).supply.vegetable,preview.supply.vegetable+buy);
    assert.equal(owner(done).supply.grain,preview.supply.grain);
    const raw=JSON.parse((await ctx.api("/api/save",{})).save_text);
    assert.ok(raw.game.log.integrity_hash);
    await saveReload(ctx,loaded=>assert.deepEqual(loaded.public,done.public));
    const after=JSON.parse((await ctx.api("/api/save",{})).save_text);
    assert.equal(after.game.log.integrity_hash,raw.game.log.integrity_hash);
    view=done;
  }
  assert.deepEqual(ctx.errors,[]);
});

// Supplement (D113 single-path evidence): one harvest that mixes a field's
// last grain (2 food) with a regular grain (3 food). The Web quote must list
// both fields with their remaining counts, the tiered price 食料5 → 野菜2 for
// two buys must be offered, the actual payment must charge the discounted slot
// first (2 + 3 = 5), and a count beyond the two real field receipts must be
// rejected without mutating the paused harvest.
test("D113: mixed last-grain and regular grain in one harvest prices and pays consistently",
  {timeout:360000}, async t => {
  const setup = "E2E_SETUP_D113_MIXED", card = "D113";
  const ctx = await start(t,{players:2,cardIds:[card,setup],
    definitions:{[setup]:setupOccupation(setup,{food:30,grain:3})}});
  const quiet = v => {
    const id = QUIET.find(s=>v.legal.includes(s));
    return id ? [id,"None"] : null;
  };
  // Rebuild the same deterministic legally played harvest for both actual
  // purchase counts. A feeding preview is intentionally not saveable.
  let firstBefore, firstOther;
  for (const buy of [1, 2]) {
    let view=buy===1 ? ctx.view : await ctx.api("/api/new", {
      players: 2, seed: ctx.seed, budget: 1, card_set: ctx.deal.card_set,
    });
    view=await driveUntil(ctx.api,view,v=>ready(v,"lessons"),quiet);
    view=await playOccupation(ctx,setup);
    view=await driveUntil(ctx.api,view,v=>ready(v,"lessons"),quiet);
    view=await playOccupation(ctx,card);
    assert.ok(owner(view).played_cards.includes(card));
    const cells=[];
    for(let i=0;i<2;i++){
      view=await driveUntil(ctx.api,view,v=>ready(v,"farmland")&&
        (v.detail_hints?.farmland?.plow_cells??[]).length>0,quiet);
      const cell=view.detail_hints.farmland.plow_cells[0];
      assert.ok(Number.isInteger(cell)&&!cells.includes(cell));
      const plow=await beginWork(ctx,"farmland","#cell",String(cell));
      assert.equal(plow.ok,true,plow.text);
      view=plow.view;
      assert.ok(owner(view).farm[cell].tile.Field);
      cells.push(cell);
    }
    // First sowing: field 1 only, then decline the purchase at the first harvest.
    view=await driveUntil(ctx.api,view,v=>ready(v,"grain_utilization"),quiet);
    const planted=await beginWork(ctx,"grain_utilization","#plants",cells[0]+":小麦");
    assert.equal(planted.ok,true,planted.text);
    view=planted.view;
    assert.equal(owner(view).farm[cells[0]].tile.Field.remaining,3);
    for(let i=0;i<120&&!view.harvest;i++){
      assert.equal(view.decision,null);
      assert.equal(view.public.finished,false);
      const action=quiet(view);
      assert.ok(action);
      view=await ctx.api("/api/play",{space:action[0],detail:action[1]});
    }
    assert.equal(view.harvest?.phase,"feeding");
    view=await finishHarvest(ctx.api,view);
    // Second sowing: field 2 only, then decline again. After this harvest field 1
    // holds 1 grain (its next harvest is the last grain, 2 food) and field 2
    // holds 2 grain (regular, 3 food): the following harvest is mixed.
    view=await driveUntil(ctx.api,view,v=>ready(v,"grain_utilization"),quiet);
    const planted2=await beginWork(ctx,"grain_utilization","#plants",cells[1]+":小麦");
    assert.equal(planted2.ok,true,planted2.text);
    view=planted2.view;
    for(let i=0;i<120&&!view.harvest;i++){
      assert.equal(view.decision,null);
      assert.equal(view.public.finished,false);
      const action=quiet(view);
      assert.ok(action);
      view=await ctx.api("/api/play",{space:action[0],detail:action[1]});
    }
    assert.equal(view.harvest?.phase,"feeding");
    view=await finishHarvest(ctx.api,view);
    // The next harvest mixes field 1's last grain (2 food) with field 2's
    // regular grain (3 food).
    for(let i=0;i<120&&!view.harvest;i++){
      assert.equal(view.decision,null);
      assert.equal(view.public.finished,false);
      const action=quiet(view);
      assert.ok(action);
      view=await ctx.api("/api/play",{space:action[0],detail:action[1]});
    }
    assert.equal(view.harvest?.phase,"feeding");
    if (buy===1) firstBefore=view.public;
    else assert.deepEqual(view.public,firstBefore,"same seeded real harvest before the two choices");
    const before=owner(view), preview=view.harvest.preview.players[0];
    assert.equal(before.farm[cells[0]].tile.Field.remaining,1);
    assert.equal(before.farm[cells[1]].tile.Field.remaining,2);
    assert.equal(preview.supply.grain,before.supply.grain+2);
    const quote=view.feeding_hints?.d113_grain_quote;
    assert.deepEqual(quote.fields.map(f=>f.cell).sort((a,b)=>a-b),[cells[0],cells[1]].sort((a,b)=>a-b));
    assert.equal(quote.fields.find(f=>f.cell===cells[0]).remaining,1);
    assert.equal(quote.fields.find(f=>f.cell===cells[1]).remaining,2);
    assert.equal(quote.card_grain,0);
    assert.equal(quote.card_last_grain,0);
    const owed=preview.family*2;
    assert.ok(preview.supply.food>=owed+5);
    // A count beyond the two real field receipts must be rejected atomically.
    const invalid=await ctx.page.request.post(new URL("/api/harvest",ctx.page.url()).href,{data:{feeding:{...FEED,d113_vegetables:3}}});
    assert.equal(invalid.ok(),false);
    assert.match(await invalid.text(),/D113 allows buying at most 2 vegetables, requested 3/);
    const unchanged=await state(ctx.page);
    assert.deepEqual(unchanged.public,view.public);
    assert.equal(unchanged.harvest.phase,"feeding");
    // Two buys take the discounted last-grain slot first: 食料5 → 野菜2.
    await openHarvest(ctx);
    const labels=await harvestOptions(ctx,"#d113Vegetables");
    assert.equal(labels.count,3);
    assert.equal(labels.text["1"],"食料2 → 野菜1");
    assert.equal(labels.text["2"],"食料5 → 野菜2");
    await chooseHarvestOption(ctx,"#d113Vegetables",String(buy));
    const sent=ctx.page.waitForRequest(req=>req.method()==="POST"&&new URL(req.url()).pathname==="/api/harvest");
    const fed=await confirmHarvestUi(ctx.page);
    assert.equal(fed.ok,true,fed.text);
    assert.equal((await sent).postDataJSON().feeding.d113_vegetables??0,buy);
    const done=await finishHarvest(ctx.api,fed.view);
    assert.equal(done.harvest??null,null);
    assert.equal(owner(done).supply.food,preview.supply.food-owed-(buy===1?2:5));
    assert.equal(owner(done).supply.vegetable,preview.supply.vegetable+buy);
    assert.equal(owner(done).supply.grain,preview.supply.grain);
    assert.equal(owner(done).farm[cells[0]].tile.Field.remaining,0);
    assert.equal(owner(done).farm[cells[1]].tile.Field.remaining,1);
    assert.equal(fed.view.harvest?.phase,"breeding");
    const otherAfterFeeding=fed.view.harvest.preview.players[1];
    if (buy===1) firstOther=otherAfterFeeding;
    else assert.deepEqual(otherAfterFeeding,firstOther,
      "changing D113 owner purchase count must not affect the other seat at feeding commit");
    const raw=(await ctx.api("/api/save",{})).save_text;
    await saveReload(ctx, loaded=>assert.deepEqual(loaded.public,done.public));
    assert.equal((await ctx.api("/api/save",{})).save_text,raw,"canonical replay and exact re-save for each mixed choice");
  }
  assert.deepEqual(ctx.errors,[]);
});

// Supplement (D113 single-path evidence): no field grain is harvested while
// grain sits in supply (a card grant that is never spent on seeds and never
// harvested from a field, i. the Grain Seeds / other-card grain). D113 must
// offer no purchase slot at all, must not be presented in the harvest editor,
// must reject a forced buy count with zero real receipts, and must leave the
// paused harvest and the supply grain untouched.
test("D113: zero field grain with supply grain offers no slot and rejects forced buys",
  {timeout:360000}, async t => {
  const setup = "E2E_SETUP_D113_ZERO", card = "D113";
  const ctx = await start(t,{players:2,cardIds:[card,setup],
    definitions:{[setup]:setupOccupation(setup,{food:30,grain:5,vegetable:2})}});
  const quiet = v => {
    const id = QUIET.find(s=>v.legal.includes(s));
    return id ? [id,"None"] : null;
  };
  let view=await driveUntil(ctx.api,ctx.view,v=>ready(v,"lessons"),quiet);
  view=await playOccupation(ctx,setup);
  view=await driveUntil(ctx.api,view,v=>ready(v,"lessons"),quiet);
  view=await playOccupation(ctx,card);
  assert.ok(owner(view).played_cards.includes(card));
  const cells=[];
  for(let i=0;i<2;i++){
    view=await driveUntil(ctx.api,view,v=>ready(v,"farmland")&&
      (v.detail_hints?.farmland?.plow_cells??[]).length>0,quiet);
    const cell=view.detail_hints.farmland.plow_cells[0];
    assert.ok(Number.isInteger(cell)&&!cells.includes(cell));
    const plow=await beginWork(ctx,"farmland","#cell",String(cell));
    assert.equal(plow.ok,true,plow.text);
    view=plow.view;
    assert.ok(owner(view).farm[cell].tile.Field);
    cells.push(cell);
  }
  // Sow vegetables only: the two vegetable seeds spend supply vegetables,
  // and the harvest yields vegetables but no field grain. The card-granted
  // supply grain is never harvested and must not create a D113 slot.
  view=await driveUntil(ctx.api,view,v=>ready(v,"grain_utilization"),quiet);
  const planted=await beginWork(ctx,"grain_utilization","#plants",cells.map(cell=>cell+":野菜").join(","));
  assert.equal(planted.ok,true,planted.text);
  view=planted.view;
  for(let i=0;i<120&&!view.harvest;i++){
    assert.equal(view.decision,null);
    assert.equal(view.public.finished,false);
    const action=quiet(view);
    assert.ok(action);
    view=await ctx.api("/api/play",{space:action[0],detail:action[1]});
  }
  assert.equal(view.harvest?.phase,"feeding");
  // Supply grain (card grant minus seeds) is not a field receipt: no quote.
  const grain=owner(view).supply.grain;
  assert.ok(grain>0);
  assert.equal(view.harvest.preview.players[0].supply.grain,grain, "no field grain receipt");
  assert.equal(view.feeding_hints?.d113_grain_quote,undefined);
  // A forced buy with zero field receipts must be rejected atomically.
  const invalid=await ctx.page.request.post(new URL("/api/harvest",ctx.page.url()).href,{data:{feeding:{...FEED,d113_vegetables:1}}});
  assert.equal(invalid.ok(),false);
  assert.match(await invalid.text(),/D113 allows buying at most 0 vegetables, requested 1/);
  const unchanged=await state(ctx.page);
  assert.deepEqual(unchanged.public,view.public);
  assert.equal(unchanged.harvest.phase,"feeding");
  // The editor offers no D113 control when no field grain is harvested.
  await openHarvest(ctx);
  assert.equal(await ctx.page.evaluate(() => document.querySelectorAll("#d113Vegetables").length),0);
  const fed=await confirmHarvestUi(ctx.page);
  assert.equal(fed.ok,true,fed.text);
  const done=await finishHarvest(ctx.api,fed.view);
  assert.equal(done.harvest??null,null);
  assert.equal(owner(done).supply.grain,grain,"supply grain is untouched by D113");
  const raw=(await ctx.api("/api/save",{})).save_text;
  await saveReload(ctx, loaded=>assert.deepEqual(loaded.public,done.public));
  assert.equal((await ctx.api("/api/save",{})).save_text,raw);
  assert.deepEqual(ctx.errors,[]);
});
