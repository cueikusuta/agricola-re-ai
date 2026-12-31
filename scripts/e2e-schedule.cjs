#!/usr/bin/env node
"use strict";

// Duration-aware scheduling for tests/e2e/*.test.cjs.
//
// Round-robin assignment ignores how long each file takes, so one worker or
// shard can carry several heavy files (B145, E018, A016...) while others
// finish early. This module assigns files with a greedy longest-processing-
// time-first (LPT) pass over measured per-file durations from
// scripts/e2e-durations.json. Unknown files fall back to the median measured
// duration. Ties break on the file path so every shard computes the same
// plan from the same inputs.

const fs = require("node:fs");
const path = require("node:path");

const DEFAULT_DURATIONS_PATH = path.join(__dirname, "e2e-durations.json");
const FALLBACK_DURATION_MS = 1500;
const FULL_GAME_SHARD = 4;
const FULL_GAME_MS = 38000;

function normalizeKey(file) {
  return String(file).replace(/\\/g, "/").replace(/^\.\//, "");
}

function loadDurations(filePath = process.env.E2E_DURATIONS_FILE || DEFAULT_DURATIONS_PATH) {
  const durations = new Map();
  try {
    const parsed = JSON.parse(fs.readFileSync(filePath, "utf8"));
    const files = parsed && typeof parsed.files === "object" && parsed.files
      ? parsed.files
      : parsed;
    for (const [file, value] of Object.entries(files || {})) {
      const ms = Number(value);
      if (Number.isFinite(ms) && ms > 0) durations.set(normalizeKey(file), ms);
    }
  } catch {
    // Missing or unreadable table: every file uses the fallback duration.
  }
  return durations;
}

function defaultDuration(durations) {
  if (!durations || !durations.size) return FALLBACK_DURATION_MS;
  const sorted = [...durations.values()].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)] || FALLBACK_DURATION_MS;
}

function weightOf(file, durations, fallbackMs) {
  const ms = durations && durations.get(normalizeKey(file));
  return Number.isFinite(ms) && ms > 0 ? ms : fallbackMs;
}

function sortByWeight(files, durations, fallbackMs) {
  return [...files].map(file => ({file, ms: weightOf(file, durations, fallbackMs)}))
    .sort((a, b) => b.ms - a.ms || (a.file < b.file ? -1 : a.file > b.file ? 1 : 0));
}

function assignShards(files, options = {}) {
  const shardTotal = Math.max(1, Number(options.shardTotal) || 1);
  const workerCount = Math.max(1, Number(options.workerCount) || 1);
  const durations = options.durations || new Map();
  const fallbackMs = Number.isFinite(options.defaultMs) ? options.defaultMs : defaultDuration(durations);
  const fullGameShard = Number(options.fullGameShard) || 0;
  const fullGameMs = Number(options.fullGameMs) || FULL_GAME_MS;
  // Full Game runs after the shard's tests and adds fullGameMs to that shard's
  // wall time, while a shard's test wall is roughly its total load divided by
  // workerCount. Weighting the seeded load by workerCount keeps all shards'
  // walls equal instead of giving the Full Game shard a full share of tests.
  const loads = Array.from({length: shardTotal}, (_, i) =>
    fullGameShard === i + 1 ? fullGameMs * workerCount : 0);
  const shardFiles = Array.from({length: shardTotal}, () => []);
  const shardOf = new Map();
  for (const {file, ms} of sortByWeight([...new Set(files.map(normalizeKey))], durations, fallbackMs)) {
    let best = 0;
    for (let i = 1; i < shardTotal; i++) {
      if (loads[i] < loads[best]) best = i;
    }
    loads[best] += ms;
    shardFiles[best].push(file);
    shardOf.set(file, best + 1);
  }
  return {
    shardOf,
    shards: shardFiles.map((list, i) => ({
      shard: i + 1,
      files: [...list].sort(),
      loadMs: loads[i],
      testMs: list.reduce((sum, file) => sum + weightOf(file, durations, fallbackMs), 0),
      fullGameMs: fullGameShard === i + 1 ? fullGameMs : 0,
    })),
  };
}

