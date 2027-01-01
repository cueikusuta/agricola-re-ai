#!/usr/bin/env node
"use strict";

// Runs one web-e2e shard across several isolated worker stacks: each worker
// gets its own game server, its own Playwright browser server, and a disjoint
// slice of the shard's test files. Servers keep a single game session, so each
// worker talking to its own server is what makes the parallelism safe.

const {spawn} = require("node:child_process");
const fs = require("node:fs");
const net = require("node:net");
const os = require("node:os");
const path = require("node:path");
const {
  FULL_GAME_SHARD,
  assignShards,
  assignWorkers,
  loadDurations,
} = require("./e2e-schedule.cjs");

const root = path.resolve(__dirname, "..");
const e2eDir = path.join(root, "tests", "e2e");

function parseShard(raw) {
  if (!raw) return {index: 1, total: 1};
  const match = /^(\d+)\/(\d+)$/.exec(raw.trim());
  if (!match) throw new Error(`TEST_SHARD must look like N/M, got ${raw}`);
  const index = Number(match[1]);
  const total = Number(match[2]);
  if (index < 1 || total < 1 || index > total) throw new Error(`invalid TEST_SHARD ${raw}`);
  return {index, total};
}

function selectedFiles() {
  const raw = process.env.E2E_TEST_FILES;
  if (!raw || !raw.trim()) return null;
  const files = raw.split(/\r?\n/).map(line => line.trim()).filter(Boolean);
  for (const file of files) {
    if (!/^tests\/e2e\/[^/]+\.test\.cjs$/.test(file)) {
      throw new Error(`E2E_TEST_FILES contains an unsupported path: ${file}`);
    }
  }
  return files;
}

function candidateFiles() {
  const selected = selectedFiles();
  return selected
    ? [...new Set(selected)].sort()
    : fs.readdirSync(e2eDir)
      .filter(name => name.endsWith(".test.cjs"))
      .sort()
      .map(name => path.posix.join("tests", "e2e", name));
}

function freePort() {
  return new Promise((resolve, reject) => {
    const probe = net.createServer();
    probe.once("error", reject);
    probe.listen(0, "127.0.0.1", () => {
      const {port} = probe.address();
      probe.close(() => resolve(port));
    });
  });
}

function waitForServer(url, child, serverLog, timeoutMs) {
  const started = Date.now();
  return new Promise((resolve, reject) => {
    let settled = false;
    const fail = error => {
      if (settled) return;
      settled = true;
      reject(error);
    };
    const tick = () => {
      if (settled) return;
      if (child.exitCode !== null) {
        fail(new Error(`server exited with code ${child.exitCode}\n${serverLog.slice(-4000)}`));
        return;
      }
      fetch(url).then(response => {
        if (settled) return;
        if (response.ok) {
          settled = true;
          resolve();
          return;
        }
        throw new Error(`status ${response.status}`);
      }).catch(() => {
        if (settled) return;
        if (Date.now() - started > timeoutMs) {
          fail(new Error(`server did not become ready within ${timeoutMs}ms\n${serverLog.slice(-4000)}`));
          return;
        }
        setTimeout(tick, 50);
      });
    };
    tick();
  });
}

function startServer(bin, port, logPath) {
  const logStream = fs.createWriteStream(logPath);
  const child = spawn(bin, ["--web"], {
    cwd: root,
    env: {...process.env, AGRICOLA_WEB_PORT: String(port)},
    stdio: ["ignore", "pipe", "pipe"],
  });
  let log = "";
  const probeLines = [];
  let lineBuffer = "";
  const capture = chunk => {
    const text = chunk.toString();
    log += text;
    if (log.length > 8000) log = log.slice(-8000);
    logStream.write(chunk);
    lineBuffer += text;
    const lines = lineBuffer.split("\n");
    lineBuffer = lines.pop();
    for (const line of lines) {
      if (line.includes("HARVEST_PROBE ")) probeLines.push(line);
    }
  };
  child.stdout.on("data", capture);
  child.stderr.on("data", capture);
  child.on("exit", () => logStream.end());
  return {child, getLog: () => log, getProbeLines: () => probeLines};
}

function reportProbeLines(lines, workerLabel) {
  const groups = new Map();
  for (const line of lines) {
    const at = line.indexOf("HARVEST_PROBE ");
    if (at < 0) continue;
    const tokens = line.slice(at + "HARVEST_PROBE ".length).trim().split(/\s+/);
    const path = tokens[0].replace(/^path=/, "");
    if (!groups.has(path)) groups.set(path, {count: 0, labels: new Map()});
    const group = groups.get(path);
    group.count += 1;
    for (const token of tokens.slice(1)) {
      const [label, raw] = token.split(":");
      const value = Number(raw);
      if (!label || !Number.isFinite(value)) continue;
      const cur = group.labels.get(label) || {sum: 0, n: 0};
      cur.sum += value;
      cur.n += 1;
      group.labels.set(label, cur);
    }
  }
  for (const [path, group] of groups) {
    const parts = [...group.labels.entries()]
      .map(([label, s]) => `${label}=${(s.sum / s.n).toFixed(1)}`);
    process.stdout.write(
      `::notice::HARVEST_PROBE_SUMMARY worker=${workerLabel} path=${path} n=${group.count} ${parts.join(" ")}\n`,
    );
  }
}

function prefixLines(stream, target, prefix) {
  let pending = "";
  stream.on("data", chunk => {
    pending += chunk.toString();
    const lines = pending.split("\n");
    pending = lines.pop();
    for (const line of lines) target.write(`${prefix}${line}\n`);
  });
  stream.on("end", () => {
    if (pending) target.write(`${prefix}${pending}\n`);
  });
}

