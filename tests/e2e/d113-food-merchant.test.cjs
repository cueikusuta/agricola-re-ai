"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {FEED, driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");
const {openHarvestEditor, confirmHarvestUi} = require("./support/verify-batch15.cjs");
const {state} = require("./support/card-batch1.cjs");
const owner = v => v.public.players[0];
const ready = (v,s) => v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
  v.legal.includes(s) && !v.decision && !v.harvest;
const QUIET = ["reed_bank", "clay_pit", "forest", "western_quarry", "eastern_quarry", "fishing", "day_laborer"];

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
    await ctx.reload();
    await ctx.openSpace("farmland");
    await ctx.page.locator("#cell").fill(String(cell));
    const plow=await ctx.uiPost("/api/play",()=>ctx.page.locator("#confirm").click());
    assert.equal(plow.ok,true,plow.text);
    view=plow.view;
    assert.ok(owner(view).farm[cell].tile.Field);
    cells.push(cell);
  }
  view=await driveUntil(ctx.api,view,v=>ready(v,"grain_utilization"),quiet);
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await ctx.page.locator("#plants").fill(cells.map(cell=>cell+":小麦").join(","));
  const planted=await ctx.uiPost("/api/play",()=>ctx.page.locator("#confirm").click());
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
    await ctx.reload();
    await openHarvestEditor(ctx.page);
    const input=ctx.page.locator("#d113Vegetables");
    assert.equal(await input.locator("option").count(),3);
    assert.equal(await input.locator('option[value="2"]').textContent(),
      "食料"+(remaining===1?4:6)+" → 野菜2");
    await input.selectOption(String(buy));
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
// the tiered price 食料5 → 野菜2 for two buys, the actual payment must charge
// the discounted slot first (2 + 3 = 5), and a count beyond the two real
// field receipts must be rejected without mutating the paused harvest.
test("D113: mixed last-grain and regular grain in one harvest prices and pays consistently",
  {timeout:360000}, async t => {
  const setup = "E2E_SETUP_D113_MIXED", card = "D113";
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
  for(let i=0;i<3;i++){
    view=await driveUntil(ctx.api,view,v=>ready(v,"farmland")&&
      (v.detail_hints?.farmland?.plow_cells??[]).length>0,quiet);
    const cell=view.detail_hints.farmland.plow_cells[0];
    assert.ok(Number.isInteger(cell)&&!cells.includes(cell));
    await ctx.reload();
    await ctx.openSpace("farmland");
    await ctx.page.locator("#cell").fill(String(cell));
    const plow=await ctx.uiPost("/api/play",()=>ctx.page.locator("#confirm").click());
    assert.equal(plow.ok,true,plow.text);
    view=plow.view;
    assert.ok(owner(view).farm[cell].tile.Field);
    cells.push(cell);
  }
  // Round 4: sow only the first field, then decline the purchase.
  view=await driveUntil(ctx.api,view,v=>ready(v,"grain_utilization"),quiet);
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await ctx.page.locator("#plants").fill(cells[0]+":小麦");
  const planted=await ctx.uiPost("/api/play",()=>ctx.page.locator("#confirm").click());
  assert.equal(planted.ok,true,planted.text);
  view=planted.view;
  assert.equal(owner(view).farm[cells[0]].tile.Field.remaining,3);
  for(let i=0;i<120&&!view.harvest;i++){
    assert.equal(view.decision,null);
    const action=quiet(view);
    assert.ok(action);
    view=await ctx.api("/api/play",{space:action[0],detail:action[1]});
  }
  assert.equal(view.harvest?.phase,"feeding");
  view=await finishHarvest(ctx.api,view);
  // Round 7: sow the second field, then decline again. Field 1 now holds 2
  // grain (regular), field 2 holds 3 (regular after this harvest: 2).
  view=await driveUntil(ctx.api,view,v=>ready(v,"grain_utilization"),quiet);
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await ctx.page.locator("#plants").fill(cells[1]+":小麦");
  const planted2=await ctx.uiPost("/api/play",()=>ctx.page.locator("#confirm").click());
  assert.equal(planted2.ok,true,planted2.text);
  view=planted2.view;
  for(let i=0;i<120&&!view.harvest;i++){
    assert.equal(view.decision,null);
    const action=quiet(view);
    assert.ok(action);
    view=await ctx.api("/api/play",{space:action[0],detail:action[1]});
  }
  assert.equal(view.harvest?.phase,"feeding");
  view=await finishHarvest(ctx.api,view);
  // Round 9: field 1 is at 1 grain (its harvest is the last grain, 2 food),
  // field 2 is at 2 grain (regular, 3 food): one mixed harvest.
  for(let i=0;i<120&&!view.harvest;i++){
    assert.equal(view.decision,null);
    assert.equal(view.public.finished,false);
    const action=quiet(view);
    assert.ok(action);
    view=await ctx.api("/api/play",{space:action[0],detail:action[1]});
  }
  assert.equal(view.harvest?.phase,"feeding");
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
  const invalid=await ctx.page.request.post(new URL("/api/harvest",ctx.page.url()).href,{data:{feeding:{...FEED,d113_vegetables:3}}});
  assert.equal(invalid.ok(),false);
  assert.match(await invalid.text(),/D113 allows buying at most 2 vegetables, requested 3/);
  const unchanged=await state(ctx.page);
  assert.deepEqual(unchanged.public,view.public);
  assert.equal(unchanged.harvest.phase,"feeding");
  // One buy takes the discounted last-grain slot first: 食料2 → 野菜1.
  await ctx.reload();
  await openHarvestEditor(ctx.page);
  const input=ctx.page.locator("#d113Vegetables");
  assert.equal(await input.locator("option").count(),3);
  assert.equal(await input.locator('option[value="1"]').textContent(),"食料2 → 野菜1");
  assert.equal(await input.locator('option[value="2"]').textContent(),"食料5 → 野菜2");
  await input.selectOption("1");
  const sent=ctx.page.waitForRequest(req=>req.method()==="POST"&&new URL(req.url()).pathname==="/api/harvest");
  const fed=await confirmHarvestUi(ctx.page);
  assert.equal(fed.ok,true,fed.text);
  assert.equal((await sent).postDataJSON().feeding.d113_vegetables??0,1);
  const done=await finishHarvest(ctx.api,fed.view);
  assert.equal(done.harvest??null,null);
  assert.equal(owner(done).supply.food,preview.supply.food-owed-2);
  assert.equal(owner(done).supply.vegetable,preview.supply.vegetable+1);
  assert.equal(owner(done).supply.grain,preview.supply.grain);
  assert.equal(owner(done).farm[cells[0]].tile.Field.remaining,0);
  assert.equal(owner(done).farm[cells[1]].tile.Field.remaining,1);
  view=done;
  // Round 11: sow the third field. Field 2 is now at 1 grain (last, 2 food),
  // field 3 at 3 grain (regular, 3 food): a second mixed harvest.
  view=await driveUntil(ctx.api,view,v=>ready(v,"grain_utilization"),quiet);
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await ctx.page.locator("#plants").fill(cells[2]+":小麦");
  const planted3=await ctx.uiPost("/api/play",()=>ctx.page.locator("#confirm").click());
  assert.equal(planted3.ok,true,planted3.text);
  view=planted3.view;
  for(let i=0;i<120&&!view.harvest;i++){
    assert.equal(view.decision,null);
    const action=quiet(view);
    assert.ok(action);
    view=await ctx.api("/api/play",{space:action[0],detail:action[1]});
  }
  assert.equal(view.harvest?.phase,"feeding");
  const before2=owner(view), preview2=view.harvest.preview.players[0];
  assert.equal(before2.farm[cells[1]].tile.Field.remaining,1);
  assert.equal(before2.farm[cells[2]].tile.Field.remaining,3);
  assert.equal(preview2.supply.grain,before2.supply.grain+2);
  const quote2=view.feeding_hints?.d113_grain_quote;
  assert.equal(quote2.fields.find(f=>f.cell===cells[1]).remaining,1);
  assert.equal(quote2.fields.find(f=>f.cell===cells[2]).remaining,3);
  await ctx.reload();
  await openHarvestEditor(ctx.page);
  const input2=ctx.page.locator("#d113Vegetables");
  assert.equal(await input2.locator('option[value="2"]').textContent(),"食料5 → 野菜2");
  await input2.selectOption("2");
  const sent2=ctx.page.waitForRequest(req=>req.method()==="POST"&&new URL(req.url()).pathname==="/api/harvest");
  const fed2=await confirmHarvestUi(ctx.page);
  assert.equal(fed2.ok,true,fed2.text);
  assert.equal((await sent2).postDataJSON().feeding.d113_vegetables??0,2);
  const done2=await finishHarvest(ctx.api,fed2.view);
  assert.equal(done2.harvest??null,null);
  assert.equal(owner(done2).supply.food,preview2.supply.food-owed-5);
  assert.equal(owner(done2).supply.vegetable,preview2.supply.vegetable+2);
  assert.equal(owner(done2).supply.grain,preview2.supply.grain);
  assert.equal(owner(done2).farm[cells[1]].tile.Field.remaining,0);
  assert.equal(owner(done2).farm[cells[2]].tile.Field.remaining,2);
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
    await ctx.reload();
    await ctx.openSpace("farmland");
    await ctx.page.locator("#cell").fill(String(cell));
    const plow=await ctx.uiPost("/api/play",()=>ctx.page.locator("#confirm").click());
    assert.equal(plow.ok,true,plow.text);
    view=plow.view;
    assert.ok(owner(view).farm[cell].tile.Field);
    cells.push(cell);
  }
  // Sow vegetables only: the two vegetable seeds spend supply vegetables,
  // and the harvest yields vegetables but no field grain. The card-granted
  // supply grain is never harvested and must not create a D113 slot.
  view=await driveUntil(ctx.api,view,v=>ready(v,"grain_utilization"),quiet);
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await ctx.page.locator("#plants").fill(cells.map(cell=>cell+":野菜").join(","));
  const planted=await ctx.uiPost("/api/play",()=>ctx.page.locator("#confirm").click());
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
  const before=owner(view), preview=view.harvest.preview.players[0];
  assert.equal(preview.supply.vegetable,2, "the two vegetable fields were harvested");
  // Supply grain (card grant minus seeds) is not a field receipt: no quote.
  assert.equal(view.feeding_hints?.d113_grain_quote,undefined);
  // A forced buy with zero field receipts must be rejected atomically.
  const invalid=await ctx.page.request.post(new URL("/api/harvest",ctx.page.url()).href,{data:{feeding:{...FEED,d113_vegetables:1}}});
  assert.equal(invalid.ok(),false);
  assert.match(await invalid.text(),/D113 allows buying at most 0 vegetables, requested 1/);
  const unchanged=await state(ctx.page);
  assert.deepEqual(unchanged.public,view.public);
  assert.equal(unchanged.harvest.phase,"feeding");
  // The editor offers no D113 control when no field grain is harvested.
  await ctx.reload();
  await openHarvestEditor(ctx.page);
  assert.equal(ctx.page.locator("#d113Vegetables").count(),0);
  const fed=await confirmHarvestUi(ctx.page);
  assert.equal(fed.ok,true,fed.text);
  const done=await finishHarvest(ctx.api,fed.view);
  assert.equal(done.harvest??null,null);
  const owed=preview.family*2;
  assert.equal(owner(done).supply.food,preview.supply.food-owed);
  assert.equal(owner(done).supply.vegetable,preview.supply.vegetable);
  assert.equal(owner(done).supply.grain,before.supply.grain, "D113 never touched supply grain");
  assert.deepEqual(ctx.errors,[]);
});
