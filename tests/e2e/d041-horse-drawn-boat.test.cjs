"use strict";

const {test} = require("node:test");
const {runDelivery} = require("./support/d040-d041-delivery.cjs");

for (const late of [false, true]) {
  test("D041: " + (late ? "R14 no future markers" : "actual alternating food/sheep, capacity and replay"),
    {timeout: 360000}, t => runDelivery(t, {card: "D041", good: "food", animal: "sheep", late}));
}
