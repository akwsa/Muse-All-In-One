// Regression: weekly + referral token line invisible in Accounts.
//
// Reproduced in the real app (Xvfb smoke):
// Probe: scanUsage() and the status send() called
//    location.assign() in the same tick on the first scan — the
//    second navigation overwrote the usage signal, and lastUsage
//    then suppressed every resend. Usage stayed null forever when
//    the account opened/woke on the Usage screen.
import assert from "node:assert";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const read = (p) => readFileSync(new URL(`../${p}`, import.meta.url), "utf8");

// ---- Radar probe script, executed as the page runs it --------
const radar = read("src-tauri/core/src/radar.rs");
const scriptMatch = radar.match(
  /pub fn init_script\(\)[^{]*\{\s*r#"([\s\S]*?)"#\s*\}/,
);
assert.ok(scriptMatch, "radar init_script not found");
const probeScript = scriptMatch[1];

function runProbe({ bodyText, dialogText = "" }) {
  const assigns = [];
  let intervalFn = null;
  const dialogEl = {
    innerText: dialogText,
    getClientRects: () => [{}],
    getAttribute: () => null,
  };
  const sandbox = {
    console,
    location: {
      hostname: "127.0.0.1",
      assign: (url) => assigns.push(url),
    },
    document: {
      readyState: "complete",
      documentElement: {},
      body: { innerText: bodyText },
      querySelectorAll: (sel) =>
        sel.includes("dialog") && dialogText ? [dialogEl] : [],
    },
    MutationObserver: class {
      observe() {}
    },
    getComputedStyle: () => ({
      display: "block",
      visibility: "visible",
      opacity: "1",
    }),
    setInterval: (fn) => {
      intervalFn = fn;
      return 1;
    },
    Date,
  };
  sandbox.window = sandbox;
  vm.createContext(sandbox);
  vm.runInContext(probeScript, sandbox);
  assert.ok(intervalFn, "probe never scheduled its scan");
  return { assigns, scan: () => intervalFn() };
}

const usageBlock = [
  "Usage", "Weekly limit", "3% used", "Resets Monday",
  "Additional tokens", "1B tokens left",
].join("\n");

// First scan on the Usage screen: exactly ONE navigation, and it
// must be the usage signal (a second same-tick assign overwrites
// the first in the webview, losing it permanently).
{
  const { assigns, scan } = runProbe({ bodyText: usageBlock });
  scan();
  assert.deepEqual(
    assigns,
    ["/__muse-deck-agent/usage-w3-a1000"],
    `first scan must send only the usage signal, got ${assigns}`,
  );
  // The deferred status report still goes out on the next scan —
  // deferring must not lose the idle/working radar.
  scan();
  assert.deepEqual(
    assigns,
    ["/__muse-deck-agent/usage-w3-a1000", "/__muse-deck-agent/idle"],
    `second scan must send the deferred status, got ${assigns}`,
  );
  console.log("ok - usage signal not overwritten by status send");
}

// Usage dialog appended after a long chat transcript: the probe
// must still find it (body head slice alone misses the dialog).
{
  const chat = "chat message lorem ipsum dolor sit amet ".repeat(900);
  const { assigns, scan } = runProbe({
    bodyText: `${chat}\n${usageBlock}`,
    dialogText: usageBlock,
  });
  scan();
  assert.deepEqual(
    assigns,
    ["/__muse-deck-agent/usage-w3-a1000"],
    `usage after long chat must be found, got ${assigns}`,
  );
  console.log("ok - usage dialog after long chat found");
}

// Wording variants: percent-left, referral label, comma decimal.
{
  const variant = [
    "Usage", "Weekly usage", "97% remaining", "Resets in 4 days",
    "Referral bonus", "1,5B tokens remaining",
  ].join("\n");
  const { assigns, scan } = runProbe({ bodyText: variant });
  scan();
  assert.deepEqual(
    assigns,
    ["/__muse-deck-agent/usage-w3-a1500"],
    `percent-left + referral variant must parse, got ${assigns}`,
  );
  console.log("ok - percent-left / referral / comma-decimal wording");
}

// No usage text: no invented numbers, status still reports.
{
  const { assigns, scan } = runProbe({ bodyText: "Chat\nhello" });
  scan();
  assert.deepEqual(assigns, ["/__muse-deck-agent/idle"]);
  console.log("ok - no usage text, no invented signal");
}

console.log("usage-probe PASS");
