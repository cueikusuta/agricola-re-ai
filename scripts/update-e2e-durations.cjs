#!/usr/bin/env node
"use strict";

// Rebuilds scripts/e2e-durations.json from web-e2e run logs.
//
// scripts/run-web-e2e-workers.cjs prints one line per worker from
// scripts/e2e-duration-reporter.cjs:
//   [w1] # e2e-file-durations {"tests/e2e/a002-....test.cjs": 1234.5, ...}
// This script collects those lines from one or more runs and stores the median
// duration per test file.
//
// Usage:
//   node scripts/update-e2e-durations.cjs --run 52920744473 [--run ...] [--out path]
//   node scripts/update-e2e-durations.cjs --log ~/run.log

const {execFileSync} = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const {DEFAULT_DURATIONS_PATH} = require("./e2e-schedule.cjs");

const MARKER = "# e2e-file-durations ";

function parseDurationSamples(text) {
  const samples = [];
  for (const line of text.split(/\r?\n/)) {
    const index = line.indexOf(MARKER);
    if (index === -1) continue;
    const payload = line.slice(index + MARKER.length).trim();
    try {
      const parsed = JSON.parse(payload);
      if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) samples.push(parsed);
    } catch {
      // Ignore truncated or non-JSON log lines.
    }
  }
  return samples;
}

function median(values) {
  const sorted = values.filter(value => Number.isFinite(value) && value > 0).sort((a, b) => a - b);
  if (!sorted.length) return null;
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

function buildTable(samples, existing = {}) {
  const byFile = new Map();
  for (const sample of samples) {
    for (const [file, value] of Object.entries(sample)) {
      const ms = Number(value);
      if (!Number.isFinite(ms) || ms <= 0) continue;
      if (!byFile.has(file)) byFile.set(file, []);
      byFile.get(file).push(ms);
    }
  }
  const files = {};
  for (const file of [...new Set([...Object.keys(existing.files || {}), ...byFile.keys()])].sort()) {
    const measured = byFile.has(file) ? median(byFile.get(file)) : null;
    const value = measured !== null ? measured : Number(existing.files && existing.files[file]);
    if (Number.isFinite(value) && value > 0) files[file] = Math.round(value);
  }
  return files;
}

function parseArgs(argv) {
  const args = {runs: [], logs: [], out: DEFAULT_DURATIONS_PATH};
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    const value = argv[i + 1];
    if (flag === "--run") args.runs.push(value), i++;
    else if (flag === "--log") args.logs.push(value), i++;
    else if (flag === "--out") args.out = value, i++;
    else throw new Error(`unknown argument: ${flag}`);
  }
  return args;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  const texts = [];
  for (const run of args.runs) {
    texts.push(execFileSync("gh", ["run", "view", String(run), "--log"], {
      encoding: "utf8",
      maxBuffer: 512 * 1024 * 1024,
    }));
  }
  for (const log of args.logs) texts.push(fs.readFileSync(log, "utf8"));
  const samples = texts.flatMap(parseDurationSamples);
  if (!samples.length) {
    throw new Error("no e2e-file-durations lines found in the given runs/logs");
  }
  let existing = {};
  try {
    existing = JSON.parse(fs.readFileSync(args.out, "utf8"));
  } catch {
    existing = {};
  }
  const files = buildTable(samples, existing);
  const table = {source_runs: args.runs.map(String), files};
  fs.writeFileSync(args.out, `${JSON.stringify(table, null, 2)}\n`);
  const count = Object.keys(files).length;
  process.stdout.write(`wrote ${count} file durations from ${samples.length} worker samples to ${args.out}\n`);
}

if (require.main === module) main();

module.exports = {buildTable, median, parseDurationSamples};