function assignWorkers(files, options = {}) {
  const normalized = files.map(normalizeKey);
  const workerCount = Math.max(1, Math.min(Number(options.workerCount) || 1, normalized.length || 1));
  const durations = options.durations || new Map();
  const fallbackMs = Number.isFinite(options.defaultMs) ? options.defaultMs : defaultDuration(durations);
  const buckets = Array.from({length: workerCount}, () => []);
  const loads = Array(workerCount).fill(0);
  for (const {file, ms} of sortByWeight(normalized, durations, fallbackMs)) {
    let best = 0;
    for (let i = 1; i < workerCount; i++) {
      if (loads[i] < loads[best]) best = i;
    }
    loads[best] += ms;
    buckets[best].push(file);
  }
  // Run each worker's files in path order, as the previous round-robin
  // assignment did. Reordering test files inside a shared worker server can
  // surface latent cross-file state left behind by earlier files.
  return buckets.map(bucket => bucket.sort());
}

function planSchedule(files, options = {}) {
  const durations = options.durations || loadDurations();
  const fallbackMs = Number.isFinite(options.defaultMs) ? options.defaultMs : defaultDuration(durations);
  const shardTotal = Math.max(1, Number(options.shardTotal) || 1);
  const workerCount = Math.max(1, Number(options.workerCount) || 1);
  const shardPlan = assignShards(files, {...options, durations, defaultMs: fallbackMs});
  const shards = shardPlan.shards.map(shard => {
    const buckets = assignWorkers(shard.files, {workerCount, durations, defaultMs: fallbackMs});
    const workers = buckets.map((bucket, index) => ({
      worker: index + 1,
      files: bucket,
      loadMs: bucket.reduce((sum, file) => sum + weightOf(file, durations, fallbackMs), 0),
    }));
    const workerLoadMs = Math.max(0, ...workers.map(worker => worker.loadMs));
    return {
      ...shard,
      workers,
      workerLoadMs,
      workerMaxMs: workerLoadMs + shard.fullGameMs,
    };
  });
  return {shardTotal, workerCount, defaultMs: fallbackMs, shards};
}

function parseArgs(argv) {
  const args = {
    filesFile: null,
    durationsFile: process.env.E2E_DURATIONS_FILE || DEFAULT_DURATIONS_PATH,
    shards: 1,
    workers: 1,
    fullGameShard: 0,
  };
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    const value = argv[i + 1];
    if (flag === "--files-file") args.filesFile = value, i++;
    else if (flag === "--durations") args.durationsFile = value, i++;
    else if (flag === "--shards") args.shards = Number(value), i++;
    else if (flag === "--workers") args.workers = Number(value), i++;
    else if (flag === "--full-game-shard") args.fullGameShard = Number(value), i++;
    else throw new Error(`unknown argument: ${flag}`);
  }
  return args;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  const files = args.filesFile
    ? fs.readFileSync(args.filesFile, "utf8").split(/\r?\n/).map(line => line.trim()).filter(Boolean)
    : fs.readdirSync(path.join(__dirname, "..", "tests", "e2e"))
      .filter(name => name.endsWith(".test.cjs"))
      .sort()
      .map(name => `tests/e2e/${name}`);
  const plan = planSchedule(files, {
    durations: loadDurations(args.durationsFile),
    shardTotal: args.shards,
    workerCount: args.workers,
    fullGameShard: args.fullGameShard,
  });
  process.stdout.write(`${JSON.stringify(plan, null, 2)}\n`);
}

if (require.main === module) main();

module.exports = {
  DEFAULT_DURATIONS_PATH,
  FALLBACK_DURATION_MS,
  FULL_GAME_SHARD,
  FULL_GAME_MS,
  assignShards,
  assignWorkers,
  loadDurations,
  normalizeKey,
  planSchedule,
};
