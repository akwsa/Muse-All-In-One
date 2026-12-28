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
const radar = read("src-tauri/src/radar.rs");
const hub = read("android/app/src/main/java/com/musedeck/app/AccountHub.kt");
const kt = read("android/app/src/main/java/com/musedeck/app/MainActivity.kt");
const notif = read(
  "android/app/src/main/java/com/musedeck/app/EventNotifications.kt");

assert.ok(!/Diduga macet|May be stuck/.test(kt), "android label not stuck");
assert.ok(!/diduga macet|may be stuck/i.test(notif),
  "android notification not stuck");

// Threshold: 30 quiet minutes on both platforms.
assert.ok(/STUCK_AFTER_SECS: u64 = 1800/.test(radar), "desktop 30 min");
assert.ok(/STUCK_AFTER_MS = 30L \* 60L \* 1000L/.test(hub), "android 30 min");

// Decision inbox / bell: approval waits only.
assert.ok(/fun AgentStatus\.needsDecision\(\): Boolean =\s*\n?\s*this == AgentStatus\.WAITING_APPROVAL\s*\n/.test(hub),
  "android needsDecision is approval only");

console.log("radar-honest-quiet: all assertions passed");
