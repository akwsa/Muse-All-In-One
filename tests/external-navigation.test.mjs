// External-navigation contract (issue #1). On macOS, WKWebView's
// navigation policy fires for hidden third-party iframes (Meta
// pixel, Stripe.js) too, so the on_navigation fallback for a
// non-allowed URL must deny silently — never open the system
// browser, which would leak the user's real IP outside the
// per-account proxy. Real external clicks keep working through
// the extlink init-script signal and the new-window handler.
// Run: node tests/external-navigation.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const lib = readFileSync(join(root, "src-tauri/src/lib.rs"), "utf8").replaceAll("\r\n", "\n");
const extlink = readFileSync(join(root, "src-tauri/core/src/extlink.rs"), "utf8").replaceAll("\r\n", "\n");

let passed = 0;
const ok = (label) => console.log(`PASS ${++passed} ${label}`);

// The buggy fallback shape must not come back in either the
// account webview or the auth popup.
assert.ok(!lib.includes("open_external_system(&app_nav, url)"));
assert.ok(!lib.includes("open_external_system(&app_close, url)"));
ok("on_navigation fallback never opens the system browser (account + auth popup)");

// The account page ends in the short allow list. The popup may hop
// over any https site (connecting Gmail passes through hosts nobody
// can list), through its own policy, and never opens the browser
// from a plain navigation.
assert.equal(lib.split("navigation_allowed(url)\n").length - 1, 1);
assert.ok(lib.includes("extlink::popup_navigation_allowed(url, test_home_active())"));
assert.match(extlink, /pub enum NavigationOutcome/);
assert.match(extlink, /NavigationOutcome::Deny/);
ok("account keeps the silent-deny list, popup has its own https policy");

// The way back to muse.ai must load: it carries the provider's
// answer. Refusing it made every connection end unfinished.
assert.ok(!lib.includes("app_close"));
ok("popup is not cut off on its way back to Muse");

// Genuine clicks still open externally: extlink signal in the
// account page, plus the user-gesture new-window handlers.
assert.equal(lib.split("extlink::parse_signal(url)").length - 1, 1);
assert.ok(lib.includes("open_external_system(&app_popup, &url)"));
assert.match(extlink, /__muse-deck-external\//);
ok("clicked external links still open via signal + new-window handler");

// window.open: a sized popup is a connect flow and stays in the app,
// anything else to another site is a link for the system browser.
const script = extlink.match(/r#"(\(function \(\) \{\n  if \(window\.__museDeckExternalLinks[\s\S]*?)"#/)[1];
const run = (url, name, features) => {
  const out = { opened: [], signals: [], popup: { location: {} } };
  const window = { open: (...a) => (out.opened.push(a), out.popup) };
  const location = { href: "https://muse.ai/", assign: (u) => out.signals.push(u) };
  new Function("window", "location", "document", "navigator", script)(
    window, location, { addEventListener() {} }, { userActivation: { isActive: true } });
  window.open(url, name, features);
  return out;
};
let r = run("https://broker.example/start", "c", "width=500,height=600");
assert.deepEqual([r.opened[0][0], r.popup.location.href, r.signals.length],
  ["about:blank", "https://broker.example/start", 0]);
r = run("https://broker.example/start", "_blank");
assert.deepEqual([r.opened.length, r.signals.length], [0, 1]);
r = run("http://broker.example/start", "_blank", "width=500");
assert.deepEqual([r.opened.length, r.signals.length], [0, 1]);
r = run("https://accounts.google.com/", "_blank", "width=500");
assert.deepEqual([r.opened[0][0], r.signals.length], ["https://accounts.google.com/", 0]);
ok("sized popups stay in the app, plain links go to the browser");

console.log(`\nALL ${passed} CHECKS PASSED`);
