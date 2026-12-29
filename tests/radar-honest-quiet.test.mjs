// Radar honesty (Dre 2026-12-24): "Possibly stuck (guess)" in
// Needs your decision kept false-alarming on Alpha+Sunraku. A
// page quiet for 10 minutes is usually a long task (subagent /
// tool run), not a stuck agent, and it needs no decision. The
// state is now: 30 quiet minutes, labelled quiet/long-task, and
// never in the decision inbox or bell — only a real approval
// wait is a decision.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (p) => readFileSync(join(root, p), "utf8");
const radar = read("src-tauri/core/src/radar.rs");

// Threshold: 30 quiet minutes (shared by desktop and Android).
assert.ok(/STUCK_AFTER_SECS: u64 = 1800/.test(radar), "desktop 30 min");

console.log("radar-honest-quiet: all assertions passed");