async function startBrowserServer(playwright) {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  return playwright.chromium.launchServer({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
}

async function run() {
  const mode = process.env.E2E_MODE === "all" ? "all" : "shard";
  const testShard = parseShard(process.env.TEST_SHARD);
  const candidates = candidateFiles();
  if (!candidates.length) {
    throw new Error("no test files selected");
  }
  const durations = loadDurations();
  const fullSuite = selectedFiles() === null;
  const fullGameShard = fullSuite && mode === "shard" && testShard.total >= FULL_GAME_SHARD
    ? FULL_GAME_SHARD
    : 0;
  const requestedWorkers = Number(process.env.E2E_WORKERS)
    || Math.min(4, os.availableParallelism ? os.availableParallelism() : os.cpus().length);
  const shardPlan = assignShards(candidates, {
    shardTotal: testShard.total,
    workerCount: Math.max(1, Math.min(requestedWorkers, candidates.length)),
    durations,
    fullGameShard,
  });
  const files = mode === "shard"
    ? shardPlan.shards[testShard.index - 1].files
    : candidates;
  if (!files.length) {
    process.stdout.write(
      `e2e shard ${testShard.index}/${testShard.total} has no selected test files; skipping\n`,
    );
    return;
  }

  const workerCount = Math.max(1, Math.min(requestedWorkers, files.length));
  const [nodeMajor] = process.versions.node.split(".").map(Number);
  const defaultIsolation = nodeMajor >= 24 ? "none" : "";
  const isolation = process.env.E2E_TEST_ISOLATION === "process"
    ? ""
    : (process.env.E2E_TEST_ISOLATION || defaultIsolation);
  const useSharedBrowser = process.env.E2E_SHARED_BROWSER !== "0";
  const bin = process.env.AGRICOLA_WEB_BIN
    || path.join(root, "target", "debug", `agricola-re-ai${process.platform === "win32" ? ".exe" : ""}`);
  if (!fs.existsSync(bin)) {
    throw new Error(`web server binary not found: ${bin} (set AGRICOLA_WEB_BIN or build it first)`);
  }

  const playwright = require(path.join(root, "node_modules", "playwright-core"));
  const artifactsDir = path.join(root, "artifacts");
  fs.mkdirSync(artifactsDir, {recursive: true});

  const buckets = assignWorkers(files, {workerCount, durations});

  const workers = buckets.map((bucket, index) => ({index, bucket}));

  const runWorker = async worker => {
    const {index, bucket} = worker;
    const port = await freePort();
    const label = `[w${index + 1}]`;
    const prefix = workerCount > 1 ? `${label} ` : "";
    const serverLogPath = path.join(artifactsDir, `e2e-worker-${index + 1}-server.log`);
    const server = startServer(bin, port, serverLogPath);
    let browserServer = null;
    try {
      await waitForServer(`http://127.0.0.1:${port}/`, server.child, server.getLog(), 30000);
      if (useSharedBrowser) {
        try {
          browserServer = await startBrowserServer(playwright);
        } catch (error) {
          process.stderr.write(`${label} shared browser unavailable: ${error.message}\n`);
          browserServer = null;
        }
      }
      const reporter = path.relative(root, path.join(__dirname, "e2e-duration-reporter.cjs"))
        .split(path.sep).join("/");
      const args = [
        "--test",
        "--test-concurrency=1",
        "--test-reporter=spec",
        "--test-reporter-destination=stdout",
        `--test-reporter=${reporter.startsWith(".") ? reporter : `./${reporter}`}`,
        "--test-reporter-destination=stdout",
      ];
      if (isolation) args.push(`--test-isolation=${isolation}`);
      args.push(...bucket);
      const env = {
        ...process.env,
        AGRICOLA_WEB_URL: `http://127.0.0.1:${port}/`,
      };
      if (browserServer) env.AGRICOLA_BROWSER_WS = browserServer.wsEndpoint();
      else delete env.AGRICOLA_BROWSER_WS;

      const started = Date.now();
      const testChild = spawn(process.execPath, args, {
        cwd: root,
        env,
        stdio: ["ignore", "pipe", "pipe"],
      });
      prefixLines(testChild.stdout, process.stdout, prefix);
      prefixLines(testChild.stderr, process.stderr, prefix);
      const exitCode = await new Promise((resolve, reject) => {
        testChild.on("error", reject);
        testChild.on("exit", code => resolve(code ?? 1));
      });
      const wallMs = Date.now() - started;
      process.stdout.write(`${label} files=${bucket.length} wall_ms=${wallMs} exit=${exitCode}\n`);
      reportProbeLines(server.getProbeLines(), index + 1);
      return {index, files: bucket.length, wallMs, exitCode};
    } finally {
      if (browserServer) await browserServer.close().catch(() => {});
      if (server.child.exitCode === null) server.child.kill();
    }
  };

  const startedAll = Date.now();
  const results = await Promise.all(workers.map(runWorker));
  const failed = results.filter(result => result.exitCode !== 0);
  process.stdout.write(
    `e2e workers=${workerCount} jobs=${results.length} files=${files.length} `
    + `wall_ms=${Date.now() - startedAll} failed_workers=${failed.length}\n`,
  );
  if (failed.length) process.exitCode = 1;
}

run().catch(error => {
  console.error(error.stack || String(error));
  process.exitCode = 1;
});
