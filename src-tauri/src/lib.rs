mod awake;
mod backup;
mod diag;
mod download;
mod extras;
mod forwarder;
mod ip;
mod isolation;
mod leak;
mod lock;
mod media;
mod memory;
mod organize;
#[cfg(target_os = "linux")]
mod page_privacy;
mod pages;
mod profile_file;
mod route;
mod store;
mod tunnel;
mod update;
mod wgconf;

use forwarder::{Forwarder, Upstream};
use muse_core::{autoapprove, autofill, extlink, outbox, radar};
use route::{
    Event, HealthAction, HealthTracker, Phase, ProbeOutcome, ReverifyTracker, RouteMachine,
    RoutePref,
};
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use store::{Account, Store, VpnProfileMeta, MANUAL_PASSWORD_KEY};
use tauri::webview::{
    DownloadEvent, NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse,
    WebviewBuilder,
};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Url, WebviewUrl, WindowBuilder,
};
use tauri_plugin_dialog::DialogExt;

const HOME_URL: &str = "https://muse.ai/";
/// The new-side-chat page. Home is NOT this: muse.ai/ redirects
/// to the account's main chat, so navigating home for "+ New
/// side chat" landed the user in the main chat (field bug).
/// /thread/new opens a fresh side-chat composer; once created
/// (first message) it becomes /thread/<uuid>, which is what
/// the capture poll files. Android twin: NEW_SIDE_CHAT_URL in
/// Organize.kt.
const NEW_SIDE_CHAT_URL: &str = "https://muse.ai/thread/new";
/// UI the account webview must never cover: 52px icon rail + 264px
/// panel, 48px header, nothing below (Docs/ui/DESAIN.md). Keep in sync.
const SIDEBAR_WIDTH: f64 = 316.0;
const TOPBAR_HEIGHT: f64 = 48.0;
/// Browser arguments for every webview on Windows. They must be identical
/// for the shell, account, and auth webviews: WebView2 rejects a webview
/// whose environment options differ from the browser process serving the
/// shared user data folder (ERROR_INVALID_STATE, 0x8007139F). The first
/// flags repeat wry's defaults (setting additional args replaces them);
/// `--disable-quic` keeps account traffic on TCP through the SOCKS5
/// forwarder instead of UDP/QUIC, which cannot use the route.
/// Base browser arguments for every webview on Windows. They must be
/// identical for the shell, account, and auth webviews: WebView2
/// rejects a webview whose environment options differ from the browser
/// process serving the shared user data folder (ERROR_INVALID_STATE,
/// 0x8007139F). The first flags repeat wry's defaults (setting
/// additional args replaces them); `--disable-quic` keeps account
/// traffic on TCP through the SOCKS5 forwarder instead of UDP/QUIC,
/// which cannot use the route. `--accept-lang` is appended at startup
/// from the effective isolation language, so the Accept-Language
/// header matches the spoofed navigator.language; changing the
/// language setting therefore needs an app restart to update the
/// header (the JS-visible language updates immediately).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const WINDOWS_BROWSER_ARGS_BASE: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-quic --webrtc-ip-handling-policy=disable_non_proxied_udp";

/// wry drops `proxy_url()` on Windows once additional browser args
/// are set (issue #3: account pages bypassed the VPN while the app
/// showed "VPN connected"), so the forwarder must be passed
/// explicitly as `--proxy-server` in the shared argument string.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn windows_browser_args(proxy_url: &str, language: Option<&str>) -> String {
    let base_args = format!("{WINDOWS_BROWSER_ARGS_BASE} --proxy-server={proxy_url}");
    match language {
        Some(lang) => {
            let base = lang.split('-').next().unwrap_or(lang);
            if base == lang {
                format!("{base_args} --accept-lang={lang}")
            } else {
                format!("{base_args} --accept-lang={lang},{base}")
            }
        }
        None => base_args,
    }
}

#[cfg(test)]
mod windows_browser_args_tests {
    use super::windows_browser_args;

    #[test]
    fn proxy_server_always_present() {
        for lang in [None, Some("en"), Some("en-US"), Some("id-ID")] {
            let args = windows_browser_args("socks5://127.0.0.1:43123", lang);
            assert!(
                args.contains("--proxy-server=socks5://127.0.0.1:43123"),
                "missing --proxy-server for {lang:?}: {args}"
            );
            assert!(args.contains("--disable-quic"));
        }
    }
}

/// The one proxy every account/auth webview must be created with:
/// the local forwarder, as a validated `socks5://127.0.0.1:<port>`
/// URL. This is fail-closed by construction — callers must refuse
/// to create the webview when this errors. The previous shape,
/// `if let Ok(proxy_url) = Url::parse(..) { builder.proxy_url(..) }`,
/// silently created a direct, unproxied webview on any parse
/// failure: exactly the bypass class of issue #3, on every OS.
/// On macOS/Linux there is no additional-browser-args drop (that
/// argument is Windows-only here and in tauri-runtime-wry), so
/// `proxy_url()` is the whole route: WKWebView applies it via
/// `WKWebsiteDataStore.proxyConfigurations` (macOS 14+, the
/// `macos-proxy` feature) and WebKitGTK via
/// `NetworkProxySettings` Custom on the account's data manager.
fn validated_forwarder_proxy_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "Alamat penerus koneksi lokal tidak sah.".to_string())?;
    let loopback = matches!(url.host_str(), Some("127.0.0.1") | Some("[::1]"));
    if url.scheme() != "socks5"
        || !loopback
        || url.port().is_none_or(|port| port == 0)
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Alamat penerus koneksi lokal tidak sah.".to_string());
    }
    Ok(url)
}

#[cfg(test)]
mod forwarder_proxy_url_tests {
    use super::validated_forwarder_proxy_url;

    #[test]
    fn accepts_only_loopback_socks5_with_port() {
        assert!(validated_forwarder_proxy_url("socks5://127.0.0.1:43123").is_ok());
        for bad in [
            // Anything else would create a webview that bypasses
            // (or misroutes around) the fail-closed forwarder.
            "http://127.0.0.1:43123",
            "socks5://192.168.1.1:43123",
            "socks5://example.com:43123",
            "socks5://127.0.0.1",
            "socks5://127.0.0.1:0",
            "socks5://user:pass@127.0.0.1:43123",
            "not a url",
            "",
        ] {
            assert!(validated_forwarder_proxy_url(bad).is_err(), "{bad:?}");
        }
    }
}

/// Home URL for account pages. `MUSE_DECK_HOME_URL` may override it
/// for local smoke tests, but only to a loopback http URL — never to
/// an arbitrary site, so a stray environment variable cannot point
/// signed-in account webviews somewhere else.
fn home_url() -> String {
    if let Ok(raw) = std::env::var("MUSE_DECK_HOME_URL") {
        if let Ok(url) = Url::parse(&raw) {
            let loopback = matches!(url.host_str(), Some("127.0.0.1") | Some("localhost"));
            if url.scheme() == "http" && loopback {
                return raw;
            }
        }
    }
    HOME_URL.to_string()
}

fn test_home_active() -> bool {
    home_url() != HOME_URL
}

/// New-side-chat URL for a given home: the real
/// https://muse.ai/thread/new, or — while the loopback smoke
/// home is active — the same path on that loopback origin, so
/// smoke tests exercise the identical navigate/capture shape
/// without touching a real account. Query/fragment of a smoke
/// home never ride along.
fn new_side_chat_url_for(home: &str) -> String {
    if home == HOME_URL {
        return NEW_SIDE_CHAT_URL.to_string();
    }
    match Url::parse(home) {
        Ok(mut url) => {
            url.set_path("/thread/new");
            url.set_query(None);
            url.set_fragment(None);
            url.to_string()
        }
        // home_url() only ever returns HOME_URL or a validated
        // loopback URL, so this is unreachable in practice;
        // fall back to the real page, never to home/main chat.
        Err(_) => NEW_SIDE_CHAT_URL.to_string(),
    }
}

fn new_side_chat_url() -> String {
    new_side_chat_url_for(&home_url())
}

#[derive(Clone, Copy)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Default for Bounds {
    fn default() -> Self {
        Bounds {
            x: SIDEBAR_WIDTH,
            y: TOPBAR_HEIGHT,
            width: 964.0,
            height: 752.0,
        }
    }
}

/// An auto-approve click awaiting page confirmation.
struct ApprovedClick {
    card: autoapprove::PendingCard,
    matched_by: autoapprove::MatchedBy,
    /// Someone waits for the outcome: true once the page confirms
    /// the click, false (or dropped) when there was none.
    outcome: Option<tokio::sync::oneshot::Sender<bool>>,
    expires: std::time::Instant,
}

struct AppState {
    store: Mutex<Store>,
    machine: Mutex<RouteMachine>,
    engine: Mutex<Option<tunnel::Tunnel>>,
    bounds: Mutex<Bounds>,
    public_ip: Mutex<Option<String>>,
    direct_ip: Mutex<Option<String>>,
    message: Mutex<Option<String>>,
    route_lock: Arc<Mutex<()>>,
    /// Generation + lock serializing route requests against
    /// applies (see route::RouteGate): bump+persist and
    /// check+flip are each atomic, so a stale apply can never
    /// unblock traffic or re-persist after a newer request.
    route_gate: route::RouteGate,
    forwarder: Arc<Forwarder>,
    /// True while a shell modal is open. Account webviews are native and
    /// layered above the shell, so they must stay hidden then or they
    /// cover the modal and swallow its clicks.
    modal_open: Mutex<bool>,
    /// Linux: the room GTK really gives the webviews, in logical
    /// pixels. On Wayland the window's inner size also counts the
    /// title bar, so it is taller than what the user can see.
    #[cfg(target_os = "linux")]
    webview_room: Mutex<Option<(f64, f64)>>,
    /// Consecutive automatic reconnect attempts since the last manual
    /// route action or long stable connection. Capped so a flapping
    /// tunnel ends in an honest Failed state instead of looping.
    reconnect_attempts: Mutex<u32>,
    leak_port: u16,
    locked: Mutex<bool>,
    lock_attempts: Mutex<u32>,
    lockout_until: Mutex<Option<std::time::Instant>>,
    /// Tell the user after unlocking.
    download_cut_by_lock: std::sync::atomic::AtomicBool,
    last_activity: Mutex<std::time::Instant>,
    /// "Allow once" microphone/camera grants, keyed by
    /// (account, host, kind) with an expiry. Memory only: a once
    /// grant must never survive an app restart.
    media_once: Mutex<std::collections::HashMap<(String, String, String), std::time::Instant>>,
    /// Last prompt emission per (account, host, kind), so a page
    /// retrying in a loop cannot stack permission dialogs.
    media_prompted: Mutex<std::collections::HashMap<(String, String, String), std::time::Instant>>,
    /// Live per-account agent status from page signals (memory
    /// only; unknown after restart until pages report again).
    agent_radar: Mutex<radar::Tracker>,
    /// Loading / ready / failed / crashed per account page.
    pages: Mutex<pages::Tracker>,
    /// Auto-approve cards waiting in the decision inbox (memory
    /// only; still-visible cards re-report after a restart).
    auto_approve_pending: Mutex<Vec<autoapprove::PendingCard>>,
    /// (account, fingerprint) pairs already auto-clicked this
    /// session: one click per card, even if it stays on screen.
    auto_approve_clicked: Mutex<std::collections::HashSet<(String, String)>>,
    /// Clicks Rust approved and is waiting for the page to
    /// confirm; only a confirmed click enters the log. Entries
    /// expire so a stale confirmation cannot log a phantom.
    auto_approve_approved: Mutex<std::collections::HashMap<(String, String), ApprovedClick>>,
    /// Kind of the last route that actually applied, so the
    /// activity log records route *changes* — not the startup
    /// restore or same-kind auto-reconnects.
    last_applied_route_kind: Mutex<Option<&'static str>>,
    /// One in-flight "new side chat" capture (memory only): the
    /// account was opened on the new-chat page and a poll task
    /// watches its webview URL until the created chat's URL
    /// appears, the user cancels, or it times out. Never
    /// persisted — after a restart nothing is being tracked and
    /// the shell must not claim otherwise.
    new_chat_tracking: Mutex<Option<NewChatTracking>>,
    /// Identical Windows browser args for every webview, built once
    /// at startup (includes --accept-lang from isolation settings).
    #[cfg(target_os = "windows")]
    browser_args: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfileSnapshot {
    #[serde(flatten)]
    meta: VpnProfileMeta,
    /// Stored config missing/undecryptable: UI offers Re-import
    /// instead of a Try again that can never succeed.
    needs_reimport: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountSnapshot {
    #[serde(flatten)]
    account: Account,
    /// "active" | "may-need-sign-in" | "never-opened" — derived from
    /// the last page seen. Honest session signal; no quota numbers
    /// exist to show (no stable supported source).
    session_status: String,
    /// Heuristic agent status from page signals: "idle" |
    /// "working" | "done" | "stuck" | "waiting-approval" |
    /// "unknown" (sleeping or not yet reported). Stuck is a
    /// derivation (working, no page change > 10 min), so the
    /// shell labels the radar as an estimate.
    agent_status: radar::AgentStatus,
    // Usage (weekly_used_pct / additional_millions) rides the
    // flattened Account: persisted there, so sleep/restart keep it.
    /// Unix seconds when the current agent status began; null
    /// while unknown.
    status_since: Option<u64>,
    /// Null while sleeping or before the page was opened.
    page_state: Option<pages::PageState>,
    page_error: Option<String>,
}

/// The in-flight new-side-chat capture, as the shell banner
/// needs it. Names are resolved at start time so the banner
/// stays readable even if the project/account is renamed (or
/// deleted — the poll then ends with an honest error event).
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct NewChatTracking {
    /// Poll-task identity; a stale task whose id no longer
    /// matches must never capture into a newer tracking.
    #[serde(skip)]
    id: String,
    project_id: String,
    account_id: String,
    title: String,
    project_name: String,
    account_name: String,
    /// Unix seconds when tracking gives up (timeout event).
    expires_at: u64,
}

/// Outcome of a new-side-chat capture, emitted as
/// "new-side-chat" so the shell can toast it in the UI language.
/// `message` is a machine code ("account-gone", "project-gone",
/// "account-sleeping", "project-full", "save-failed"), never
/// prose — the shell owns the wording.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct NewChatEvent {
    /// "captured" | "already-saved" | "timeout" | "error"
    status: String,
    project_id: String,
    chat_id: Option<String>,
    title: String,
    project_name: String,
    account_name: String,
    message: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    /// Creation order. A command reply and a `state-changed` event can
    /// reach the shell out of order; src/api drops the older one.
    revision: u64,
    accounts: Vec<AccountSnapshot>,
    active_account_id: Option<String>,
    /// How many accounts may run at once (see awake.rs).
    max_awake_accounts: u32,
    /// Suggested name for the next account ("Account 4").
    next_account_name: String,
    profiles: Vec<ProfileSnapshot>,
    selected_profile_id: Option<String>,
    route: RoutePref,
    /// Whether turning "no VPN/proxy mode" off restores a
    /// remembered previous route. A boolean only: the remembered
    /// route's details stay in the backend.
    can_restore_previous_route: bool,
    /// Whether turning the mode off instead falls back to
    /// connecting the selected VPN profile (no previous route
    /// remembered). Kept separate so the shell copy never calls
    /// the fallback a "restore".
    no_vpn_off_connects_vpn_profile: bool,
    phase: Phase,
    public_ip: Option<String>,
    direct_ip: Option<String>,
    message: Option<String>,
    encryption_available: bool,
    manual_password_needs_reentry: bool,
    warnings: Vec<String>,
    theme: String,
    version: String,
    isolation: isolation::IsolationSettings,
    effective_isolation: isolation::EffectiveIsolation,
    zoom: f64,
    check_updates: bool,
    close_to_tray: bool,
    lock_enabled: bool,
    auto_lock_minutes: u32,
    locked: bool,
    media_permissions: Vec<media::MediaPermission>,
    ui_language: Option<String>,
    tour_done: bool,
    whats_new_seen_version: Option<String>,
    needs_onboarding: bool,
    skipped_update_version: Option<String>,
    /// Path of startup-error.txt when a previous startup failure
    /// left one, so the UI can point at the file.
    startup_error_file: Option<String>,
    download_dir: Option<String>,
    notifications_enabled: bool,
    notification_sound: bool,
    sidebar_open: bool,
    /// Recent app events, oldest first, capped at 200. Machine
    /// labels only in detail — never names/e-mails/paths/hosts.
    activity: Vec<store::ActivityEntry>,
    /// Auto-approve cards waiting for the user, oldest
    /// first. Empty unless an account has auto-approve on.
    /// Account folders + projects with saved side chats, in
    /// display order (see organize.rs).
    folders: Vec<organize::AccountFolder>,
    projects: Vec<organize::Project>,
    /// In-flight new-side-chat capture, if any (see
    /// NewChatTracking). The shell shows a cancel banner while
    /// this is set.
    new_chat_tracking: Option<NewChatTracking>,
    pending_auto_approve: Vec<autoapprove::PendingCard>,
    /// Auto-approve click log, oldest first, capped at 200.
    auto_approve_log: Vec<autoapprove::LogEntry>,
}

/// Effective isolation for the current store state (route + selected
/// profile decide what Auto presents).
/// Page-visible isolation values, ignoring the human source label.
/// Reloading account pages when nothing page-visible changed loses
/// composer drafts for no benefit (e.g. renaming a profile whose
/// name does not change Auto detection).
fn effective_values_changed(
    before: &isolation::EffectiveIsolation,
    after: &isolation::EffectiveIsolation,
) -> bool {
    before.timezone != after.timezone
        || before.language != after.language
        || before.geolocation != after.geolocation
        || before.latitude != after.latitude
        || before.longitude != after.longitude
        || before.block_webrtc != after.block_webrtc
}

/// Repair a loaded state file that is valid JSON but internally
/// inconsistent (hand-edited, partially written by an old version,
/// restored from a damaged backup). Backup import already
/// validates; the normal load path did not, so e.g. lock_enabled
/// without a hash stranded the user: Lock now did nothing and
/// changing the password demanded a current password that could
/// never verify. Route preference is deliberately NOT rewritten:
/// a missing alt profile must fail closed, never fall to Direct.
fn sanitize_loaded_state(state: &mut store::State) {
    if state.lock_enabled
        && state
            .lock_hash
            .as_deref()
            .map(str::trim)
            .filter(|hash| !hash.is_empty())
            .is_none()
    {
        state.lock_enabled = false;
        state.lock_hash = None;
        state.auto_lock_minutes = 0;
    }
    if !matches!(state.auto_lock_minutes, 0 | 1 | 5 | 15 | 30 | 60) {
        state.auto_lock_minutes = 0;
    }
    state.zoom = if state.zoom.is_finite() {
        state.zoom.clamp(0.5, 1.5)
    } else {
        1.0
    };
    if !matches!(state.theme.as_str(), "auto" | "light" | "dark") {
        state.theme = "auto".to_string();
    }
    state.sanitize_activity();
    if let Some(lang) = &state.ui_language {
        if !matches!(lang.as_str(), "en" | "id") {
            state.ui_language = None;
        }
    }
    state.isolation = state.isolation.clone().sanitized();
    state.max_awake_accounts = awake::clamp(state.max_awake_accounts);
    if !state
        .active_account_id
        .as_ref()
        .is_some_and(|id| state.accounts.iter().any(|a| &a.id == id))
    {
        state.active_account_id = state.accounts.first().map(|a| a.id.clone());
    }
    if !state
        .selected_profile_id
        .as_ref()
        .is_some_and(|id| state.profiles.iter().any(|p| &p.id == id))
    {
        state.selected_profile_id = state.profiles.first().map(|p| p.id.clone());
    }
    let account_ids: Vec<String> = state.accounts.iter().map(|a| a.id.clone()).collect();
    state.media_permissions.retain(|permission| {
        account_ids.contains(&permission.account_id)
            && matches!(permission.decision.as_str(), "allow" | "block")
            && media::valid_kind(&permission.kind)
            && media::sanitize_host(&permission.host).is_some()
    });
    // Auto-approve: remembered cards are re-validated on load. The
    // enabled flag is the user's own stored choice and survives;
    // backup import is the path that forces it off (backup.rs).
    for account in &mut state.accounts {
        account.auto_approve = std::mem::take(&mut account.auto_approve).sanitized(false);
    }
    state.auto_approve_log = autoapprove::sanitize_log(std::mem::take(&mut state.auto_approve_log));
    state
        .auto_approve_log
        .retain(|entry| account_ids.contains(&entry.account_id));
    state.sanitize_organize();
    // A remembered previous route pointing at a deleted profile
    // must not be restored by the no-VPN toggle after a restart.
    state.sanitize_previous_route();
}

fn current_effective(store: &Store) -> isolation::EffectiveIsolation {
    let selected = store
        .state
        .selected_profile_id
        .as_ref()
        .and_then(|id| store.state.profiles.iter().find(|p| &p.id == id));
    isolation::effective(&store.state.isolation, &store.state.route, selected)
}

/// Effective isolation for one account: the global values plus that
/// account's microphone/camera decision state for muse.ai.
fn current_effective_for(store: &Store, account_id: &str) -> isolation::EffectiveIsolation {
    let mut eff = current_effective(store);
    eff.microphone = media::script_state(
        &store.state.media_permissions,
        account_id,
        "microphone",
        test_home_active(),
    )
    .to_string();
    eff.camera = media::script_state(
        &store.state.media_permissions,
        account_id,
        "camera",
        test_home_active(),
    )
    .to_string();
    eff
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Append one activity-log entry and persist it. Best effort: the
/// in-memory entry still reaches the next snapshot/save if this
/// write fails. Callers pass machine labels only as detail —
/// never account names, e-mails, file names/paths, hosts, or IPs.
fn record_activity(app: &AppHandle, kind: &str, account_id: Option<&str>, detail: &str) {
    let state = app.state::<AppState>();
    let mut store = state.store.lock().unwrap();
    if store
        .state
        .record_activity(kind, account_id, detail, now_secs())
    {
        let _ = store.save_state();
    }
}

/// Apply one agent-status signal from an account page. The account
/// id comes from the webview's own Rust closure — the signal
/// itself carries no id, so a page cannot report for another
/// account. Unknown/deleted/sleeping accounts are ignored.
fn apply_agent_signal(app: &AppHandle, account_id: &str, signal: radar::PageSignal) {
    let state = app.state::<AppState>();
    let known_awake = {
        let store = state.store.lock().unwrap();
        store
            .state
            .accounts
            .iter()
            .any(|a| a.id == account_id && !a.sleeping)
    };
    if !known_awake {
        return;
    }
    if let radar::PageSignal::Usage {
        weekly_used_pct,
        additional_millions,
    } = signal
    {
        // Persist on the account itself: the token line must
        // survive sleep and restart, not live only in radar RAM.
        let mut store = state.store.lock().unwrap();
        let mut changed = false;
        if let Some(account) = store.state.accounts.iter_mut().find(|a| a.id == account_id) {
            // Partial scans merge (Unknown keeps the known half);
            // a complete scan that proved a section gone
            // (Absent) clears it, so an expired bonus does not
            // ghost in the row forever.
            let merged_weekly = weekly_used_pct.merge(account.weekly_used_pct);
            let merged_additional = additional_millions.merge(account.additional_millions);
            // An open Usage screen reports every 30 s; saving the
            // time once a minute is enough.
            let now = now_secs();
            let stale = account
                .usage_seen_at
                .is_none_or(|seen| now.saturating_sub(seen) >= 60);
            if stale
                || account.weekly_used_pct != merged_weekly
                || account.additional_millions != merged_additional
            {
                account.weekly_used_pct = merged_weekly;
                account.additional_millions = merged_additional;
                account.usage_seen_at = Some(now);
                changed = true;
            }
        }
        if changed {
            let _ = store.save_state();
            drop(store);
            emit_state(app);
        }
        return;
    }
    let changed = state
        .agent_radar
        .lock()
        .unwrap()
        .apply(account_id, signal, now_secs());
    if changed {
        emit_state(app);
    }
}

/// Gates that must all be open before auto-approve may click or
/// even collect a pending card: the account exists and is awake,
/// the app is unlocked, and route traffic is allowed (not
/// fail-closed blocked). The enabled flag itself is checked by
/// `autoapprove::decide`.
fn auto_approve_gates_open(app: &AppHandle, account_id: &str) -> bool {
    let state = app.state::<AppState>();
    if *state.locked.lock().unwrap() {
        return false;
    }
    if !state.machine.lock().unwrap().traffic_allowed() {
        return false;
    }
    let store = state.store.lock().unwrap();
    store
        .state
        .accounts
        .iter()
        .any(|a| a.id == account_id && !a.sleeping)
}

/// Push the on/off flag into one account page (toggle
/// change, page load). The webview is never recreated; the page
/// script re-scans immediately so a waiting card
/// proceeds without a reload.
fn refresh_auto_approve(app: &AppHandle, account_id: &str) {
    let enabled = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store
            .state
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .map(|a| a.auto_approve.enabled)
            .unwrap_or(false)
    };
    if let Some(webview) = app.get_webview(&account_label(account_id)) {
        let _ = webview.eval(autoapprove::update_script(enabled, test_home_active()));
    }
}

/// Forget pending/approved auto-approve state for one account
/// (sleep, delete, clear data): a stale card must not click or
/// sit in the inbox after its page is gone.
fn forget_auto_approve(app: &AppHandle, account_id: &str) {
    let state = app.state::<AppState>();
    state
        .auto_approve_pending
        .lock()
        .unwrap()
        .retain(|card| card.account_id != account_id);
    state
        .auto_approve_approved
        .lock()
        .unwrap()
        .retain(|(id, _), _| id != account_id);
    state
        .auto_approve_clicked
        .lock()
        .unwrap()
        .retain(|(id, _)| id != account_id);
}

fn clear_auto_approve_state(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.auto_approve_pending.lock().unwrap().clear();
    state.auto_approve_approved.lock().unwrap().clear();
    state.auto_approve_clicked.lock().unwrap().clear();
}

/// Eval the fingerprint-bound click script into the account
/// page. The caller has already recorded the approved click;
/// the page confirms back over the signal channel and only then
/// does the click enter the log.
fn eval_auto_approve_click(app: &AppHandle, card: &autoapprove::PendingCard) {
    if let Some(webview) = app.get_webview(&account_label(&card.account_id)) {
        let _ = webview.eval(autoapprove::click_script(&card.report, test_home_active()));
    }
}

/// Re-evaluate one account's pending cards after it was switched on
/// or a card was remembered: what no longer needs asking is clicked
/// now; the rest stays in the inbox.
fn reevaluate_pending_auto_approve(app: &AppHandle, account_id: &str) {
    if !auto_approve_gates_open(app, account_id) {
        return;
    }
    let config = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        let Some(account) = store.state.accounts.iter().find(|a| a.id == account_id) else {
            return;
        };
        account.auto_approve.clone()
    };
    let state = app.state::<AppState>();
    let mut to_click: Vec<(autoapprove::PendingCard, autoapprove::MatchedBy)> = Vec::new();
    {
        let mut pending = state.auto_approve_pending.lock().unwrap();
        let clicked = state.auto_approve_clicked.lock().unwrap();
        pending.retain_mut(|card| {
            // A card that ignored its click stays for the user.
            if card.account_id != account_id
                || clicked.contains(&(card.account_id.clone(), card.fingerprint.clone()))
            {
                return true;
            }
            let verdict = autoapprove::judge(&card.report);
            if let Some(matched_by) = autoapprove::decide(&config, &verdict) {
                to_click.push((card.clone(), matched_by));
                return false;
            }
            true
        });
    }
    for (card, matched_by) in to_click {
        let key = (card.account_id.clone(), card.fingerprint.clone());
        state.auto_approve_approved.lock().unwrap().insert(
            key,
            ApprovedClick {
                card: card.clone(),
                matched_by,
                outcome: None,
                expires: std::time::Instant::now() + std::time::Duration::from_secs(30),
            },
        );
        eval_auto_approve_click(app, &card);
    }
}

/// Apply one auto-approve signal from an account page. The
/// account id comes from the webview's own Rust closure and the
/// chat path from the webview's current URL — neither is taken
/// from the page payload, so one account's page cannot report
/// for another account or another chat.
fn handle_auto_approve_signal(app: &AppHandle, account_id: &str, signal: autoapprove::Signal) {
    let state = app.state::<AppState>();
    match signal {
        autoapprove::Signal::Card(report) => {
            if !auto_approve_gates_open(app, account_id) {
                return;
            }
            let key = (account_id.to_string(), report.fingerprint.clone());
            {
                // A click is on its way. One that was never confirmed
                // (the page reloaded) stops counting after 30 s.
                let mut approved = state.auto_approve_approved.lock().unwrap();
                approved.retain(|_, click| click.expires > std::time::Instant::now());
                if approved.contains_key(&key) {
                    return;
                }
            }
            let config = {
                let store = state.store.lock().unwrap();
                let Some(account) = store.state.accounts.iter().find(|a| a.id == account_id) else {
                    return;
                };
                account.auto_approve.clone()
            };
            if !config.enabled {
                return;
            }
            // Chat identity from the webview itself: only a
            // muse.ai path (or the loopback smoke home) counts.
            let chat = app
                .get_webview(&account_label(account_id))
                .and_then(|webview| webview.url().ok())
                .filter(|url| radar::signal_host_allowed(url, test_home_active()))
                .map(|url| url.path().to_string())
                .and_then(|path| autoapprove::sanitize_chat(&path))
                .unwrap_or_default();
            let verdict = autoapprove::judge(&report);
            let mut card = autoapprove::PendingCard::new(account_id, report, chat, now_secs());
            // Already clicked and still on screen: the click did not
            // help, so clicking again is not the answer.
            let stuck = state.auto_approve_clicked.lock().unwrap().contains(&key);
            if stuck {
                card.reason = Some(autoapprove::Reason::Unclear);
                card.can_allow = false;
            }
            match autoapprove::decide(&config, &verdict).filter(|_| !stuck) {
                Some(matched_by) => {
                    state.auto_approve_approved.lock().unwrap().insert(
                        key,
                        ApprovedClick {
                            card: card.clone(),
                            matched_by,
                            outcome: None,
                            expires: std::time::Instant::now() + std::time::Duration::from_secs(30),
                        },
                    );
                    // The card is being clicked; it must not also
                    // sit in the inbox.
                    state.auto_approve_pending.lock().unwrap().retain(|p| {
                        !(p.account_id == account_id && p.fingerprint == card.fingerprint)
                    });
                    eval_auto_approve_click(app, &card);
                    emit_state(app);
                }
                None => {
                    let mut pending = state.auto_approve_pending.lock().unwrap();
                    // Prune stale cards (page moved on without a
                    // gone signal) and cap per account.
                    let cutoff = now_secs().saturating_sub(30 * 60);
                    pending.retain(|p| p.first_seen >= cutoff);
                    if let Some(existing) = pending
                        .iter_mut()
                        .find(|p| p.account_id == account_id && p.fingerprint == card.fingerprint)
                    {
                        // Same card, freshly judged.
                        card.first_seen = existing.first_seen;
                        *existing = card;
                    } else {
                        let mine = pending
                            .iter()
                            .filter(|p| p.account_id == account_id)
                            .count();
                        if mine < autoapprove::PENDING_CAP {
                            pending.push(card);
                        }
                    }
                    drop(pending);
                    emit_state(app);
                }
            }
        }
        autoapprove::Signal::Clicked(fingerprint) => {
            let key = (account_id.to_string(), fingerprint);
            let approved = state
                .auto_approve_approved
                .lock()
                .unwrap()
                .remove(&key)
                .filter(|approved| approved.expires > std::time::Instant::now());
            // Only a click Rust approved (and the page confirmed
            // in time) is logged and marked done. A forged
            // confirmation logs nothing.
            if let Some(approved) = approved {
                state.auto_approve_clicked.lock().unwrap().insert(key);
                {
                    let mut store = state.store.lock().unwrap();
                    let summary = approved.card.stored_summary();
                    // Allowed by hand: the same request runs by
                    // itself from now on.
                    if approved.matched_by == autoapprove::MatchedBy::You {
                        let account = store.state.accounts.iter_mut().find(|a| a.id == account_id);
                        let same = autoapprove::judge(&approved.card.report).same;
                        if let (Some(account), Some(id)) = (account, same) {
                            account.auto_approve.remember(autoapprove::AllowedCard {
                                id,
                                label: approved.card.question(),
                                ts: now_secs(),
                            });
                        }
                    }
                    autoapprove::push_log(
                        &mut store.state.auto_approve_log,
                        autoapprove::LogEntry {
                            ts: now_secs(),
                            account_id: account_id.to_string(),
                            site: approved.card.sites.first().cloned().unwrap_or_default(),
                            category: approved.card.category.clone(),
                            chat: approved.card.chat.clone(),
                            summary,
                            matched_by: approved.matched_by.as_str().to_string(),
                        },
                    );
                    let _ = store.save_state();
                }
                if let Some(outcome) = approved.outcome {
                    let _ = outcome.send(true);
                    reevaluate_pending_auto_approve(app, account_id);
                }
                emit_state(app);
            }
        }
        autoapprove::Signal::ClickMissed(fingerprint) => {
            // Card changed/vanished before the click landed: no
            // log, and the next re-report decides afresh. Dropping
            // the entry also tells whoever waits for the outcome.
            state
                .auto_approve_approved
                .lock()
                .unwrap()
                .remove(&(account_id.to_string(), fingerprint));
        }
        autoapprove::Signal::Gone(fingerprint) => {
            // The same question asked again later is a new card.
            state
                .auto_approve_clicked
                .lock()
                .unwrap()
                .remove(&(account_id.to_string(), fingerprint.clone()));
            let mut pending = state.auto_approve_pending.lock().unwrap();
            let before = pending.len();
            pending.retain(|p| !(p.account_id == account_id && p.fingerprint == fingerprint));
            let changed = pending.len() != before;
            drop(pending);
            if changed {
                emit_state(app);
            }
        }
    }
}

fn snapshot(app: &AppHandle) -> Snapshot {
    static REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    // Taken before any state is read: a higher number then always
    // means "read later", so the newest one holds every change.
    let revision = REVISION.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    let state = app.state::<AppState>();
    let phase = state.machine.lock().unwrap().phase;
    let public_ip = state.public_ip.lock().unwrap().clone();
    let direct_ip = state.direct_ip.lock().unwrap().clone();
    let message = state.message.lock().unwrap().clone();
    let locked = *state.locked.lock().unwrap();
    let radar = state.agent_radar.lock().unwrap();
    let pages = state.pages.lock().unwrap();
    let pending_auto_approve = state.auto_approve_pending.lock().unwrap().clone();
    let now = now_secs();
    let new_chat_tracking = state.new_chat_tracking.lock().unwrap().clone();
    let store = state.store.lock().unwrap();
    Snapshot {
        revision,
        accounts: store
            .state
            .accounts
            .iter()
            .map(|account| {
                // Sleeping accounts have no page to report: unknown,
                // whatever the tracker last heard before the sleep.
                let (agent_status, status_since) = if account.sleeping {
                    (radar::AgentStatus::Unknown, None)
                } else {
                    radar.view(&account.id, now)
                };
                let (page_state, page_error) = if account.sleeping {
                    (None, None)
                } else {
                    pages.view(&account.id)
                };
                AccountSnapshot {
                    page_state,
                    page_error,
                    session_status: match &account.last_url {
                        None => "never-opened".to_string(),
                        Some(url) if looks_like_sign_in_url(url) => "may-need-sign-in".to_string(),
                        Some(_) => "active".to_string(),
                    },
                    agent_status,
                    status_since,
                    account: account.clone(),
                }
            })
            .collect(),
        active_account_id: store.state.active_account_id.clone(),
        max_awake_accounts: store.state.max_awake_accounts,
        next_account_name: store.state.next_account_name(),
        profiles: store
            .state
            .profiles
            .iter()
            .map(|meta| ProfileSnapshot {
                needs_reimport: store.profile_needs_reimport(&meta.id),
                meta: meta.clone(),
            })
            .collect(),
        selected_profile_id: store.state.selected_profile_id.clone(),
        route: store.state.route.clone(),
        can_restore_previous_route: store.state.has_restorable_previous_route(),
        no_vpn_off_connects_vpn_profile: store.state.no_vpn_off_falls_back_to_vpn(),
        phase,
        public_ip,
        direct_ip,
        message,
        encryption_available: store.encryption_available(),
        manual_password_needs_reentry: store.vault_entry_status(MANUAL_PASSWORD_KEY)
            == store::VaultEntryStatus::Undecryptable,
        warnings: store.warnings.clone(),
        theme: store.state.theme.clone(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        isolation: store.state.isolation.clone(),
        effective_isolation: current_effective(&store),
        zoom: store.state.zoom,
        check_updates: store.state.check_updates && update::UPDATES_ENABLED,
        close_to_tray: store.state.close_to_tray,
        lock_enabled: store.state.lock_enabled,
        auto_lock_minutes: store.state.auto_lock_minutes,
        locked,
        media_permissions: store.state.media_permissions.clone(),
        ui_language: store.state.ui_language.clone(),
        tour_done: store.state.tour_done,
        whats_new_seen_version: store.state.whats_new_seen_version.clone(),
        needs_onboarding: store.fresh_install || store.state.onboarded == Some(false),
        skipped_update_version: store.state.skipped_update_version.clone(),
        startup_error_file: diag::existing_startup_error(store.data_dir())
            .map(|p| p.to_string_lossy().to_string()),
        download_dir: store.state.download_dir.clone(),
        notifications_enabled: store.state.notifications_enabled,
        notification_sound: store.state.notification_sound,
        sidebar_open: store.state.sidebar_open,
        activity: store.state.activity.clone(),
        folders: store.state.folders.clone(),
        projects: store.state.projects.clone(),
        new_chat_tracking,
        pending_auto_approve,
        auto_approve_log: store.state.auto_approve_log.clone(),
    }
}

fn emit_state(app: &AppHandle) {
    let snap = snapshot(app);
    if let Some(tray) = app.tray_by_id("main") {
        let status = tray_tooltip(
            if snap.ui_language.as_deref() == Some("en") {
                "en"
            } else {
                "id"
            },
            snap.locked,
            snap.phase,
            snap.route.kind_label(),
            snap.public_ip.as_deref(),
        );
        let _ = tray.set_tooltip(Some(status));
    }
    let _ = app.emit("state-changed", snap);
}

fn toast(app: &AppHandle, text: &str) {
    let _ = app.emit("toast", text.to_string());
}

/// Hand an external http/https link to the system browser. Failures
/// are surfaced as a toast instead of dying silently — a click that
/// does nothing is the bug this replaces.
fn open_external_system(app: &AppHandle, url: &Url) {
    let Some(target) = extlink::external_target(url) else {
        return;
    };
    if let Err(error) = tauri_plugin_opener::open_url(&target, None::<&str>) {
        toast(
            app,
            &format!("Tautan tidak bisa dibuka di browser: {error}"),
        );
    }
}

/// System notification for app events (route drop/reconnect,
/// download finished). Respects the user's toggle; the optional
/// sound is played by the shell on the emitted event.
fn notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let (enabled, sound) = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        (
            store.state.notifications_enabled,
            store.state.notification_sound,
        )
    };
    if !enabled {
        return;
    }
    let _ = app.notification().builder().title(title).body(body).show();
    if sound {
        let _ = app.emit("notification-sound", ());
    }
}

fn user_agent() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    }
    #[cfg(target_os = "macos")]
    {
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    }
}

/// Title of a popup window: the site it shows and the account it
/// belongs to.
fn popup_title(host: Option<&str>, account: &str) -> String {
    match host {
        Some(host) => format!("{host} · {account}"),
        None => format!("Menunggu Muse · {account}"),
    }
}

/// How far a popup got: out to another site, and back to Muse.
#[derive(Default)]
struct PopupTrip {
    left: bool,
    returned: bool,
}

impl PopupTrip {
    fn arrived(&mut self, scheme: &str, on_muse: bool) {
        if scheme == "about" {
            return;
        }
        self.returned = self.left && on_muse;
        self.left |= !on_muse;
    }
}

/// Muse closes its own popup when a connection is done, and the page
/// behind it goes on by itself: nothing to do here. Only a sign-in
/// that came back while the account still shows the sign-in page gets
/// help: close the popup and reload the account.
fn finish_sign_in_popup(window: &tauri::WebviewWindow, account_id: &str) {
    let app = window.app_handle().clone();
    let popup = window.label().to_string();
    let account = account_label(account_id);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let Some(page) = app.get_webview(&account) else {
            return;
        };
        if !page
            .url()
            .is_ok_and(|url| looks_like_sign_in_url(url.as_str()))
        {
            return;
        }
        if let Some(window) = app.get_webview_window(&popup) {
            if window.url().is_ok_and(|url| is_account_page_url(&url)) {
                let _ = window.close();
                let _ = page.reload();
            }
        }
    });
}

/// `window.close()` from the page only destroys the page widget; close
/// the window with it instead of leaving an empty frame.
#[cfg(target_os = "linux")]
fn close_with_page(window: &tauri::WebviewWindow) {
    use gtk::prelude::WidgetExt;
    let (app, label) = (window.app_handle().clone(), window.label().to_string());
    let _ = window.with_webview(move |platform| {
        watch_input(&app, &platform.inner());
        platform.inner().connect_destroy(move |_| {
            if let Some(window) = app.get_webview_window(&label) {
                let _ = window.close();
            }
        });
    });
}

/// Hosts allowed to navigate inside an account webview: Muse itself and
/// the identity providers its sign-in flow redirects through. The
/// policy itself lives in extlink (see `navigation_outcome` for why
/// a non-allowed navigation is denied silently, never handed to
/// the system browser).
fn navigation_allowed(url: &Url) -> bool {
    matches!(
        extlink::navigation_outcome(url, test_home_active()),
        extlink::NavigationOutcome::AllowInApp
    )
}

/// A page worth remembering as the account's last_url and reopening
/// on wake/restart: muse.ai itself (or the loopback smoke home).
/// Identity-provider URLs must never be persisted here — they carry
/// OAuth query parameters into state.json and reopening one on
/// restart lands on a stale sign-in page instead of Muse. The leak
/// page is excluded for the same reopen reason.
fn is_account_page_url(url: &Url) -> bool {
    if test_home_active()
        && url.scheme() == "http"
        && matches!(url.host_str(), Some("127.0.0.1") | Some("localhost"))
    {
        return true;
    }
    url.scheme() == "https"
        && url
            .host_str()
            .map(|host| {
                let host = host.to_ascii_lowercase();
                host == "muse.ai" || host.ends_with(".muse.ai")
            })
            .unwrap_or(false)
}

/// Where an account page opens: its last Muse page, or Muse home.
fn account_start_url(account: &Account) -> Url {
    account
        .last_url
        .as_deref()
        .and_then(|u| Url::parse(u).ok())
        .filter(is_account_page_url)
        .unwrap_or_else(|| Url::parse(&home_url()).unwrap())
}

/// Last URL looks like a sign-in page: an exact path segment, so
/// /author or ?next=/login does not flag a healthy session.
fn looks_like_sign_in_url(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    url.path_segments()
        .map(|mut segments| {
            segments.any(|segment| {
                matches!(
                    segment.to_ascii_lowercase().as_str(),
                    "login" | "signin" | "sign-in" | "auth"
                )
            })
        })
        .unwrap_or(false)
}

fn account_label(account_id: &str) -> String {
    format!("account-{account_id}")
}

#[allow(dead_code)] // used on Windows/macOS profile removal
fn profile_bytes(account: &Account) -> [u8; 16] {
    uuid::Uuid::parse_str(&account.profile_id)
        .map(|u| *u.as_bytes())
        .unwrap_or([0u8; 16])
}

fn apply_profile(
    builder: WebviewBuilder<tauri::Wry>,
    store: &Store,
    account: &Account,
) -> WebviewBuilder<tauri::Wry> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let _ = store;
        builder.profile_identifier(profile_bytes(account))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        builder.data_directory(store.account_data_dir(&account.id))
    }
}

/// Native permission policy for account/auth webviews.
///
/// Microphone and camera are decided per account+host from the stored
/// decisions (`media.rs`); an unknown request is denied immediately —
/// the handler is synchronous on the UI thread, so it cannot wait for
/// a dialog — while the shell shows an Allow once / Always / Block
/// prompt. After allowing, the user taps the mic again and the stored
/// (or once) grant answers Allow. Only muse.ai hosts may prompt;
/// identity-provider pages in the same profile are denied silently.
/// Geolocation follows the isolation setting (native allow only for
/// System; Block/Fake are answered by the isolation script).
/// Everything else stays denied.
fn handle_permission_request(
    app: &AppHandle,
    account_id: &str,
    host: Option<&str>,
    kind: PermissionKind,
) -> PermissionResponse {
    let media_kind = match kind {
        PermissionKind::Microphone => Some("microphone"),
        PermissionKind::Camera => Some("camera"),
        PermissionKind::Geolocation => {
            // Same locked + host gates as mic/camera below: while
            // locked the hidden page's JS keeps running and must
            // not collect the real position to upload after
            // unlock, and identity-provider pages never get it.
            if *app.state::<AppState>().locked.lock().unwrap() {
                return PermissionResponse::Deny;
            }
            let host_ok = host.and_then(media::sanitize_host).is_some_and(|host| {
                media::host_may_prompt(&host)
                    || (test_home_active() && matches!(host.as_str(), "127.0.0.1" | "localhost"))
            });
            if !host_ok {
                return PermissionResponse::Deny;
            }
            let state = app.state::<AppState>();
            let store = state.store.lock().unwrap();
            return if store.state.isolation.geolocation == "system" {
                PermissionResponse::Allow
            } else {
                PermissionResponse::Deny
            };
        }
        _ => None,
    };
    let Some(media_kind) = media_kind else {
        return PermissionResponse::Deny;
    };
    // Locked: no capture at all, not even a stored Always grant.
    // The page is hidden and traffic blocked, but its JS keeps
    // running and could record now and upload after unlock.
    if *app.state::<AppState>().locked.lock().unwrap() {
        return PermissionResponse::Deny;
    }
    let Some(host) = host.and_then(media::sanitize_host) else {
        return PermissionResponse::Deny;
    };
    // Loopback may prompt only under the local smoke-test home page
    // (MUSE_DECK_HOME_URL), never in production.
    let test_loopback = test_home_active() && matches!(host.as_str(), "127.0.0.1" | "localhost");
    if !media::host_may_prompt(&host) && !test_loopback {
        return PermissionResponse::Deny;
    }
    let state = app.state::<AppState>();
    let stored = {
        let store = state.store.lock().unwrap();
        media::lookup(
            &store.state.media_permissions,
            account_id,
            &host,
            media_kind,
        )
        .map(str::to_string)
    };
    match stored.as_deref() {
        Some("allow") => return PermissionResponse::Allow,
        Some("block") => return PermissionResponse::Deny,
        _ => {}
    }
    let key = (account_id.to_string(), host.clone(), media_kind.to_string());
    let now = std::time::Instant::now();
    {
        let mut once = state.media_once.lock().unwrap();
        once.retain(|_, expiry| *expiry > now);
        if once.contains_key(&key) {
            return PermissionResponse::Allow;
        }
    }
    // Unknown: deny this attempt and ask in the shell (throttled so a
    // retrying page cannot stack dialogs).
    let should_prompt = {
        let mut prompted = state.media_prompted.lock().unwrap();
        let recent = prompted
            .get(&key)
            .is_some_and(|at| now.duration_since(*at) < std::time::Duration::from_secs(30));
        if !recent {
            prompted.insert(key, now);
        }
        !recent
    };
    if should_prompt {
        let account_name = {
            let store = state.store.lock().unwrap();
            store
                .state
                .accounts
                .iter()
                .find(|a| a.id == account_id)
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Akun".to_string())
        };
        let _ = app.emit(
            "media-permission-request",
            serde_json::json!({
                "accountId": account_id,
                "accountName": account_name,
                "host": host,
                "kind": media_kind,
            }),
        );
    }
    PermissionResponse::Deny
}

/// One download policy for account views and sign-in popups alike.
///
/// The engine proposes a destination whose filename comes from the
/// page (`download` attribute / `Content-Disposition`); keep that name
/// when it means something instead of naming files after the last URL
/// segment — Muse's CDN URLs end in `/download`, which used to turn
/// every image and video into `download.bin`. On finish, the file is
/// renamed to match its actual contents (see `download::finalize`).
fn handle_download_event(
    app: &AppHandle,
    event: DownloadEvent<'_>,
    account_id: Option<&str>,
) -> bool {
    match event {
        DownloadEvent::Requested { url, destination } => {
            let custom = {
                let state = app.state::<AppState>();
                let store = state.store.lock().unwrap();
                store.state.download_dir.clone()
            };
            let custom_dir = custom.map(std::path::PathBuf::from);
            let custom_usable = custom_dir
                .as_ref()
                .map(|dir| std::fs::create_dir_all(dir).is_ok() && dir.is_dir())
                .unwrap_or(false);
            if custom_dir.is_some() && !custom_usable {
                // Never silently download somewhere else than the
                // folder the settings note still names.
                toast(
                    app,
                    "Folder unduhan pilihanmu tidak tersedia, jadi file ini masuk ke folder Unduhan bawaan.",
                );
            }
            let dir = custom_dir
                .filter(|_| custom_usable)
                .or_else(|| app.path().download_dir().ok())
                .unwrap_or_else(std::env::temp_dir);
            let suggested = destination
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_string);
            *destination = download::destination(&dir, &url, suggested.as_deref());
            true
        }
        DownloadEvent::Finished { path, success, .. } => {
            if let Some(path) = &path {
                download::release_destination(path);
            }
            let whole = path.as_deref().is_some_and(download::is_whole);
            match (success && whole, path) {
                (true, Some(path)) if path.is_file() => {
                    let final_path = download::finalize(&path);
                    // Activity detail is the extension only: file
                    // names can carry chat titles and stay out.
                    let extension = final_path
                        .extension()
                        .map(|e| e.to_string_lossy().to_ascii_lowercase())
                        .filter(|e| {
                            !e.is_empty()
                                && e.len() <= 10
                                && e.chars().all(|c| c.is_ascii_alphanumeric())
                        })
                        .unwrap_or_default();
                    record_activity(app, "download-done", account_id, &extension);
                    emit_state(app);
                    toast(app, &format!("Tersimpan di {}", final_path.display()));
                    notify(
                        app,
                        "Muse-All-In-One: unduhan selesai",
                        &final_path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "File".to_string()),
                    );
                }
                (_, path) => {
                    if let Some(path) = path {
                        download::discard_partial(&path);
                    }
                    let state = app.state::<AppState>();
                    if *state.locked.lock().unwrap() {
                        // Nobody sees a toast on the lock screen.
                        state.download_cut_by_lock.store(true, Ordering::SeqCst);
                    } else {
                        toast(
                            app,
                            "Unduhan terputus. File yang belum lengkap sudah dihapus, coba unduh lagi.",
                        );
                    }
                }
            }
            true
        }
        _ => true,
    }
}

/// Build one account webview. Created exactly once per account with the
/// fixed local forwarder as its proxy; route changes flip the
/// forwarder's upstream instead of recreating webviews (recreating with
/// a different proxy is what made WebView2 fail with 0x8007139F).
fn create_account_webview(app: &AppHandle, account: &Account) -> Result<(), String> {
    // Sleeping accounts have no webview by design. Callers that mean
    // to wake one clear the flag first (switch_account); incidental
    // callers (clear data, cookie import, nav) must not silently
    // resurrect a slept account and its renderer memory.
    if account.sleeping {
        return Ok(());
    }
    let state = app.state::<AppState>();
    let window = app
        .get_window("main")
        .ok_or_else(|| "Jendela utama sudah tertutup.".to_string())?;
    let label = account_label(&account.id);
    if app.get_webview(&label).is_some() {
        return Ok(());
    }
    let start_url = account_start_url(account);

    let account_id = account.id.clone();
    let nav_account_id = account.id.clone();
    let app_nav = app.clone();
    let app_popup = app.clone();
    let app_download = app.clone();
    let app_load = app.clone();
    let popup_account = account.clone();

    let (init_script, zoom) = {
        let store = state.store.lock().unwrap();
        (
            format!(
                "{}{}{}{}{}{}",
                outbox::init_script(),
                isolation::init_script(&current_effective_for(&store, &account.id)),
                autofill::init_script(
                    account.email.as_deref(),
                    account.email_autofill,
                    test_home_active(),
                ),
                extlink::init_script(),
                radar::init_script(),
                // Auto-approve detection; only the on/off flag is
                // seeded, remembered cards never enter the page.
                autoapprove::init_script(account.auto_approve.enabled, test_home_active(),)
            ),
            store.state.zoom,
        )
    };
    let mut builder = WebviewBuilder::new(&label, WebviewUrl::External(start_url))
        .user_agent(user_agent())
        .initialization_script(init_script)
        .zoom_hotkeys_enabled(true)
        .on_navigation(move |url| {
            // Confirm a numbered signal, so the page sends the next.
            if (radar::is_signal(url) || autoapprove::is_signal(url))
                && radar::signal_host_allowed(url, test_home_active())
            {
                let page = app_nav.get_webview(&account_label(&nav_account_id));
                if let (Some(page), Some(number)) = (page, outbox::number(url)) {
                    let _ = page.eval(outbox::seen_script(number));
                }
            }
            // Agent-status signal from the radar init script. The
            // token is whitelisted and the account id comes from
            // this closure, never from the page, so one account's
            // page cannot forge another account's status. Only
            // muse.ai hosts may report; the navigation is always
            // denied and nothing loads.
            if radar::is_signal(url) {
                if radar::signal_host_allowed(url, test_home_active()) {
                    if let Some(signal) = radar::parse_signal(url) {
                        apply_agent_signal(&app_nav, &nav_account_id, signal);
                    }
                }
                return false;
            }
            // Auto-approve card signal from the init script. Same
            // binding as the radar: muse.ai hosts only, account
            // from this closure, navigation always denied. The
            // decision itself is made in Rust.
            if autoapprove::is_signal(url) {
                if radar::signal_host_allowed(url, test_home_active()) {
                    if let Some(signal) = autoapprove::parse_signal(url) {
                        handle_auto_approve_signal(&app_nav, &nav_account_id, signal);
                    }
                }
                return false;
            }
            // External-link signal from the init script: open in the
            // system browser, never navigate the account page away.
            // Same host binding as radar/auto-approve: a foreign
            // iframe navigating to the signal path on its own
            // origin must not spawn a system-browser tab.
            if extlink::is_signal(url) {
                let gated = {
                    let state = app_nav.state::<AppState>();
                    *state.locked.lock().unwrap() || *state.modal_open.lock().unwrap()
                };
                if !gated && radar::signal_host_allowed(url, test_home_active()) {
                    if let Some(target) = extlink::parse_signal(url) {
                        if let Ok(parsed) = Url::parse(&target) {
                            open_external_system(&app_nav, &parsed);
                        }
                    }
                }
                return false;
            }
            // Account-switch signal from the init script
            // (Ctrl+1..9 / Ctrl+Tab inside the page): intercept,
            // deny the navigation, switch in the shell instead.
            if let Some(target) = url.path().strip_prefix("/__muse-deck-switch/") {
                // Host-bound like the other signals: only the
                // muse.ai page itself may switch accounts.
                if !radar::signal_host_allowed(url, test_home_active()) {
                    return false;
                }
                // Only the exact signals the init script sends; any
                // other path under the prefix is not a switch.
                if !matches!(
                    target,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "prev" | "next"
                ) {
                    return false;
                }
                let target = target.to_string();
                let app_switch = app_nav.clone();
                tauri::async_runtime::spawn(async move {
                    let next_id = {
                        let state = app_switch.state::<AppState>();
                        let store = state.store.lock().unwrap();
                        let accounts = &store.state.accounts;
                        if accounts.is_empty() {
                            None
                        } else if let Ok(n) = target.parse::<usize>() {
                            accounts.get(n.saturating_sub(1)).map(|a| a.id.clone())
                        } else {
                            let current = store
                                .state
                                .active_account_id
                                .as_ref()
                                .and_then(|id| accounts.iter().position(|a| &a.id == id))
                                .unwrap_or(0);
                            let len = accounts.len();
                            let index = if target == "prev" {
                                (current + len - 1) % len
                            } else {
                                (current + 1) % len
                            };
                            accounts.get(index).map(|a| a.id.clone())
                        }
                    };
                    if let Some(next_id) = next_id {
                        let _ = switch_account(app_switch, next_id).await;
                    }
                });
                return false;
            }
            // Deny silently when not allowed in-app: this callback
            // also fires for hidden third-party iframes on macOS
            // (issue #1), so it must never open the system browser.
            // Real external clicks arrive via the extlink signal
            // above or the new-window handler below.
            navigation_allowed(url)
        })
        .on_new_window(move |url, features| {
            // A popup is a separate window: it must not appear over
            // the lock screen or a shell modal, where the account
            // page behind it is hidden on purpose. It must also
            // not appear while the route is blocked/connecting/
            // failed: hidden account pages still run JS, and a
            // popup (or a system-browser external open) spawned
            // then bypasses the fail-closed placeholder — worst
            // case it is created after a toggle's close_auth_popups
            // sweep and loads on the new route the sign-in was
            // never started under. The generation is rechecked
            // after build below for exactly that race.
            let popup_generation = {
                let state = app_popup.state::<AppState>();
                if *state.locked.lock().unwrap()
                    || *state.modal_open.lock().unwrap()
                    || !state.machine.lock().unwrap().traffic_allowed()
                {
                    return NewWindowResponse::Deny;
                }
                state.route_gate.current()
            };
            // A new-window request is a user-gesture popup
            // (target="_blank", middle/ctrl-click, window.open the
            // init script did not claim), not a subframe load, so
            // an external target belongs in the system browser —
            // unlike the on_navigation fallback above (issue #1).
            if !navigation_allowed(&url) {
                open_external_system(&app_popup, &url);
                return NewWindowResponse::Deny;
            }
            // Auth popup: same isolated profile and same proxy as the account.
            let auth_label = format!("auth-{}", uuid::Uuid::new_v4());
            let trip = std::sync::Arc::new(Mutex::new(PopupTrip::default()));
            let popup_name = {
                let state = app_popup.state::<AppState>();
                let store = state.store.lock().unwrap();
                store
                    .state
                    .accounts
                    .iter()
                    .find(|a| a.id == popup_account.id)
                    .map_or_else(|| popup_account.name.clone(), |a| a.name.clone())
            };
            // Clamp the popup to the main window so it cannot open
            // taller/wider than the screen on small displays.
            let (popup_w, popup_h) = app_popup
                .get_window("main")
                .and_then(|w| {
                    let size = w.inner_size().ok()?;
                    let scale = w.scale_factor().unwrap_or(1.0);
                    Some((
                        (size.width as f64 / scale * 0.9).min(520.0),
                        (size.height as f64 / scale * 0.9).min(720.0),
                    ))
                })
                .unwrap_or((520.0, 720.0));
            let popup_init = {
                let state = app_popup.state::<AppState>();
                let store = state.store.lock().unwrap();
                format!(
                    "{}{}",
                    isolation::init_script(&current_effective_for(&store, &popup_account.id)),
                    autofill::init_script(
                        popup_account.email.as_deref(),
                        popup_account.email_autofill,
                        test_home_active(),
                    ),
                )
            };
            let mut window_builder = tauri::WebviewWindowBuilder::new(
                &app_popup,
                &auth_label,
                WebviewUrl::External(url),
            )
            .title(popup_title(None, &popup_name))
            .inner_size(popup_w.max(320.0), popup_h.max(420.0))
            .user_agent(user_agent())
            .initialization_script(popup_init)
            .window_features(features)
            .on_navigation(move |url| {
                // Shell signals mean nothing here, whatever page
                // the popup is on.
                if radar::is_signal(url) || autoapprove::is_signal(url) || extlink::is_signal(url) {
                    return false;
                }
                // Includes the way back to muse.ai: that page hands
                // the provider's answer to Muse, so it must load.
                extlink::popup_navigation_allowed(url, test_home_active())
            })
            .on_page_load({
                let trip = trip.clone();
                let account_id = popup_account.id.clone();
                move |window, payload| {
                    let url = payload.url();
                    match payload.event() {
                        PageLoadEvent::Started => {
                            // The popup has no address bar; the title
                            // says whose page asks for a sign-in.
                            let _ = window.set_title(&popup_title(url.host_str(), &popup_name));
                            trip.lock()
                                .unwrap()
                                .arrived(url.scheme(), is_account_page_url(url));
                        }
                        PageLoadEvent::Finished => {
                            if trip.lock().unwrap().returned {
                                finish_sign_in_popup(&window, &account_id);
                            }
                        }
                    }
                }
            })
            .on_new_window({
                // A page inside the popup asks for another window:
                // sign-in pages continue here, the rest are plain
                // links (help, privacy) for the system browser.
                let app = app_popup.clone();
                let label = auth_label.clone();
                move |url, _features| {
                    let gated = {
                        let state = app.state::<AppState>();
                        *state.locked.lock().unwrap() || *state.modal_open.lock().unwrap()
                    };
                    if gated {
                        return NewWindowResponse::Deny;
                    }
                    if !navigation_allowed(&url) {
                        open_external_system(&app, &url);
                    } else if url.scheme() == "https" {
                        if let Some(window) = app.get_webview_window(&label) {
                            let _ = window.navigate(url);
                        }
                    }
                    NewWindowResponse::Deny
                }
            });
            #[cfg(any(target_os = "windows", target_os = "macos"))]
            {
                window_builder = window_builder.profile_identifier(profile_bytes(&popup_account));
            }
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            {
                let state = app_popup.state::<AppState>();
                let store = state.store.lock().unwrap();
                window_builder =
                    window_builder.data_directory(store.account_data_dir(&popup_account.id));
            }
            // Same fixed forwarder proxy + browser args as every other
            // webview, so WebView2 environment options always match.
            // Fail closed: a popup without the proxy would sign in on
            // the real IP, so deny it instead of creating it direct.
            let forwarder_url = app_popup.state::<AppState>().forwarder.proxy_url();
            match validated_forwarder_proxy_url(&forwarder_url) {
                Ok(proxy_url) => window_builder = window_builder.proxy_url(proxy_url),
                Err(_) => return NewWindowResponse::Deny,
            }
            #[cfg(target_os = "windows")]
            {
                let args = app_popup.state::<AppState>().browser_args.clone();
                window_builder = window_builder.additional_browser_args(&args);
            }
            // Downloads from the popup follow the same naming policy
            // as account views instead of the engine default.
            let app_popup_download = app_popup.clone();
            let popup_download_account = popup_account.id.clone();
            window_builder = window_builder.on_download(move |_webview, event| {
                handle_download_event(&app_popup_download, event, Some(&popup_download_account))
            });
            let app_popup_permission = app_popup.clone();
            let popup_permission_account = popup_account.id.clone();
            window_builder = window_builder.on_permission_request(move |webview, kind| {
                let host = webview
                    .url()
                    .ok()
                    .and_then(|url| url.host_str().map(str::to_string));
                handle_permission_request(
                    &app_popup_permission,
                    &popup_permission_account,
                    host.as_deref(),
                    kind,
                )
            });
            match window_builder.build() {
                Ok(window) => {
                    #[cfg(target_os = "linux")]
                    close_with_page(&window);
                    // Recheck after build: a route toggle / lock /
                    // modal landing during build already swept
                    // close_auth_popups before this window was
                    // registered, so it would survive onto a route
                    // (or lock screen) it was not opened under.
                    // A toggle after this recheck sees the
                    // registered window and closes it normally.
                    let state = app_popup.state::<AppState>();
                    let still_allowed = state.route_gate.is_current(popup_generation)
                        && !*state.locked.lock().unwrap()
                        && !*state.modal_open.lock().unwrap()
                        && state.machine.lock().unwrap().traffic_allowed();
                    if still_allowed {
                        NewWindowResponse::Create { window }
                    } else {
                        let _ = window.close();
                        NewWindowResponse::Deny
                    }
                }
                Err(_) => NewWindowResponse::Deny,
            }
        })
        .on_download({
            let download_account = account.id.clone();
            move |_webview, event| {
                handle_download_event(&app_download, event, Some(&download_account))
            }
        })
        .on_permission_request({
            let app_permission = app.clone();
            let account_permission = account.id.clone();
            move |webview, kind| {
                let host = webview
                    .url()
                    .ok()
                    .and_then(|url| url.host_str().map(str::to_string));
                handle_permission_request(
                    &app_permission,
                    &account_permission,
                    host.as_deref(),
                    kind,
                )
            }
        })
        .on_page_load(move |webview, payload| {
            if matches!(payload.event(), PageLoadEvent::Started) {
                // Cards of the previous page are gone with it; the
                // new page reports its own.
                forget_auto_approve(&app_load, &account_id);
                page_content_arrived(&app_load, &account_id);
            }
            if matches!(payload.event(), PageLoadEvent::Finished) {
                app_load
                    .state::<AppState>()
                    .pages
                    .lock()
                    .unwrap()
                    .finished(&account_id);
                // Self-heal isolation: a page that booted on a stale
                // stored config (previous VPN profile) gets the
                // current config + one controlled reload, instead of
                // reporting the old timezone for the whole session.
                {
                    let state = app_load.state::<AppState>();
                    let store = state.store.lock().unwrap();
                    let eff = current_effective_for(&store, &account_id);
                    drop(store);
                    let _ = webview.eval(isolation::reassert_script(&eff));
                }
                // Only muse.ai pages become last_url (see
                // is_account_page_url): auth-provider URLs carry
                // OAuth parameters and must not persist or reopen.
                if is_account_page_url(payload.url()) {
                    let url = payload.url().to_string();
                    let state = app_load.state::<AppState>();
                    let mut store = state.store.lock().unwrap();
                    if let Some(account) =
                        store.state.accounts.iter_mut().find(|a| a.id == account_id)
                    {
                        if account.last_url.as_deref() != Some(url.as_str()) {
                            account.last_url = Some(url);
                            let _ = store.save_state();
                        }
                    }
                }
                // Re-assert the live autofill value after every
                // load: the init script's baked seed can be stale
                // (webviews outlive e-mail changes), and this eval
                // is what makes save -> reload -> filled reliable.
                refresh_autofill(&app_load);
                // Heal a stale auto-approve flag seed the same way:
                // the stored per-account setting wins on every load.
                refresh_auto_approve(&app_load, &account_id);
                emit_state(&app_load);
            }
        });

    {
        let store = state.store.lock().unwrap();
        builder = apply_profile(builder, &store, account);
    }
    // Fail closed: never create an account webview without the
    // forwarder proxy (see validated_forwarder_proxy_url).
    let forwarder_url = state.forwarder.proxy_url();
    builder = builder.proxy_url(validated_forwarder_proxy_url(&forwarder_url)?);
    #[cfg(target_os = "windows")]
    {
        builder = builder.additional_browser_args(&state.browser_args);
    }

    let bounds = *state.bounds.lock().unwrap();
    state.pages.lock().unwrap().opening(&account.id);
    let webview = match window.add_child(
        builder,
        LogicalPosition::new(bounds.x, bounds.y),
        LogicalSize::new(bounds.width, bounds.height),
    ) {
        Ok(webview) => webview,
        Err(e) => {
            // Concurrent creators (switch + route-apply ensure) can
            // both pass the existence check; the loser must not
            // report failure for a webview that now exists.
            if app.get_webview(&label).is_some() {
                return Ok(());
            }
            return Err(format!("Halaman akun tidak bisa dibuat: {e}"));
        }
    };

    let _ = webview.set_zoom(zoom.clamp(0.5, 1.5));
    #[cfg(target_os = "linux")]
    watch_page_failures(app, &webview, &account.id);
    // Hidden until its first content arrives (page_content_arrived),
    // so the UI's loading screen is not covered by a white page.
    if !state.pages.lock().unwrap().has_content(&account.id) {
        let _ = webview.hide();
    }
    Ok(())
}

/// The page has something to show: reveal it if it is the open one.
fn page_content_arrived(app: &AppHandle, account_id: &str) {
    let state = app.state::<AppState>();
    let newly = state.pages.lock().unwrap().content_arrived(account_id);
    let active = {
        let store = state.store.lock().unwrap();
        store.state.active_account_id.as_deref() == Some(account_id)
    };
    if newly && active {
        show_active_account_webview(app);
    }
    emit_state(app);
}

/// Report failed loads and ended page processes. The engine's own
/// error page is suppressed: the UI draws that screen.
#[cfg(target_os = "linux")]
fn watch_page_failures(app: &AppHandle, webview: &tauri::Webview, account_id: &str) {
    use webkit2gtk::{NetworkError, PluginError, PolicyError, WebViewExt};
    let broke = {
        let (app, id) = (app.clone(), account_id.to_string());
        move |page_state: pages::PageState, error: String| {
            app.state::<AppState>()
                .pages
                .lock()
                .unwrap()
                .broke(&id, page_state, error);
            if let Some(webview) = app.get_webview(&account_label(&id)) {
                let _ = webview.hide();
            }
            emit_state(&app);
        }
    };
    let input_app = app.clone();
    let _ = webview.with_webview(move |platform| {
        let view = platform.inner();
        watch_input(&input_app, &view);
        let failed = broke.clone();
        view.connect_load_failed(move |_, _, _, error| {
            // Not failures: a newer load replaced this one, the app
            // refused the address (signals, external links), or it
            // became a download.
            let harmless = error.matches(NetworkError::Cancelled)
                || error.kind::<PolicyError>().is_some()
                || error.kind::<PluginError>().is_some();
            if !harmless {
                failed(pages::PageState::Failed, error.message().to_string());
            }
            true
        });
        view.connect_web_process_terminated(move |_, reason| {
            broke(pages::PageState::Crashed, format!("{reason:?}"));
        });
    });
}

/// Open an account page from scratch, also after it failed or crashed.
fn open_account_page(app: &AppHandle, account_id: &str, url: Url) -> Result<(), String> {
    let webview = app
        .get_webview(&account_label(account_id))
        .ok_or_else(|| "Halaman akun belum siap. Coba lagi sebentar lagi.".to_string())?;
    app.state::<AppState>()
        .pages
        .lock()
        .unwrap()
        .opening(account_id);
    let _ = webview.hide();
    webview
        .navigate(url)
        .map_err(|e| format!("Halaman akun tidak bisa dibuka: {e}"))?;
    emit_state(app);
    Ok(())
}

/// Make sure every account has its (single, permanent) webview.
/// Returns the labels that already existed, so callers can reload those
/// after a route change without double-loading fresh ones.
fn ensure_account_webviews(app: &AppHandle) -> Result<Vec<String>, String> {
    let (mut accounts, active_account_id) = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        (
            store.state.accounts.clone(),
            store.state.active_account_id.clone(),
        )
    };
    // Active account first: at startup every awake account loads, but
    // the visible one must not queue behind background accounts.
    // Awake accounts stay loaded by design (radar/broadcast); Sleep
    // is the user's RAM control.
    accounts.sort_by_key(|a| Some(&a.id) != active_account_id.as_ref());
    let mut existing = Vec::new();
    for account in &accounts {
        if account.sleeping {
            continue; // no webview, no memory; profile stays on disk
        }
        if app.get_webview(&account_label(&account.id)).is_some() {
            existing.push(account_label(&account.id));
        } else {
            create_account_webview(app, account)?;
        }
    }
    Ok(existing)
}

/// Hide every account webview. Combined with the forwarder in Blocked
/// mode this is the fail-closed state: pages neither show nor load.
/// Close every sign-in popup window. Popups are separate windows:
/// hiding account webviews left them visible and interactive over
/// the lock screen / a modal / a blocked route.
fn close_auth_popups(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if label.starts_with("auth-") {
            let _ = window.close();
        }
    }
}

fn hide_account_webviews(app: &AppHandle) {
    let accounts = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store.state.accounts.clone()
    };
    // Collect first, persist once after the loop: save_state is a
    // full pretty-JSON atomic write, and this runs on every
    // modal/lock/route hide — per account it was N full writes,
    // even when no last_url had actually changed.
    let mut last_urls: Vec<(String, String)> = Vec::new();
    for account in &accounts {
        if let Some(webview) = app.get_webview(&account_label(&account.id)) {
            if let Ok(url) = webview.url() {
                if is_account_page_url(&url) {
                    last_urls.push((account.id.clone(), url.to_string()));
                }
            }
            let _ = webview.hide();
        }
    }
    if last_urls.is_empty() {
        return;
    }
    let state = app.state::<AppState>();
    let mut store = state.store.lock().unwrap();
    let mut changed = false;
    for (id, url) in last_urls {
        if let Some(stored) = store.state.accounts.iter_mut().find(|a| a.id == id) {
            if stored.last_url.as_deref() != Some(url.as_str()) {
                stored.last_url = Some(url);
                changed = true;
            }
        }
    }
    if changed {
        let _ = store.save_state();
    }
}

/// Show the active account webview if traffic is allowed and no modal is
/// open; hide all others.
fn show_active_account_webview(app: &AppHandle) {
    let state = app.state::<AppState>();
    let modal_open = *state.modal_open.lock().unwrap();
    let locked = *state.locked.lock().unwrap();
    let traffic_allowed = state.machine.lock().unwrap().traffic_allowed() && !locked;
    let bounds = *state.bounds.lock().unwrap();
    let (accounts, active_id) = {
        let store = state.store.lock().unwrap();
        (
            store.state.accounts.clone(),
            store.state.active_account_id.clone(),
        )
    };
    for account in &accounts {
        if let Some(webview) = app.get_webview(&account_label(&account.id)) {
            let has_content = state.pages.lock().unwrap().has_content(&account.id);
            if traffic_allowed
                && !modal_open
                && has_content
                && active_id.as_deref() == Some(account.id.as_str())
            {
                let _ = webview.set_position(LogicalPosition::new(bounds.x, bounds.y));
                let _ = webview.set_size(LogicalSize::new(bounds.width, bounds.height));
                let _ = webview.show();
                let _ = webview.set_focus();
            } else {
                let _ = webview.hide();
            }
        }
    }
}

/// Give the engine the language the pages present, so the header sent
/// to sites says the same as the page. Runs before any reload.
fn apply_page_language(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    {
        let state = app.state::<AppState>();
        let accounts: Vec<String> = {
            let store = state.store.lock().unwrap();
            page_privacy::set_language(current_effective(&store).language);
            store.state.accounts.iter().map(|a| a.id.clone()).collect()
        };
        for id in accounts {
            if let Some(webview) = app.get_webview(&account_label(&id)) {
                let _ = webview.with_webview(|p| page_privacy::apply_language(&p.inner()));
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

/// Push the current effective isolation config into every existing
/// account page and (optionally) reload them so the new timezone /
/// language / geolocation values apply. Webviews are never recreated
/// for this; the init script reads the updated config from
/// localStorage on reload.
fn refresh_isolation(app: &AppHandle, reload: bool) {
    refresh_isolation_for(app, reload, None);
}

/// `only_labels` restricts the push to webviews that already existed
/// before a route change; freshly created ones already embed the
/// current config and must not be reloaded mid-first-load.
fn refresh_isolation_for(app: &AppHandle, reload: bool, only_labels: Option<&[String]>) {
    apply_page_language(app);
    // Per account: microphone/camera state in the config differs by
    // account, so each page gets its own script.
    let (scripts, traffic_allowed) = {
        let state = app.state::<AppState>();
        let traffic_allowed = state.machine.lock().unwrap().traffic_allowed();
        let store = state.store.lock().unwrap();
        let scripts: Vec<(String, String)> = store
            .state
            .accounts
            .iter()
            .filter(|account| {
                only_labels
                    .map(|labels| labels.contains(&account_label(&account.id)))
                    .unwrap_or(true)
            })
            .map(|account| {
                let eff = current_effective_for(&store, &account.id);
                (
                    account.id.clone(),
                    // Reload rides inside the same eval as the config
                    // write; a separate native reload races it and
                    // the page can reboot on the previous profile's
                    // timezone (v0.3.6 field bug).
                    if reload && traffic_allowed {
                        isolation::update_and_reload_script(&eff, &account_start_url(account))
                    } else {
                        isolation::update_script(&eff)
                    },
                )
            })
            .collect();
        (scripts, traffic_allowed)
    };
    for (account_id, script) in &scripts {
        // A page that failed or crashed has nothing to reload.
        if reload && traffic_allowed {
            let state = app.state::<AppState>();
            let broken = state.pages.lock().unwrap().is_broken(account_id);
            let account = {
                let store = state.store.lock().unwrap();
                store
                    .state
                    .accounts
                    .iter()
                    .find(|a| &a.id == account_id && !a.sleeping)
                    .cloned()
            };
            if let (true, Some(account)) = (broken, account) {
                let _ = open_account_page(app, &account.id, account_start_url(&account));
                continue;
            }
        }
        if let Some(webview) = app.get_webview(&account_label(account_id)) {
            let _ = webview.eval(script);
        }
    }
}

/// Push the current per-account e-mail autofill value into loaded
/// pages. Same delivery as isolation: eval + the init script reads
/// localStorage on reload; webviews are never recreated.
fn refresh_autofill(app: &AppHandle) {
    let scripts: Vec<(String, String)> = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store
            .state
            .accounts
            .iter()
            .map(|account| {
                (
                    account.id.clone(),
                    autofill::update_script(
                        account.email.as_deref(),
                        account.email_autofill,
                        test_home_active(),
                    ),
                )
            })
            .collect()
    };
    for (account_id, script) in &scripts {
        if let Some(webview) = app.get_webview(&account_label(account_id)) {
            let _ = webview.eval(script);
        }
    }
}

fn set_phase(app: &AppHandle, event: Event) -> Phase {
    let state = app.state::<AppState>();
    let phase = state.machine.lock().unwrap().apply(event);
    phase
}

fn set_message(app: &AppHandle, message: Option<String>) {
    let state = app.state::<AppState>();
    *state.message.lock().unwrap() = message;
}

/// App UI language for backend messages that follow it ("en" | "id").
fn ui_lang(store: &Store) -> &'static str {
    match store.state.ui_language.as_deref() {
        Some("en") => "en",
        _ => "id",
    }
}

/// Tray menu labels in the app UI language: show / toggle VPN /
/// lock now / quit. The tray is shell UI, so it follows
/// ui_language like every other shell string — never the
/// privacy-isolation language pages see.
fn tray_labels(lang: &str) -> [&'static str; 4] {
    if lang == "id" {
        [
            "Tampilkan Muse-All-In-One",
            "Nyalakan atau matikan VPN",
            "Kunci sekarang",
            "Keluar",
        ]
    } else {
        ["Show Muse-All-In-One", "Toggle VPN", "Lock now", "Quit"]
    }
}

/// Tray tooltip in the app UI language.
fn tray_tooltip(
    lang: &str,
    locked: bool,
    phase: Phase,
    route_kind: &str,
    public_ip: Option<&str>,
) -> String {
    let id = lang == "id";
    if locked {
        return if id {
            "Muse-All-In-One — terkunci".to_string()
        } else {
            "Muse-All-In-One — locked".to_string()
        };
    }
    match phase {
        Phase::Connected => format!(
            "Muse-All-In-One — {} {}{}",
            match route_kind {
                "manual" => "proxy",
                _ => "VPN",
            },
            if id { "tersambung" } else { "connected" },
            public_ip.map(|ip| format!(" ({ip})")).unwrap_or_default()
        ),
        Phase::Connecting => {
            if id {
                "Muse-All-In-One — menyambung…".to_string()
            } else {
                "Muse-All-In-One — connecting…".to_string()
            }
        }
        Phase::Failed => {
            if id {
                "Muse-All-In-One — rute diblokir (fail-closed)".to_string()
            } else {
                "Muse-All-In-One — route blocked (fail-closed)".to_string()
            }
        }
        Phase::Off => {
            if id {
                "Muse-All-In-One — langsung tanpa VPN".to_string()
            } else {
                "Muse-All-In-One — Direct".to_string()
            }
        }
    }
}

fn build_tray_menu(app: &AppHandle, lang: &str) -> Option<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem};
    let labels = tray_labels(lang);
    let show = MenuItem::with_id(app, "show", labels[0], true, None::<&str>).ok()?;
    let toggle = MenuItem::with_id(app, "toggle-vpn", labels[1], true, None::<&str>).ok()?;
    let lock = MenuItem::with_id(app, "lock", labels[2], true, None::<&str>).ok()?;
    let quit = MenuItem::with_id(app, "quit", labels[3], true, None::<&str>).ok()?;
    Menu::with_items(app, &[&show, &toggle, &lock, &quit]).ok()
}

/// Re-label the live tray menu after a UI-language change.
/// Best-effort like tray creation: no tray (e.g. Linux without a
/// StatusNotifier host) is a no-op, never an error path.
fn refresh_tray_menu(app: &AppHandle, lang: &str) {
    if let Some(tray) = app.tray_by_id("main") {
        if let Some(menu) = build_tray_menu(app, lang) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

/// Probe the public IP through a throwaway forwarder set to
/// `upstream` — the exact code path account pages use (SOCKS5
/// greeting, domain forwarded unresolved, upstream dial with its
/// credentials), without unblocking the real forwarder first.
/// Probing the engine/manual proxy directly proved a different
/// path than the page's: a forwarder-side failure (oversized
/// SOCKS credentials, HTTP CONNECT shape, bracketed host) could
/// still flip the route to Connected with dead pages, and the
/// monitor's later forwarder probes failing never dropped a
/// manual route.
fn probe_via_upstream(upstream: &Upstream) -> Result<String, String> {
    let probe_forwarder = Forwarder::start()?;
    probe_forwarder.set_mode(upstream.clone());
    ip::probe_public_ip(Some(&probe_forwarder.proxy_url()))
}

/// Prove an upstream actually carries traffic and changed the
/// public IP, through the forwarder path (see above).
fn verify_upstream_route(
    state: &AppState,
    upstream: Upstream,
    what: &str,
) -> Result<(Upstream, Option<String>), String> {
    let route_ip = probe_via_upstream(&upstream).map_err(|e| {
        format!("{what} sudah menyala, tetapi lalu lintas belum lewat di sana. {e}")
    })?;
    let direct_ip = state.direct_ip.lock().unwrap().clone();
    if !route::ip_proves_route_change(direct_ip.as_deref(), &route_ip) {
        return Err(format!(
            "IP publik tidak berubah ({route_ip}), jadi {what} belum benar-benar dipakai. Koneksi akun tetap ditahan."
        ));
    }
    Ok((upstream, Some(route_ip)))
}

/// Prove a loopback SOCKS5 upstream (wireproxy) actually carries
/// traffic and changed the public IP — the same fail-closed proof
/// the WireGuard route requires before unblocking.
fn verify_local_socks_route(
    state: &AppState,
    socks_port: u16,
    what: &str,
) -> Result<(Upstream, Option<String>), String> {
    verify_upstream_route(
        state,
        Upstream::Socks5 {
            host: "127.0.0.1".to_string(),
            port: socks_port,
            username: String::new(),
            password: String::new(),
        },
        what,
    )
}

/// Refresh the direct-IP baseline and report whether one is
/// known. Without a baseline, "the IP changed" cannot be
/// proven, so non-direct routes must fail closed instead of
/// trusting any exit IP the route happens to present.
fn ensure_direct_baseline(state: &AppState) -> bool {
    // Refresh on every connect, not just the first: the baseline is
    // the leak reference, and a stale one (network changed, ISP
    // rotated the address) makes a leaking route look "changed"
    // forever. A failed refresh keeps the previous baseline rather
    // than dropping to the weaker unknown-baseline path.
    if let Ok(direct) = ip::probe_public_ip_quick(None) {
        *state.direct_ip.lock().unwrap() = Some(direct);
        return true;
    }
    if state.direct_ip.lock().unwrap().is_some() {
        return true;
    }
    // No baseline yet (first connect / restart) and the quick
    // probe failed: one full-timeout attempt before giving up,
    // so a slow echo service does not strand a working route.
    if let Ok(direct) = ip::probe_public_ip(None) {
        *state.direct_ip.lock().unwrap() = Some(direct);
        return true;
    }
    false
}

const NO_BASELINE_MESSAGE: &str = "IP asli tidak bisa diperiksa lebih dulu, jadi perubahan IP tidak bisa dibuktikan. Koneksi akun tetap ditahan. Periksa internet lalu coba lagi, atau matikan VPN.";

/// Write a probed public IP only if the route generation it was
/// probed under is still current, atomically against a newer
/// request registering. A bare is_current check then write let a
/// toggle landing between them display the old route's IP as the
/// new route's (e.g. VPN IP shown while already Direct).
fn write_public_ip_if_current(state: &AppState, generation: u64, ip: String) {
    state.route_gate.run_if_current(generation, || {
        *state.public_ip.lock().unwrap() = Some(ip);
    });
}

/// Install a verified tunnel engine only if this attempt is still
/// the newest route request. The generation check runs while
/// holding the engine lock, and the Direct escape takes the engine
/// under the same lock: either the install happens first and
/// Direct stops the installed engine, or Direct's request bumps
/// the generation first and the stale tunnel is handed back to be
/// stopped — never left running behind a Direct route.
fn install_engine(
    state: &AppState,
    generation: u64,
    engine: tunnel::Tunnel,
) -> Result<(), tunnel::Tunnel> {
    let mut slot = state.engine.lock().unwrap();
    if !state.route_gate.is_current(generation) {
        return Err(engine);
    }
    *slot = Some(engine);
    Ok(())
}

/// Take the installed engine only if this attempt is still the
/// newest request, atomically against a newer request registering
/// (route gate). Without this, a stale Direct apply could stop
/// the engine a newer VPN apply just installed, then discover it
/// was superseded and leave a Connected phase pointing at a dead
/// tunnel. The caller stops the taken engine outside the gate.
/// Err(()) means superseded: touch nothing.
fn take_engine_if_current(state: &AppState, generation: u64) -> Result<Option<tunnel::Tunnel>, ()> {
    state
        .route_gate
        .run_if_current(generation, || state.engine.lock().unwrap().take())
        .ok_or(())
}

/// Apply a route end to end. Non-direct attempts are serialized by
/// `route_lock`; Direct runs immediately (see `request_route`).
/// A generation check keeps a superseded attempt from ever
/// unblocking traffic on its route.
fn apply_route(app: &AppHandle, pref: RoutePref, generation: u64) {
    let state = app.state::<AppState>();
    let superseded = |state: &AppState| !state.route_gate.is_current(generation);
    // The desired route was already persisted by request_route,
    // atomically with the generation bump (route gate). An apply
    // never re-persists: a stale apply writing its preference
    // after a newer request persisted is exactly how a restart
    // used to restore the superseded route.
    //
    // The initial phase/message/block/hide runs under the gate
    // with the generation rechecked inside it, so a superseded
    // apply cannot clobber the newer route's phase or forwarder
    // (e.g. re-block a Direct route that already flipped).
    let started = state.route_gate.run_if_current(generation, || {
        if pref.is_direct() {
            set_phase(app, Event::BeginDirect);
        } else {
            set_phase(app, Event::BeginConnect);
        }
        // Keep an automatic-reconnect notice visible while it runs; any
        // other stale message is cleared. Success/failure overwrite it.
        let keep_reconnect_notice = state
            .message
            .lock()
            .unwrap()
            .as_deref()
            .map(|m| m.starts_with(RECONNECTING))
            .unwrap_or(false);
        if !keep_reconnect_notice {
            set_message(app, None);
        }
        // Block first: the forwarder rejects everything and aborts live
        // connections, and account pages hide. Webviews themselves are
        // never destroyed for a route change.
        state.forwarder.set_mode(Upstream::Blocked);
        hide_account_webviews(app);
    });
    if started.is_none() {
        return;
    }
    emit_state(app);

    let result: Result<(Upstream, Option<String>), String> = (|| {
        match &pref {
            RoutePref::Direct => {
                match take_engine_if_current(&state, generation) {
                    Ok(Some(mut tunnel)) => tunnel.stop(),
                    Ok(None) => {}
                    Err(()) => return Err("__superseded__".to_string()),
                }
                // No synchronous IP probe here: Direct is the
                // explicit "use my real connection now" escape, and
                // probing three echo endpoints could pause account
                // pages for tens of seconds on a slow network —
                // the fail-closed placeholder this mode exists to
                // leave. The public IP is refreshed in the
                // background after traffic is unblocked (see the
                // success path); until then it honestly shows as
                // unavailable rather than a stale address.
                Ok((Upstream::Direct, None))
            }
            RoutePref::Vpn => {
                let (profile_id, conf_text) = {
                    let store = state.store.lock().unwrap();
                    let Some(profile_id) = store.state.selected_profile_id.clone() else {
                        return Err("Belum ada profil VPN. Impor berkas .conf dulu.".to_string());
                    };
                    let conf_text = match store.vault_get(&profile_id) {
                        Ok(Some(text)) => text,
                        Ok(None) => {
                            return Err("Isi profil VPN yang dipilih tidak ditemukan. Impor ulang file .conf untuk profil itu.".to_string());
                        }
                        Err(_) => {
                            // Undecryptable stored config (e.g. sealed
                            // by v0.1.4's mock keychain). Retrying can
                            // never fix this; re-importing once can.
                            let name = store
                                .state
                                .profiles
                                .iter()
                                .find(|p| p.id == profile_id)
                                .map(|p| p.name.clone())
                                .unwrap_or_else(|| "Profil ini".to_string());
                            return Err(format!(
                                "\u{201c}{name}\u{201d} disimpan oleh versi lama dan tidak bisa dibuka lagi. Impor ulang file .conf yang sama satu kali, setelah itu profil tetap tersimpan."
                            ));
                        }
                    };
                    (profile_id, conf_text)
                };
                let _ = profile_id;
                let parsed = wgconf::parse_wireguard_conf(&conf_text).map_err(|e| e.0)?;

                // A stale attempt must not spend probe time (or
                // stop the live engine) once a newer request —
                // e.g. the Direct escape — has superseded it.
                if superseded(&state) {
                    return Err("__superseded__".to_string());
                }
                // Baseline direct IP before the tunnel exists.
                if !ensure_direct_baseline(&state) {
                    return Err(NO_BASELINE_MESSAGE.to_string());
                }
                if superseded(&state) {
                    return Err("__superseded__".to_string());
                }
                match take_engine_if_current(&state, generation) {
                    Ok(Some(mut old)) => old.stop(),
                    Ok(None) => {}
                    Err(()) => return Err("__superseded__".to_string()),
                }
                let socks_port = tunnel::pick_socks_port()?;
                let runtime_conf =
                    wgconf::build_wireproxy_conf(&parsed, socks_port).map_err(|e| e.0)?;
                let runtime_dir = {
                    let store = state.store.lock().unwrap();
                    store.runtime_dir()
                };
                let mut tunnel =
                    tunnel::Tunnel::start(app, &runtime_dir, &runtime_conf, socks_port)?;
                if superseded(&state) {
                    tunnel.stop();
                    return Err("__superseded__".to_string());
                }
                // Verify through the forwarder path pages use,
                // not straight at the tunnel SOCKS port.
                let verified = verify_local_socks_route(&state, socks_port, "VPN");
                // The socks port was picked before the engine
                // bound it (TOCTOU): if something else grabbed it
                // and the engine died on bind, a probe through the
                // squatter must not install a dead engine as the
                // verified route.
                if tunnel.process_exited() {
                    tunnel.stop();
                    return Err(
                        "Mesin VPN berhenti saat menyambung. Koneksi akun tetap ditahan. Coba lagi."
                            .to_string(),
                    );
                }
                let verified = match verified {
                    Ok(verified) => verified,
                    Err(message) => {
                        tunnel.stop();
                        return Err(message);
                    }
                };
                if let Err(mut stale) = install_engine(&state, generation, tunnel) {
                    stale.stop();
                    return Err("__superseded__".to_string());
                }
                Ok(verified)
            }
            RoutePref::Manual {
                proxy_type,
                host,
                port,
                username,
            } => {
                if superseded(&state) {
                    return Err("__superseded__".to_string());
                }
                match take_engine_if_current(&state, generation) {
                    Ok(Some(mut tunnel)) => tunnel.stop(),
                    Ok(None) => {}
                    Err(()) => return Err("__superseded__".to_string()),
                }
                if !ensure_direct_baseline(&state) {
                    return Err(NO_BASELINE_MESSAGE.to_string());
                }
                if superseded(&state) {
                    return Err("__superseded__".to_string());
                }
                let password = {
                    let store = state.store.lock().unwrap();
                    match store.vault_get(MANUAL_PASSWORD_KEY) {
                        Ok(password) => password.unwrap_or_default(),
                        Err(_) => {
                            return Err(
                                "Password proxy manual yang tersimpan tidak bisa dibuka lagi. Isi ulang password itu."
                                    .to_string(),
                            );
                        }
                    }
                };
                // Unknown types / crafted hosts fail closed
                // instead of silently becoming SOCKS5 or dialing
                // something the live form would reject (hand-edited
                // state, backup from another machine). SOCKS5
                // credentials are length-prefixed bytes: over 255
                // the forwarder could never authenticate, however
                // a direct probe might have fared.
                if !route::manual_route_valid(proxy_type, host, *port)
                    || username.len() > 255
                    || (proxy_type == "socks5" && password.len() > 255)
                {
                    return Err(
                        "Setelan proxy manual tidak sah. Periksa jenis, alamat, port, dan data masuknya. Koneksi akun tetap ditahan."
                            .to_string(),
                    );
                }
                // IPv6 literals need brackets in a URL but not when
                // dialing; validation allows the bare form.
                let bare_host = host.trim().trim_start_matches('[').trim_end_matches(']');
                let upstream = if proxy_type == "http" {
                    Upstream::Http {
                        host: bare_host.to_string(),
                        port: *port,
                        username: username.clone(),
                        password: password.clone(),
                    }
                } else {
                    Upstream::Socks5 {
                        host: bare_host.to_string(),
                        port: *port,
                        username: username.clone(),
                        password: password.clone(),
                    }
                };
                // Verify through the forwarder path pages use,
                // with the exact upstream that will be installed.
                verify_upstream_route(&state, upstream, "proxy manual")
            }
        }
    })();

    // Every terminal flip below rechecks the generation inside
    // the route gate, immediately before touching the forwarder
    // or phase, atomically against a newer request registering.
    // A bare check here followed by the flip was the C1 race: a
    // toggle-off landing between them blocked traffic, then the
    // stale Direct apply flipped the forwarder to the real IP.
    let was_reconnecting = state
        .message
        .lock()
        .unwrap()
        .as_deref()
        .map(|m| m.starts_with(RECONNECTING))
        .unwrap_or(false);
    match result {
        Ok((upstream, public_ip)) => {
            // Locked is decided inside the same gated section:
            // lock_app sets `locked` before blocking, so either
            // this section sees it and never flips, or the flip
            // lands first and lock_app blocks right after.
            enum Flip {
                Flipped,
                Locked,
            }
            let flip = state.route_gate.run_if_current(generation, || {
                if *state.locked.lock().unwrap() {
                    // Locked: account traffic stays blocked whatever
                    // the route result was. Unlocking re-applies
                    // the route and re-verifies.
                    state.forwarder.set_mode(Upstream::Blocked);
                    hide_account_webviews(app);
                    close_auth_popups(app);
                    set_phase(app, Event::BeginConnect);
                    set_message(
                        app,
                        Some(
                            "Terkunci. Buka kunci Muse-All-In-One untuk menyambung lagi."
                                .to_string(),
                        ),
                    );
                    return Flip::Locked;
                }
                *state.public_ip.lock().unwrap() = public_ip;
                if pref.is_direct() {
                    set_phase(app, Event::DirectReady);
                } else {
                    set_phase(app, Event::Verified);
                }
                set_message(app, None);
                // Flip the forwarder to the verified upstream.
                state.forwarder.set_mode(upstream);
                Flip::Flipped
            });
            match flip {
                // Superseded: the newer request owns the forwarder
                // and phase now; touch nothing.
                None => return,
                Some(Flip::Locked) => {
                    emit_state(app);
                    return;
                }
                Some(Flip::Flipped) => {}
            }
            if was_reconnecting && !pref.is_direct() && !superseded(&state) {
                notify(
                    app,
                    "Muse-All-In-One: tersambung lagi",
                    "Koneksi sudah terbukti aman lagi dan halaman akun kembali.",
                );
            }
            // Make sure the permanent account webviews exist, show
            // the active one, and reload pages that were open on
            // the old route. These read current state (phase,
            // store) rather than this attempt's, so a newer
            // request landing meanwhile keeps them honest: pages
            // stay hidden while its route is blocked/connecting.
            match ensure_account_webviews(app) {
                Ok(existing_labels) => {
                    // Activity: a route change that actually
                    // applied. The startup restore (no previous
                    // kind) and same-kind reconnects are not
                    // changes; detail is the kind label only.
                    if !superseded(&state) {
                        let kind = pref.kind_label();
                        let mut last = state.last_applied_route_kind.lock().unwrap();
                        let changed = last.is_some_and(|prev| prev != kind);
                        *last = Some(kind);
                        drop(last);
                        if changed {
                            record_activity(app, "route-change", None, kind);
                        }
                    }
                    show_active_account_webview(app);
                    // The selected profile decides what Auto isolation
                    // presents (e.g. Asia/Tokyo on a Tokyo VPN). Push
                    // the new config + reload atomically to pages that
                    // were open on the old profile, so no account keeps
                    // reporting the previous timezone; fresh webviews
                    // already embed the current config.
                    refresh_isolation_for(app, true, Some(&existing_labels));
                }
                Err(e) => {
                    // Never leave a half-open state: block again and
                    // surface Retry / Use Direct in the UI — but only
                    // if this attempt is still the newest; a stale
                    // failure must not block the newer route.
                    let blocked = state.route_gate.run_if_current(generation, || {
                        state.forwarder.set_mode(Upstream::Blocked);
                        hide_account_webviews(app);
                        *state.public_ip.lock().unwrap() = None;
                        set_phase(app, Event::Failed);
                        set_message(app, Some(e));
                    });
                    if blocked.is_none() {
                        return;
                    }
                }
            }
            if pref.is_direct() && !superseded(&state) {
                // Refresh the displayed public IP in the
                // background; Direct traffic is already flowing
                // and must never wait on an echo service. A route
                // change, lock, or failure during the probe makes
                // the result stale, so it is dropped. The write
                // itself is gated so it cannot land after a newer
                // request registered.
                let app_probe = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let state = app_probe.state::<AppState>();
                    if !state.route_gate.is_current(generation) || *state.locked.lock().unwrap() {
                        return;
                    }
                    if let Ok(ip) = ip::probe_public_ip(None) {
                        let wrote = state.route_gate.run_if_current(generation, || {
                            if !*state.locked.lock().unwrap()
                                && state.machine.lock().unwrap().phase == Phase::Off
                            {
                                *state.direct_ip.lock().unwrap() = Some(ip.clone());
                                *state.public_ip.lock().unwrap() = Some(ip);
                                true
                            } else {
                                false
                            }
                        });
                        if wrote == Some(true) {
                            emit_state(&app_probe);
                        }
                    }
                });
            }
            emit_state(app);
        }
        Err(message) if message == "__superseded__" => {}
        Err(message) => {
            // An attempt that fails before it reaches the engine swap
            // (profile deleted or unreadable) would leave the old
            // tunnel running on a profile the user just removed.
            if let Ok(Some(mut old)) = take_engine_if_current(&state, generation) {
                old.stop();
            }
            // Gated like the success flip: a stale failure must
            // not re-block (or re-phase) a newer route that has
            // already flipped, e.g. Direct after a tunnel error.
            let handled = state.route_gate.run_if_current(generation, || {
                state.forwarder.set_mode(Upstream::Blocked);
                hide_account_webviews(app);
                // A failed auto-reconnect attempt is not the end of the
                // budget: schedule the next attempt (capped) instead of
                // landing in Failed after "attempt 1 of 3".
                if was_reconnecting
                    && !pref.is_direct()
                    && !*state.locked.lock().unwrap()
                    && schedule_auto_reconnect(app, &pref, &message)
                {
                    return;
                }
                set_phase(app, Event::Failed);
                set_message(app, Some(message));
            });
            if handled.is_some() {
                emit_state(app);
            }
        }
    }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn request_route(app: AppHandle, pref: RoutePref) {
    request_route_decided(app, move |_| Some(pref));
}

/// Request a route whose preference is decided from current
/// state *inside* the route gate (toggle, no-VPN mode, retry).
/// Deciding outside the gate raced: two rapid VPN toggles both
/// read "VPN" and both requested Direct, leaving the real IP
/// exposed after the second press meant "back on". Returning
/// `None` from `decide` makes no request (idempotent no-op).
/// Returns the decided preference, if a request was made.
fn request_route_decided(
    app: AppHandle,
    decide: impl FnOnce(&AppState) -> Option<RoutePref>,
) -> Option<RoutePref> {
    request_route_decided_if(app, None, decide)
}

/// Like `request_route_decided`, but only while `expected` is
/// still the newest generation (auto-reconnect: a user toggle
/// landing after the backoff check must win, not be overridden
/// by the stale reconnect request).
fn request_route_decided_if(
    app: AppHandle,
    expected: Option<u64>,
    decide: impl FnOnce(&AppState) -> Option<RoutePref>,
) -> Option<RoutePref> {
    let state = app.state::<AppState>();
    // Bump + persist + fail-closed block are one gated section:
    // the generation bump, persisting the desired route (and the
    // remembered previous non-direct route), setting the
    // connecting phase, and blocking the forwarder cannot
    // interleave with a racing request or a stale apply's flip.
    // So the persisted route is always the newest request's (a
    // crash/restart mid-apply restores the newest desire, never
    // a superseded Direct), the snapshot the shell renders —
    // including the Accounts-panel no-VPN toggle — reflects it at
    // once, and traffic fails closed immediately instead of when
    // a queued apply eventually runs (non-direct applies are
    // serialized behind any in-flight attempt, whose tunnel
    // start + probes can take tens of seconds; pages must not
    // keep loading on the old route meanwhile).
    let register = |pref: &RoutePref| {
        {
            let mut store = state.store.lock().unwrap();
            store.state.apply_route_preference(pref.clone());
            let _ = store.save_state();
        }
        if pref.is_direct() {
            set_phase(&app, Event::BeginDirect);
        } else {
            set_phase(&app, Event::BeginConnect);
        }
        state.forwarder.set_mode(Upstream::Blocked);
        hide_account_webviews(&app);
        close_auth_popups(&app);
    };
    let decided = match expected {
        Some(generation) => {
            state
                .route_gate
                .request_decided_if_current(generation, || decide(&state), register)
        }
        None => state
            .route_gate
            .request_decided(|| decide(&state), register),
    };
    let (generation, pref) = decided?;
    emit_state(&app);
    if pref.is_direct() {
        // Direct is the explicit escape hatch ("no VPN/proxy
        // mode", Use Direct): it must not queue behind a stuck
        // tunnel attempt's probes, or Muse stays on the paused
        // fail-closed page the user just asked to leave. Running
        // it concurrently is safe because the gated bump above
        // supersedes the in-flight attempt — its terminal flip
        // rechecks the generation inside the gate and never runs
        // (see apply_route), and it can no longer install or
        // stop an engine (install_engine / take_engine_if_current).
        let applied = pref.clone();
        tauri::async_runtime::spawn_blocking(move || {
            apply_route(&app, applied, generation);
        });
        return Some(pref);
    }
    let lock = state.route_lock.clone();
    let applied = pref.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = lock.lock().unwrap();
        apply_route(&app, applied, generation);
    });
    Some(pref)
}

// ---------------------------------------------------------------- commands

#[tauri::command]
fn get_snapshot(app: AppHandle) -> Snapshot {
    snapshot(&app)
}

#[tauri::command]
async fn set_route(app: AppHandle, pref: RoutePref) -> Result<Snapshot, String> {
    // Route changes are account-traffic decisions: while locked
    // they wait for unlock, like every other sensitive command.
    // (Unlock/startup/auto-reconnect use request_route directly.)
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    if let RoutePref::Manual {
        proxy_type,
        host,
        port,
        username,
    } = &pref
    {
        if !matches!(proxy_type.as_str(), "socks5" | "http") || username.len() > 255 {
            return Err(
                "Setelan proxy manual tidak sah. Periksa jenis dan nama penggunanya.".to_string(),
            );
        }
        let host = host.trim();
        if host.is_empty() || *port == 0 {
            return Err("Isi dulu alamat dan port proxy.".to_string());
        }
        if host.len() > 253
            || !host.chars().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '[' | ']')
            })
        {
            return Err("Alamat proxy tidak sah. Isi nama host atau alamat IP saja.".to_string());
        }
    }
    // A manual route action resets the auto-reconnect budget.
    *app.state::<AppState>().reconnect_attempts.lock().unwrap() = 0;
    request_route(app.clone(), pref);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn retry_route(app: AppHandle) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    *app.state::<AppState>().reconnect_attempts.lock().unwrap() = 0;
    // Decide inside the gate: reading the route first and then
    // requesting it could resurrect a route the user just left.
    request_route_decided(app.clone(), |state| {
        Some(state.store.lock().unwrap().state.route.clone())
    });
    Ok(snapshot(&app))
}

/// Outcome of the Accounts-panel "no VPN/proxy mode" toggle. The
/// snapshot already carries the resulting route (the toggle is
/// derived from it, never from local UI state);
/// `nothing_to_restore` tells the shell to explain honestly why
/// turning the mode off kept Direct instead of inventing a route.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct NoVpnModeResult {
    snapshot: Snapshot,
    nothing_to_restore: bool,
}

/// Toggle "no VPN/proxy mode" from the Accounts panel.
/// On = Direct right away (the shell confirms the real-IP warning
/// first; cancel never reaches here). Off = restore the previous
/// non-direct route remembered in backend state — VPN, manual
/// proxy — else the VPN when a profile exists, else
/// stay Direct and report `nothing_to_restore`. Idempotent: a
/// repeated request for the state already in effect (rapid
/// double-click, stale UI) changes nothing and churns no route.
#[tauri::command]
async fn set_no_vpn_mode(app: AppHandle, enabled: bool) -> Result<NoVpnModeResult, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    // Decide + register inside the gate: reading the route first
    // let a racing toggle/hotkey change it between the read and
    // the request, so this call then overrode the newer choice
    // (e.g. restoring the VPN right after the user went Direct,
    // or going Direct right after they picked a manual proxy).
    let nothing_to_restore = std::sync::Arc::new(std::sync::Mutex::new(false));
    let flag = nothing_to_restore.clone();
    request_route_decided(app.clone(), move |state| {
        let mut store = state.store.lock().unwrap();
        let target = if enabled {
            if store.state.route.is_direct() {
                None
            } else {
                Some(RoutePref::Direct)
            }
        } else if !store.state.route.is_direct() {
            None
        } else {
            match store.state.restorable_previous_route() {
                Some(route) => Some(route),
                None => {
                    // Drop any dangling memory so the snapshot's
                    // can-restore flag and the next attempt agree
                    // with what just happened.
                    if store.state.previous_non_direct_route.is_some() {
                        store.state.previous_non_direct_route = None;
                        let _ = store.save_state();
                    }
                    *flag.lock().unwrap() = true;
                    None
                }
            }
        };
        drop(store);
        if target.is_some() {
            // A manual route action resets the reconnect budget;
            // an idempotent no-op must not.
            *state.reconnect_attempts.lock().unwrap() = 0;
        }
        target
    });
    let nothing_to_restore = *nothing_to_restore.lock().unwrap();
    Ok(NoVpnModeResult {
        snapshot: snapshot(&app),
        nothing_to_restore,
    })
}

#[tauri::command]
async fn check_ip(app: AppHandle) -> Result<Snapshot, String> {
    let (phase, proxy, generation) = {
        let state = app.state::<AppState>();
        let phase = state.machine.lock().unwrap().phase;
        let proxy = state.forwarder.proxy_url();
        (phase, proxy, state.route_gate.current())
    };
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app_clone.state::<AppState>();
        // A route change during the probe makes the result stale:
        // writing it would show the old route's IP as current.
        if !state.route_gate.is_current(generation) {
            return;
        }
        // Writes are gated on the generation: a route change
        // mid-probe makes the result describe the old route.
        match phase {
            Phase::Connected => {
                if let Ok(ip) = ip::probe_public_ip(Some(proxy.as_str())) {
                    write_public_ip_if_current(&state, generation, ip);
                }
            }
            Phase::Off => {
                if let Ok(ip) = ip::probe_public_ip(None) {
                    state.route_gate.run_if_current(generation, || {
                        *state.direct_ip.lock().unwrap() = Some(ip.clone());
                        *state.public_ip.lock().unwrap() = Some(ip);
                    });
                }
            }
            _ => {}
        }
        if state.route_gate.is_current(generation) {
            emit_state(&app_clone);
        }
    });
    Ok(snapshot(&app))
}

/// Accounts the app must not put to sleep on its own: the agent is
/// working or waits for a decision, or a new side chat is being saved.
fn busy_accounts(app: &AppHandle) -> std::collections::HashSet<String> {
    let state = app.state::<AppState>();
    let ids: Vec<String> = {
        let store = state.store.lock().unwrap();
        store.state.accounts.iter().map(|a| a.id.clone()).collect()
    };
    let mut busy: std::collections::HashSet<String> = {
        let radar = state.agent_radar.lock().unwrap();
        let now = now_secs();
        ids.into_iter()
            .filter(|id| {
                matches!(
                    radar.view(id, now).0,
                    radar::AgentStatus::Working | radar::AgentStatus::WaitingApproval
                )
            })
            .collect()
    };
    if let Some(tracking) = state.new_chat_tracking.lock().unwrap().as_ref() {
        busy.insert(tracking.account_id.clone());
    }
    busy
}

/// Everything that follows marking accounts as sleeping: remember the
/// open page, drop live status, and close the webview so its memory is
/// freed. The browser profile (the login) stays on disk.
fn release_sleeping_accounts(app: &AppHandle, ids: &[String]) {
    let state = app.state::<AppState>();
    for id in ids {
        let webview = app.get_webview(&account_label(id));
        let url = webview
            .as_ref()
            .and_then(|w| w.url().ok())
            .filter(is_account_page_url);
        if let Some(url) = url {
            let mut store = state.store.lock().unwrap();
            if let Some(account) = store.state.accounts.iter_mut().find(|a| &a.id == id) {
                account.last_url = Some(url.to_string());
            }
            let _ = store.save_state();
        }
        if let Some(webview) = webview {
            let _ = webview.close();
        }
        state.agent_radar.lock().unwrap().forget(id);
        state.pages.lock().unwrap().forget(id);
        forget_auto_approve(app, id);
        record_activity(app, "account-sleep", Some(id), "");
    }
}

/// Tell the user which accounts the limit put to sleep.
fn announce_auto_sleep(app: &AppHandle, ids: &[String]) {
    let (names, limit) = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        let names: Vec<String> = store
            .state
            .accounts
            .iter()
            .filter(|a| ids.contains(&a.id))
            .map(|a| a.name.clone())
            .collect();
        (names, store.state.max_awake_accounts)
    };
    match names.as_slice() {
        [] => {}
        [name] => toast(
            app,
            &format!("{name} ditidurkan. Paling banyak {limit} akun berjalan bersamaan."),
        ),
        _ => toast(
            app,
            &format!(
                "{} akun ditidurkan. Paling banyak {limit} akun berjalan bersamaan.",
                names.len()
            ),
        ),
    }
}

/// Bring the number of running accounts back under the limit, as far
/// as the rules in awake.rs allow. The open account keeps running.
fn enforce_awake_limit(app: &AppHandle) -> Result<(), String> {
    let busy = busy_accounts(app);
    let slept = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let slept = awake::trim(&mut store.state, &busy);
        if !slept.is_empty() {
            store.save_state()?;
        }
        slept
    };
    release_sleeping_accounts(app, &slept);
    announce_auto_sleep(app, &slept);
    Ok(())
}

#[tauri::command]
async fn set_max_awake_accounts(app: AppHandle, count: u32) -> Result<Snapshot, String> {
    if awake::clamp(count) != count {
        return Err(format!(
            "Batas akun berjalan harus antara 1 dan {}.",
            awake::MAX_LIMIT
        ));
    }
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        store.state.max_awake_accounts = count;
        store.save_state()?;
    }
    enforce_awake_limit(&app)?;
    show_active_account_webview(&app);
    emit_state(&app);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn add_account(app: AppHandle, name: String) -> Result<Snapshot, String> {
    let busy = busy_accounts(&app);
    let (account, slept) = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let slept = awake::make_room(&mut store.state, None, &busy)?;
        let name = wgconf::sanitize_name(&name, &store.state.next_account_name());
        let account = store.state.push_new_account(name, Some(now_secs()));
        store.state.active_account_id = Some(account.id.clone());
        store.save_state()?;
        (account, slept)
    };
    release_sleeping_accounts(&app, &slept);
    // Create the permanent webview now; it stays hidden while the route
    // is blocked/connecting or a modal is open, and loads through the
    // forwarder once traffic is allowed.
    {
        let accounts = {
            let state = app.state::<AppState>();
            let store = state.store.lock().unwrap();
            store.state.accounts.clone()
        };
        for other in &accounts {
            if other.id != account.id {
                if let Some(webview) = app.get_webview(&account_label(&other.id)) {
                    let _ = webview.hide();
                }
            }
        }
    }
    // The account is already saved; an error here invited a retry
    // that created a duplicate. Toast and hand back real state.
    match create_account_webview(&app, &account) {
        Ok(()) => show_active_account_webview(&app),
        Err(e) => toast(
            &app,
            &format!("Akun sudah ditambahkan, tetapi halamannya belum bisa dibuka: {e}"),
        ),
    }
    record_activity(&app, "account-added", Some(&account.id), "");
    announce_auto_sleep(&app, &slept);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Put an account on screen without waking it: a sleeping one gets the
/// UI's sleeping screen, a running one is opened as usual.
#[tauri::command]
async fn view_account(app: AppHandle, account_id: String) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let sleeping = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(sleeping) = store
            .state
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .map(|a| a.sleeping)
        else {
            return Err("Akun itu sudah tidak ada.".to_string());
        };
        if sleeping {
            store.state.active_account_id = Some(account_id.clone());
            store.save_state()?;
        }
        sleeping
    };
    if !sleeping {
        return switch_account(app, account_id).await;
    }
    show_active_account_webview(&app);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Open an account and wake it when it sleeps. Fails with
/// `awake-limit`, changing nothing, when the limit leaves no room.
#[tauri::command]
async fn switch_account(app: AppHandle, account_id: String) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let busy = busy_accounts(&app);
    let (accounts, was_sleeping, slept) = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        if !store.state.accounts.iter().any(|a| a.id == account_id) {
            return Err("Akun itu sudah tidak ada.".to_string());
        }
        let was_sleeping = store
            .state
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .map(|a| a.sleeping)
            .unwrap_or(false);
        let slept = if was_sleeping {
            awake::make_room(&mut store.state, Some(&account_id), &busy)?
        } else {
            Vec::new()
        };
        store.state.active_account_id = Some(account_id.clone());
        if let Some(account) = store.state.accounts.iter_mut().find(|a| a.id == account_id) {
            account.sleeping = false; // switching to it wakes it
            account.last_active_at = Some(now_secs());
        }
        store.save_state()?;
        (store.state.accounts.clone(), was_sleeping, slept)
    };
    release_sleeping_accounts(&app, &slept);
    // The permanent webview should already exist; create it if an
    // earlier attempt failed, so switching doubles as a retry.
    if let Some(account) = accounts.iter().find(|a| a.id == account_id) {
        create_account_webview(&app, account)?;
    }
    {
        // Opening the account clears its done badge; waking starts
        // from unknown until the fresh page reports.
        let state = app.state::<AppState>();
        let mut radar = state.agent_radar.lock().unwrap();
        if was_sleeping {
            radar.forget(&account_id);
        } else {
            radar.mark_viewed(&account_id, now_secs());
        }
    }
    if was_sleeping {
        record_activity(&app, "account-wake", Some(&account_id), "");
    }
    announce_auto_sleep(&app, &slept);
    show_active_account_webview(&app);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Sleep/wake one account. Sleeping closes its webview so the OS
/// reclaims the memory; the isolated profile with the login session
/// stays on disk, so waking needs no sign-in again. Waking goes
/// through create_account_webview, i.e. the same forwarder route,
/// isolation init script, and fail-closed visibility as any account.
/// Sleeping the active account moves the view to the next awake
/// account when one exists.
#[tauri::command]
async fn set_account_sleeping(
    app: AppHandle,
    account_id: String,
    sleeping: bool,
) -> Result<Snapshot, String> {
    if !sleeping {
        // Wake = open it: same path as switching to the account.
        return switch_account(app, account_id).await;
    }
    let next_active = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(account) = store.state.accounts.iter_mut().find(|a| a.id == account_id) else {
            return Err("Akun itu sudah tidak ada.".to_string());
        };
        if account.sleeping {
            drop(store);
            return Ok(snapshot(&app));
        }
        account.sleeping = true;
        let mut next_active = None;
        if store.state.active_account_id.as_deref() == Some(account_id.as_str()) {
            if let Some(next) = store.state.accounts.iter_mut().find(|a| !a.sleeping) {
                next.last_active_at = Some(now_secs());
                next_active = Some(next.clone());
            }
            if let Some(next) = &next_active {
                store.state.active_account_id = Some(next.id.clone());
            }
        }
        store.save_state()?;
        next_active
    };
    release_sleeping_accounts(&app, std::slice::from_ref(&account_id));
    if let Some(next) = &next_active {
        create_account_webview(&app, next)?;
        app.state::<AppState>()
            .agent_radar
            .lock()
            .unwrap()
            .mark_viewed(&next.id, now_secs());
    }
    show_active_account_webview(&app);
    emit_state(&app);
    Ok(snapshot(&app))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CleanupReport {
    before_mb: Option<u64>,
    after_mb: Option<u64>,
    slept_accounts: usize,
}

/// Clear Cache Storage on every awake account page. Cookies, local
/// storage and the login session are deliberately untouched.
fn clear_page_caches(app: &AppHandle) {
    let accounts = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store.state.accounts.clone()
    };
    for account in accounts.iter().filter(|a| !a.sleeping) {
        if let Some(webview) = app.get_webview(&account_label(&account.id)) {
            let _ = webview.eval(
                "if (window.caches) { caches.keys().then(function (ks) {                  ks.forEach(function (k) { caches.delete(k); }); }); }",
            );
        }
    }
}

/// Clean up: sleep every non-active awake account (closing its
/// webview frees the renderer), clear page caches, and report the
/// process-tree RSS before/after honestly. The active account and
/// every login session stay exactly as they were.
#[tauri::command]
async fn clean_up(app: AppHandle) -> Result<CleanupReport, String> {
    let before = memory::process_tree_rss_bytes();
    let slept_ids: Vec<String> = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let active = store.state.active_account_id.clone();
        let mut slept = Vec::new();
        for account in store.state.accounts.iter_mut() {
            if !account.sleeping && Some(&account.id) != active.as_ref() {
                account.sleeping = true;
                slept.push(account.id.clone());
            }
        }
        if !slept.is_empty() {
            store.save_state()?;
        }
        slept
    };
    release_sleeping_accounts(&app, &slept_ids);
    clear_page_caches(&app);
    show_active_account_webview(&app);
    emit_state(&app);
    // Give the OS a moment to reclaim renderer processes before
    // measuring, or the after number is meaningless. (Off the
    // async executor: a blocking sleep here stalls other commands.)
    let after = tauri::async_runtime::spawn_blocking(|| {
        std::thread::sleep(std::time::Duration::from_millis(900));
        memory::process_tree_rss_bytes()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(CleanupReport {
        before_mb: before.map(|b| b / (1024 * 1024)),
        after_mb: after.map(|b| b / (1024 * 1024)),
        slept_accounts: slept_ids.len(),
    })
}

#[tauri::command]
async fn rename_account(
    app: AppHandle,
    account_id: String,
    name: String,
) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let mut store = state.store.lock().unwrap();
    let Some(account) = store.state.accounts.iter_mut().find(|a| a.id == account_id) else {
        return Err("Akun itu sudah tidak ada.".to_string());
    };
    account.name = wgconf::sanitize_name(&name, "Akun");
    store.save_state()?;
    drop(store);
    emit_state(&app);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn delete_account(app: AppHandle, account_id: String) -> Result<Snapshot, String> {
    let (removed, next_active) = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(index) = store.state.accounts.iter().position(|a| a.id == account_id) else {
            return Err("Akun itu sudah tidak ada.".to_string());
        };
        let removed = store.state.accounts.remove(index);
        store
            .state
            .media_permissions
            .retain(|p| p.account_id != account_id);
        // The click log carries card summaries: deleting the
        // account deletes its log entries too.
        store
            .state
            .auto_approve_log
            .retain(|entry| entry.account_id != account_id);
        store.state.forget_account_references(&account_id);
        let was_active = store.state.active_account_id.as_deref() == Some(account_id.as_str());
        if was_active {
            // Prefer an awake account; deleting one account must
            // not wake a sleeping one (renderer + page reload the
            // user deliberately avoided).
            store.state.active_account_id = store
                .state
                .accounts
                .iter()
                .find(|a| !a.sleeping)
                .or_else(|| store.state.accounts.first())
                .map(|a| a.id.clone());
        }
        // Only switch when the deleted account was active: switching
        // to the (possibly sleeping) active account woke it.
        let next = if was_active {
            store.state.active_account_id.clone()
        } else {
            None
        };
        store.save_state()?;
        (removed, next)
    };
    if let Some(webview) = app.get_webview(&account_label(&account_id)) {
        let _ = webview.close();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _ = &removed;
    // Delete the isolated browser profile data.
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let _ = app.remove_profile(profile_bytes(&removed)).await;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        remove_account_folder(&app, &account_id);
    }
    close_auth_popups(&app);
    app.state::<AppState>()
        .agent_radar
        .lock()
        .unwrap()
        .forget(&account_id);
    app.state::<AppState>()
        .pages
        .lock()
        .unwrap()
        .forget(&account_id);
    forget_auto_approve(&app, &account_id);
    record_activity(&app, "account-deleted", Some(&account_id), "");
    if let Some(next) = next_active {
        let sleeping = {
            let state = app.state::<AppState>();
            let store = state.store.lock().unwrap();
            store
                .state
                .accounts
                .iter()
                .find(|a| a.id == next)
                .map(|a| a.sleeping)
                .unwrap_or(false)
        };
        if sleeping {
            hide_account_webviews(&app);
        } else {
            let _ = switch_account(app.clone(), next).await;
        }
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

// ------------------------------------------------------ organize
// Folders group accounts; projects hold saved side chats. Every
// command validates in organize.rs, persists, and returns the
// fresh snapshot. Undo is restore_organize with the previous
// state the shell kept — validated like a backup, never trusted.

fn organize_save(app: &AppHandle) -> Result<Snapshot, String> {
    emit_state(app);
    Ok(snapshot(app))
}

#[tauri::command]
async fn create_folder(app: AppHandle, name: String) -> Result<Snapshot, String> {
    let name = organize::clean_name(&name)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        if store.state.folders.len() >= organize::MAX_FOLDERS {
            return Err("Jumlah folder sudah maksimal.".to_string());
        }
        store.state.folders.push(organize::AccountFolder {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            collapsed: false,
        });
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn rename_folder(
    app: AppHandle,
    folder_id: String,
    name: String,
) -> Result<Snapshot, String> {
    let name = organize::clean_name(&name)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(folder) = store.state.folders.iter_mut().find(|f| f.id == folder_id) else {
            return Err("Folder itu sudah tidak ada.".to_string());
        };
        folder.name = name;
        store.save_state()?;
    }
    organize_save(&app)
}

/// Deleting a folder never deletes its accounts: they return to
/// the ungrouped list. The shell confirms first and offers Undo.
#[tauri::command]
async fn delete_folder(app: AppHandle, folder_id: String) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(index) = store.state.folders.iter().position(|f| f.id == folder_id) else {
            return Err("Folder itu sudah tidak ada.".to_string());
        };
        store.state.folders.remove(index);
        for account in &mut store.state.accounts {
            if account.folder_id.as_deref() == Some(folder_id.as_str()) {
                account.folder_id = None;
            }
        }
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn set_folder_collapsed(
    app: AppHandle,
    folder_id: String,
    collapsed: bool,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(folder) = store.state.folders.iter_mut().find(|f| f.id == folder_id) else {
            return Err("Folder itu sudah tidak ada.".to_string());
        };
        folder.collapsed = collapsed;
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn move_folder(
    app: AppHandle,
    folder_id: String,
    to_index: usize,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(from) = store.state.folders.iter().position(|f| f.id == folder_id) else {
            return Err("Folder itu sudah tidak ada.".to_string());
        };
        organize::reorder(&mut store.state.folders, from, to_index)?;
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn move_account_to_folder(
    app: AppHandle,
    account_id: String,
    folder_id: Option<String>,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        if let Some(id) = &folder_id {
            if !store.state.folders.iter().any(|f| &f.id == id) {
                return Err("Folder itu sudah tidak ada.".to_string());
            }
        }
        let Some(account) = store.state.accounts.iter_mut().find(|a| a.id == account_id) else {
            return Err("Akun itu sudah tidak ada.".to_string());
        };
        account.folder_id = folder_id;
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn create_project(app: AppHandle, name: String) -> Result<Snapshot, String> {
    let name = organize::clean_name(&name)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        if store.state.projects.len() >= organize::MAX_PROJECTS {
            return Err("Jumlah proyek sudah maksimal.".to_string());
        }
        store.state.projects.push(organize::Project {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            collapsed: false,
            chats: Vec::new(),
            decisions: Vec::new(),
        });
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn rename_project(
    app: AppHandle,
    project_id: String,
    name: String,
) -> Result<Snapshot, String> {
    let name = organize::clean_name(&name)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(project) = store.state.projects.iter_mut().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        project.name = name;
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn delete_project(app: AppHandle, project_id: String) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(index) = store.state.projects.iter().position(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        store.state.projects.remove(index);
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn set_project_collapsed(
    app: AppHandle,
    project_id: String,
    collapsed: bool,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(project) = store.state.projects.iter_mut().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        project.collapsed = collapsed;
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn move_project(
    app: AppHandle,
    project_id: String,
    to_index: usize,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(from) = store.state.projects.iter().position(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        organize::reorder(&mut store.state.projects, from, to_index)?;
        store.save_state()?;
    }
    organize_save(&app)
}

fn check_chat_account(store: &Store, account_id: &str) -> Result<(), String> {
    if account_id.is_empty() || !store.state.accounts.iter().any(|a| a.id == account_id) {
        return Err("Pilih akun untuk chat ini.".to_string());
    }
    Ok(())
}

#[tauri::command]
async fn add_saved_chat(
    app: AppHandle,
    project_id: String,
    title: String,
    url: String,
    account_id: String,
) -> Result<Snapshot, String> {
    let title = organize::clean_title(&title)?;
    let url = organize::validate_muse_url(&url)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        check_chat_account(&store, &account_id)?;
        let Some(project) = store.state.projects.iter_mut().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        if project.chats.len() >= organize::MAX_CHATS_PER_PROJECT {
            return Err("Proyek itu sudah penuh.".to_string());
        }
        project.chats.push(organize::SavedChat {
            id: uuid::Uuid::new_v4().to_string(),
            title,
            url,
            account_id,
            tags: Vec::new(),
            status: String::new(),
        });
        store.save_state()?;
    }
    organize_save(&app)
}

/// Save the active account's current page as a side chat. The
/// link is the account's last muse.ai page (the same value the
/// app reopens on wake); a sign-in page or a never-opened account
/// is an honest error, not a saved login link.
#[tauri::command]
async fn save_current_chat(
    app: AppHandle,
    project_id: String,
    title: String,
) -> Result<Snapshot, String> {
    let title = organize::clean_title(&title)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(active_id) = store.state.active_account_id.clone() else {
            return Err("Buka akun dulu, lalu simpan chatnya.".to_string());
        };
        let Some(account) = store.state.accounts.iter().find(|a| a.id == active_id) else {
            return Err("Buka akun dulu, lalu simpan chatnya.".to_string());
        };
        if account.sleeping {
            return Err("Akun ini sedang tidur. Bangunkan dan buka chatnya dulu.".to_string());
        }
        let Some(last_url) = account.last_url.clone() else {
            return Err("Akun ini belum membuka halaman Muse. Buka chatnya dulu.".to_string());
        };
        if looks_like_sign_in_url(&last_url) {
            return Err(
                "Akun ini masih di halaman login. Login dan buka chatnya dulu.".to_string(),
            );
        }
        let url = organize::validate_muse_url(&last_url).map_err(|_| {
            "Halaman yang terbuka bukan muse.ai, jadi tidak bisa disimpan.".to_string()
        })?;
        let Some(project) = store.state.projects.iter_mut().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        if project.chats.len() >= organize::MAX_CHATS_PER_PROJECT {
            return Err("Proyek itu sudah penuh.".to_string());
        }
        project.chats.push(organize::SavedChat {
            id: uuid::Uuid::new_v4().to_string(),
            title,
            url,
            account_id: active_id,
            tags: Vec::new(),
            status: String::new(),
        });
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn update_saved_chat(
    app: AppHandle,
    project_id: String,
    chat_id: String,
    title: String,
    url: String,
    account_id: String,
) -> Result<Snapshot, String> {
    let title = organize::clean_title(&title)?;
    let url = organize::validate_muse_url(&url)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        check_chat_account(&store, &account_id)?;
        let Some(project) = store.state.projects.iter_mut().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        let Some(chat) = project.chats.iter_mut().find(|c| c.id == chat_id) else {
            return Err("Chat tersimpan itu sudah tidak ada.".to_string());
        };
        chat.title = title;
        chat.url = url;
        chat.account_id = account_id;
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn delete_saved_chat(
    app: AppHandle,
    project_id: String,
    chat_id: String,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(project) = store.state.projects.iter_mut().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        let Some(index) = project.chats.iter().position(|c| c.id == chat_id) else {
            return Err("Chat tersimpan itu sudah tidak ada.".to_string());
        };
        project.chats.remove(index);
        store.save_state()?;
    }
    organize_save(&app)
}

fn find_saved_chat_mut<'a>(
    projects: &'a mut [organize::Project],
    project_id: &str,
    chat_id: &str,
) -> Result<&'a mut organize::SavedChat, String> {
    let Some(project) = projects.iter_mut().find(|p| p.id == project_id) else {
        return Err("Proyek itu sudah tidak ada.".to_string());
    };
    let Some(chat) = project.chats.iter_mut().find(|c| c.id == chat_id) else {
        return Err("Chat tersimpan itu sudah tidak ada.".to_string());
    };
    Ok(chat)
}

/// Add one free-form label to a saved chat. Duplicates (any
/// casing) are an honest error, not a silent no-op the user
/// would read as "it did not save".
#[tauri::command]
async fn add_chat_tag(
    app: AppHandle,
    project_id: String,
    chat_id: String,
    tag: String,
) -> Result<Snapshot, String> {
    let tag = organize::clean_tag(&tag)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let chat = find_saved_chat_mut(&mut store.state.projects, &project_id, &chat_id)?;
        if chat
            .tags
            .iter()
            .any(|t| organize::tag_key(t) == organize::tag_key(&tag))
        {
            return Err("Chat ini sudah punya label itu.".to_string());
        }
        if chat.tags.len() >= organize::MAX_TAGS_PER_CHAT {
            return Err("Label di chat ini sudah maksimal.".to_string());
        }
        chat.tags.push(tag);
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn remove_chat_tag(
    app: AppHandle,
    project_id: String,
    chat_id: String,
    tag: String,
) -> Result<Snapshot, String> {
    let key = organize::tag_key(&organize::clean_tag(&tag)?);
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let chat = find_saved_chat_mut(&mut store.state.projects, &project_id, &chat_id)?;
        let Some(index) = chat.tags.iter().position(|t| organize::tag_key(t) == key) else {
            return Err("Label itu sudah tidak ada di chat ini.".to_string());
        };
        chat.tags.remove(index);
        store.save_state()?;
    }
    organize_save(&app)
}

/// Set (or clear, with "") the manual status of a saved chat.
/// Only ever called from the user's own tap — the radar
/// suggestion in the shell still lands here as a user action,
/// so a stored status is never an app guess.
#[tauri::command]
async fn set_chat_status(
    app: AppHandle,
    project_id: String,
    chat_id: String,
    status: String,
) -> Result<Snapshot, String> {
    if !organize::valid_chat_status(&status) {
        return Err("Status itu tidak dikenal.".to_string());
    }
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let chat = find_saved_chat_mut(&mut store.state.projects, &project_id, &chat_id)?;
        chat.status = status;
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn add_decision_note(
    app: AppHandle,
    project_id: String,
    text: String,
) -> Result<Snapshot, String> {
    let text = organize::clean_decision(&text)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(project) = store.state.projects.iter_mut().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        if project.decisions.len() >= organize::MAX_DECISIONS_PER_PROJECT {
            return Err("Catatan keputusan di proyek ini sudah maksimal.".to_string());
        }
        let now = now_secs() as i64;
        project.decisions.push(organize::DecisionNote {
            id: uuid::Uuid::new_v4().to_string(),
            text,
            created_at: now,
            updated_at: now,
        });
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn update_decision_note(
    app: AppHandle,
    project_id: String,
    note_id: String,
    text: String,
) -> Result<Snapshot, String> {
    let text = organize::clean_decision(&text)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(project) = store.state.projects.iter_mut().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        let Some(note) = project.decisions.iter_mut().find(|n| n.id == note_id) else {
            return Err("Catatan itu sudah tidak ada.".to_string());
        };
        note.text = text;
        // Editing never rewrites when the decision was made.
        note.updated_at = (now_secs() as i64).max(note.created_at);
        store.save_state()?;
    }
    organize_save(&app)
}

#[tauri::command]
async fn delete_decision_note(
    app: AppHandle,
    project_id: String,
    note_id: String,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(project) = store.state.projects.iter_mut().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        let Some(index) = project.decisions.iter().position(|n| n.id == note_id) else {
            return Err("Catatan itu sudah tidak ada.".to_string());
        };
        project.decisions.remove(index);
        store.save_state()?;
    }
    organize_save(&app)
}

/// Reorder inside one project, or move to another project
/// (to_index clamped to the target's end).
#[tauri::command]
async fn move_saved_chat(
    app: AppHandle,
    from_project_id: String,
    chat_id: String,
    to_project_id: String,
    to_index: usize,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        if !store.state.projects.iter().any(|p| p.id == to_project_id) {
            return Err("Proyek itu sudah tidak ada.".to_string());
        }
        let Some(from_project) = store
            .state
            .projects
            .iter_mut()
            .find(|p| p.id == from_project_id)
        else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        let Some(from) = from_project.chats.iter().position(|c| c.id == chat_id) else {
            return Err("Chat tersimpan itu sudah tidak ada.".to_string());
        };
        if from_project_id == to_project_id {
            organize::reorder(&mut from_project.chats, from, to_index)?;
        } else {
            let chat = from_project.chats.remove(from);
            let target = store
                .state
                .projects
                .iter_mut()
                .find(|p| p.id == to_project_id)
                .unwrap();
            if target.chats.len() >= organize::MAX_CHATS_PER_PROJECT {
                // Put it back: a failed move must not lose the chat.
                let source = store
                    .state
                    .projects
                    .iter_mut()
                    .find(|p| p.id == from_project_id)
                    .unwrap();
                source.chats.insert(from, chat);
                return Err("Proyek itu sudah penuh.".to_string());
            }
            let at = to_index.min(target.chats.len());
            target.chats.insert(at, chat);
        }
        store.save_state()?;
    }
    organize_save(&app)
}

/// Open a saved chat in its linked account: wake/switch to that
/// account (same fail-closed route + isolation as any switch),
/// then navigate its own webview. Never the system browser. A
/// missing account is an honest error; the shell offers fix/delete.
#[tauri::command]
async fn open_saved_chat(
    app: AppHandle,
    project_id: String,
    chat_id: String,
) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let (account_id, url) = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        let Some(project) = store.state.projects.iter().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        let Some(chat) = project.chats.iter().find(|c| c.id == chat_id) else {
            return Err("Chat tersimpan itu sudah tidak ada.".to_string());
        };
        if chat.account_id.is_empty()
            || !store.state.accounts.iter().any(|a| a.id == chat.account_id)
        {
            return Err(
                "Akun untuk chat ini sudah tidak ada. Ubah chatnya untuk memilih akun lain, atau hapus."
                    .to_string(),
            );
        }
        // Re-validate at open time: state on disk is not trusted.
        let url = organize::validate_muse_url(&chat.url)?;
        (chat.account_id.clone(), url)
    };
    switch_account(app.clone(), account_id.clone()).await?;
    let parsed = Url::parse(&url).map_err(|e| e.to_string())?;
    open_account_page(&app, &account_id, parsed)?;
    Ok(snapshot(&app))
}

/// Open a room side-chat marker link in the named account: the
/// shell resolved the marker's account name to an account id on
/// this device; here the link is re-validated strictly (exactly
/// https://muse.ai/thread/<id>, nothing riding along — room
/// text is written by someone else), the account is woken/switched
/// through the same fail-closed route as any switch, and its own
/// webview navigates. Never the system browser, never a different
/// account than the one asked for.
#[tauri::command]
async fn open_account_thread(
    app: AppHandle,
    account_id: String,
    url: String,
) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let url = organize::validate_muse_thread_url(&url)?;
    {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        if !store.state.accounts.iter().any(|a| a.id == account_id) {
            return Err("Akun itu sudah tidak ada.".to_string());
        }
    }
    switch_account(app.clone(), account_id.clone()).await?;
    let parsed = Url::parse(&url).map_err(|e| e.to_string())?;
    open_account_page(&app, &account_id, parsed)?;
    Ok(snapshot(&app))
}

/// How long a new-side-chat capture waits for the created chat's
/// URL before giving up honestly. Long enough to sign in, think,
/// and write a first message; the banner counts it down and
/// Cancel ends it sooner.
const NEW_CHAT_TRACKING_SECS: u64 = 10 * 60;
/// After opening the new-chat page (and after a sign-in detour),
/// URLs seen during this settle window join the baseline instead
/// of capturing: /thread/new may redirect to home/the main chat
/// (signed out, or the route changes), and filing that landing
/// page as the new side chat would be a wrong save. The created
/// /thread/<uuid> only appears after the first message, well
/// past this window; if it never appears the capture times out
/// honestly with nothing saved.
const NEW_CHAT_SETTLE: std::time::Duration = std::time::Duration::from_secs(4);

/// End the in-flight capture (only if `id` is still the current
/// one) and tell the shell how it ended.
fn finish_new_side_chat(
    app: &AppHandle,
    id: &str,
    status: &str,
    chat_id: Option<String>,
    message: Option<&str>,
) {
    let tracking = {
        let state = app.state::<AppState>();
        let mut slot = state.new_chat_tracking.lock().unwrap();
        match slot.as_ref() {
            Some(current) if current.id == id => slot.take(),
            _ => None,
        }
    };
    let Some(tracking) = tracking else {
        return; // cancelled or superseded; that path already spoke
    };
    let _ = app.emit(
        "new-side-chat",
        NewChatEvent {
            status: status.to_string(),
            project_id: tracking.project_id.clone(),
            chat_id,
            title: tracking.title.clone(),
            project_name: tracking.project_name.clone(),
            account_name: tracking.account_name.clone(),
            message: message.map(str::to_string),
        },
    );
    emit_state(app);
}

/// Poll the tracked account's webview URL until the created
/// chat's URL appears (stable across two polls), the deadline
/// passes, or the project/account goes away. The capture rule
/// itself is organize::capture_candidate (unit-tested); this
/// loop only owns timing, baseline growth, and persistence.
async fn poll_new_side_chat(app: AppHandle, id: String, mut baseline: Vec<String>) {
    let mut settle_until = std::time::Instant::now() + NEW_CHAT_SETTLE;
    let mut candidate: Option<(String, u32)> = None;
    let mut sign_in_seen = false;
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        let tracking = {
            let state = app.state::<AppState>();
            let current = state.new_chat_tracking.lock().unwrap().clone();
            current
        };
        let Some(tracking) = tracking.filter(|t| t.id == id) else {
            return; // cancelled / superseded / already finished
        };
        if now_secs() >= tracking.expires_at {
            finish_new_side_chat(&app, &id, "timeout", None, None);
            return;
        }
        // The project or account can be deleted/slept mid-wait;
        // end honestly instead of capturing into nothing.
        let gone = {
            let state = app.state::<AppState>();
            let store = state.store.lock().unwrap();
            if !store
                .state
                .projects
                .iter()
                .any(|p| p.id == tracking.project_id)
            {
                Some("project-gone")
            } else {
                match store
                    .state
                    .accounts
                    .iter()
                    .find(|a| a.id == tracking.account_id)
                {
                    None => Some("account-gone"),
                    Some(account) if account.sleeping => Some("account-sleeping"),
                    Some(_) => None,
                }
            }
        };
        if let Some(code) = gone {
            finish_new_side_chat(&app, &id, "error", None, Some(code));
            return;
        }
        // While locked the page is hidden and unreachable; do
        // not file a capture behind the lock screen. The
        // deadline still runs, so a long lock ends in timeout.
        if *app.state::<AppState>().locked.lock().unwrap() {
            candidate = None;
            continue;
        }
        // Fail-closed route: /thread/new cannot load yet, so
        // keep pushing the settle window out (Android's
        // newChatLoadPending does the same). Otherwise the
        // window expires while blocked and a redirect to the
        // main chat right after unblocking could capture as
        // if it were the created chat. Deadline still runs.
        if !app
            .state::<AppState>()
            .machine
            .lock()
            .unwrap()
            .traffic_allowed()
        {
            candidate = None;
            settle_until = std::time::Instant::now() + NEW_CHAT_SETTLE;
            continue;
        }
        let Some(webview) = app.get_webview(&account_label(&tracking.account_id)) else {
            continue; // still being created; deadline still applies
        };
        let Ok(url) = webview.url() else {
            continue;
        };
        let url = url.to_string();
        if looks_like_sign_in_url(&url) {
            // Sign-in detour: whatever page follows it is the
            // landing page, not the created chat — re-settle.
            sign_in_seen = true;
            candidate = None;
            if !baseline.contains(&url) {
                baseline.push(url);
            }
            settle_until = std::time::Instant::now() + NEW_CHAT_SETTLE;
            continue;
        }
        if sign_in_seen || std::time::Instant::now() < settle_until {
            sign_in_seen = false;
            if !baseline.contains(&url) {
                baseline.push(url);
            }
            continue;
        }
        let Some(found) = organize::capture_candidate(&url, &baseline, test_home_active()) else {
            candidate = None;
            continue;
        };
        // Require the same URL twice in a row: a redirect chain
        // must not file its first hop.
        let stable = match &candidate {
            Some((seen, count)) if *seen == found => *count + 1,
            _ => 1,
        };
        if stable < 2 {
            candidate = Some((found, stable));
            continue;
        }
        // Capture: re-validate and persist exactly like a pasted
        // link. Same URL already in this project = already-saved,
        // never a duplicate.
        let outcome = {
            let state = app.state::<AppState>();
            let mut store = state.store.lock().unwrap();
            match store
                .state
                .projects
                .iter_mut()
                .find(|p| p.id == tracking.project_id)
            {
                None => Err("project-gone"),
                Some(project) => {
                    if let Some(existing) = project.chats.iter().find(|c| c.url == found) {
                        Ok(("already-saved", Some(existing.id.clone())))
                    } else if project.chats.len() >= organize::MAX_CHATS_PER_PROJECT {
                        Err("project-full")
                    } else {
                        let chat_id = uuid::Uuid::new_v4().to_string();
                        project.chats.push(organize::SavedChat {
                            id: chat_id.clone(),
                            title: tracking.title.clone(),
                            url: found,
                            account_id: tracking.account_id.clone(),
                            tags: Vec::new(),
                            status: String::new(),
                        });
                        match store.save_state() {
                            Ok(()) => Ok(("captured", Some(chat_id))),
                            Err(_) => Err("save-failed"),
                        }
                    }
                }
            }
        };
        match outcome {
            Ok((status, chat_id)) => finish_new_side_chat(&app, &id, status, chat_id, None),
            Err(code) => finish_new_side_chat(&app, &id, "error", None, Some(code)),
        }
        return;
    }
}

/// Start a new side chat for a project: wake/switch to the chosen
/// account, open the muse.ai new-side-chat page (/thread/new —
/// never home, which redirects to the main chat) in its own
/// webview, and track that webview's URL until the created
/// chat's URL (/thread/<uuid>) appears — then file
/// {title, link, account} into the project with no pasting.
/// One capture at a time; Cancel and the 10-minute timeout end
/// it honestly. Fail-closed route rules are untouched: while
/// the route is blocked the page simply does not load, and
/// tracking waits or times out.
#[tauri::command]
async fn start_new_side_chat(
    app: AppHandle,
    project_id: String,
    account_id: String,
    title: String,
) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let title = organize::clean_title(&title)?;
    if app
        .state::<AppState>()
        .new_chat_tracking
        .lock()
        .unwrap()
        .is_some()
    {
        return Err(
            "Masih ada chat baru yang ditunggu. Selesaikan atau batalkan dulu.".to_string(),
        );
    }
    let (project_name, account_name, last_url) = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        check_chat_account(&store, &account_id)?;
        let Some(project) = store.state.projects.iter().find(|p| p.id == project_id) else {
            return Err("Proyek itu sudah tidak ada.".to_string());
        };
        if project.chats.len() >= organize::MAX_CHATS_PER_PROJECT {
            return Err("Proyek itu sudah penuh.".to_string());
        }
        let account = store
            .state
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .expect("checked above");
        (
            project.name.clone(),
            account.name.clone(),
            account.last_url.clone(),
        )
    };
    // Wake/switch first (same path as opening a saved chat), so
    // the webview exists and the fail-closed visibility applies.
    switch_account(app.clone(), account_id.clone()).await?;
    let Some(webview) = app.get_webview(&account_label(&account_id)) else {
        return Err("Halaman akun belum siap. Coba lagi sebentar lagi.".to_string());
    };
    // Baseline: the new-chat page itself, home, and where the
    // account was (current webview URL + persisted last_url —
    // either may be its main chat, which must never capture).
    // The settle window in the poll adds wherever it lands.
    let mut baseline = vec![new_side_chat_url(), home_url(), HOME_URL.to_string()];
    if let Ok(url) = webview.url() {
        baseline.push(url.to_string());
    }
    if let Some(last_url) = last_url {
        baseline.push(last_url);
    }
    let id = uuid::Uuid::new_v4().to_string();
    {
        let state = app.state::<AppState>();
        *state.new_chat_tracking.lock().unwrap() = Some(NewChatTracking {
            id: id.clone(),
            project_id,
            account_id: account_id.clone(),
            title,
            project_name,
            account_name,
            expires_at: now_secs() + NEW_CHAT_TRACKING_SECS,
        });
    }
    let new_chat_page = Url::parse(&new_side_chat_url()).map_err(|e| e.to_string())?;
    if let Err(error) = open_account_page(&app, &account_id, new_chat_page) {
        // Nothing to track if the page never opens: clear the
        // slot so the banner cannot claim a dead capture.
        let state = app.state::<AppState>();
        *state.new_chat_tracking.lock().unwrap() = None;
        emit_state(&app);
        return Err(error);
    }
    tauri::async_runtime::spawn(poll_new_side_chat(app.clone(), id, baseline));
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Cancel the in-flight capture. The account page stays where it
/// is; nothing is filed. No event: the shell that asked to
/// cancel shows its own confirmation.
#[tauri::command]
async fn cancel_new_side_chat(app: AppHandle) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        *state.new_chat_tracking.lock().unwrap() = None;
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Undo restore: the shell sends back the organize state from
/// before a delete/move. Validated strictly (like a backup), then
/// references repaired; account membership only for accounts that
/// still exist.
#[tauri::command]
async fn restore_organize(
    app: AppHandle,
    folders: Vec<organize::AccountFolder>,
    projects: Vec<organize::Project>,
    account_folders: Vec<(String, Option<String>)>,
) -> Result<Snapshot, String> {
    organize::validate_strict(&folders, &projects)?;
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        store.state.folders = folders;
        store.state.projects = projects;
        for (account_id, folder_id) in &account_folders {
            if let Some(account) = store
                .state
                .accounts
                .iter_mut()
                .find(|a| &a.id == account_id)
            {
                account.folder_id = folder_id.clone();
            }
        }
        store.state.sanitize_organize();
        store.save_state()?;
    }
    organize_save(&app)
}

/// Hide account webviews while a shell modal is open (they are native
/// views layered above the shell and would cover the modal), restore the
/// active account when it closes.
#[tauri::command]
async fn set_modal_open(app: AppHandle, open: bool) -> Result<(), String> {
    let was_open = {
        let state = app.state::<AppState>();
        let mut modal_open = state.modal_open.lock().unwrap();
        std::mem::replace(&mut *modal_open, open)
    };
    if open && !was_open {
        // A dialog that a page triggered (microphone) opens while the
        // hidden page still holds the keyboard: Tab and Escape would
        // go nowhere.
        if let Some(shell) = app.get_webview("shell") {
            let _ = shell.set_focus();
        }
    }
    if open {
        // An already-open auth popup is a separate window and
        // would stay visible/interactive over the modal.
        close_auth_popups(&app);
    }
    // show_active respects both modal state and route phase.
    show_active_account_webview(&app);
    Ok(())
}

const MAX_CONF_BYTES: usize = 256 * 1024;

/// Read a user-picked text file with a hard cap enforced while
/// reading, not just by a metadata check beforehand: metadata
/// can race a swap/symlink, and a huge file must never be loaded
/// whole just to be rejected for size afterwards. `Ok(None)`
/// means the file is over the cap.
fn read_text_capped(path: &str, max_bytes: usize) -> std::io::Result<Option<String>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let mut text = String::new();
    file.take(max_bytes as u64 + 1).read_to_string(&mut text)?;
    if text.len() > max_bytes {
        return Ok(None);
    }
    Ok(Some(text))
}

fn config_hash(text: &str) -> String {
    // FNV-1a over the normalized text: duplicate detection only.
    // The config contains a high-entropy private key, so the hash
    // reveals nothing usable.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.replace("\r\n", "\n").trim().bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn import_profile_inner(
    app: &AppHandle,
    provider: String,
    name: String,
    text: String,
    target_profile_id: Option<String>,
) -> Result<Snapshot, String> {
    if text.len() > MAX_CONF_BYTES {
        return Err(
            "Berkas ini terlalu besar untuk profil WireGuard. Pilih berkas .conf dari penyedia VPN-mu."
                .to_string(),
        );
    }
    let parsed = wgconf::parse_wireguard_conf(&text).map_err(|e| e.0)?;
    let summary = wgconf::summarize(&parsed);
    let hash = config_hash(&text);
    // Decide what this import lands on:
    // - explicit Re-import target: overwrite that profile in place,
    //   keeping its id (and name unless the user typed a new one);
    // - same config as a profile that needs re-import: heal that
    //   profile instead of refusing as a duplicate;
    // - same config as a healthy profile: refuse as a duplicate;
    // - otherwise: a brand-new profile.
    let heal_target = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        if let Some(target) = &target_profile_id {
            if !store.state.profiles.iter().any(|p| &p.id == target) {
                return Err("Profil itu sudah tidak ada.".to_string());
            }
        }
        match store
            .state
            .profiles
            .iter()
            .find(|p| p.config_hash.as_deref() == Some(hash.as_str()))
        {
            Some(existing)
                if Some(existing.id.as_str()) != target_profile_id.as_deref()
                    && !store.profile_needs_reimport(&existing.id) =>
            {
                return Err(format!(
                    "Berkas ini sudah pernah diimpor sebagai \u{201c}{}\u{201d}. Pilih saja profil itu di daftar.",
                    existing.name
                ));
            }
            Some(existing)
                if target_profile_id.is_none()
                    || target_profile_id.as_deref() == Some(existing.id.as_str()) =>
            {
                Some(existing.id.clone())
            }
            Some(existing) => {
                // Same config already belongs to another profile
                // that needs re-import; landing it on the explicit
                // target would duplicate the config across profiles.
                return Err(format!(
                    "Berkas ini milik profil \u{201c}{}\u{201d}. Impor ulang lewat profil itu.",
                    existing.name
                ));
            }
            None => target_profile_id.clone(),
        }
    };
    let profile_id = heal_target.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let (route_is_vpn, isolation_changed, persisted) = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let before = current_effective(&store);
        // A vault failure before any in-memory change is a clean
        // error; a save failure after the selection change is
        // not — the reconnect below must still run so the old
        // tunnel does not keep carrying traffic under the new
        // selection, and only then is the error reported.
        store.vault_put(&profile_id, &text)?;
        if let Some(existing) = store.state.profiles.iter_mut().find(|p| p.id == profile_id) {
            existing.provider = wgconf::sanitize_name(&provider, "WireGuard");
            existing.endpoint_host = summary.endpoint_host.clone();
            existing.endpoint_port = summary.endpoint_port;
            existing.config_hash = Some(hash);
            if !name.trim().is_empty() {
                existing.name = wgconf::sanitize_name(&name, "Profil VPN");
            }
        } else {
            store.state.profiles.push(VpnProfileMeta {
                id: profile_id.clone(),
                name: wgconf::sanitize_name(&name, "Profil VPN"),
                provider: wgconf::sanitize_name(&provider, "WireGuard"),
                endpoint_host: summary.endpoint_host.clone(),
                endpoint_port: summary.endpoint_port,
                config_hash: Some(hash),
            });
        }
        store.state.selected_profile_id = Some(profile_id);
        let persisted = store.save_state();
        (
            matches!(store.state.route, RoutePref::Vpn),
            effective_values_changed(&before, &current_effective(&store)),
            persisted,
        )
    };
    if route_is_vpn {
        // The imported profile is now selected; reconnect through it
        // instead of silently staying on the previous tunnel.
        // Block before emitting/toasting, so no snapshot shows the
        // imported profile as Connected on the old exit.
        request_route(app.clone(), RoutePref::Vpn);
    } else {
        // Selected profile changed: isolation follows it immediately,
        // VPN off included.
        refresh_isolation(app, isolation_changed);
    }
    record_activity(app, "profile-import", None, "wireguard");
    if !summary.full_tunnel {
        toast(
            app,
            "Catatan: profil VPN ini tidak mengalihkan semua lalu lintas (AllowedIPs bukan 0.0.0.0/0).",
        );
    }
    emit_state(app);
    persisted?;
    Ok(snapshot(app))
}

#[tauri::command]
async fn import_profile(
    app: AppHandle,
    provider: String,
    name: String,
    path: String,
    profile_id: Option<String>,
) -> Result<Snapshot, String> {
    let text = read_text_capped(&path, MAX_CONF_BYTES)
        .map_err(|e| format!("Berkas itu tidak bisa dibaca: {e}"))?
        .ok_or_else(|| {
            "Berkas ini terlalu besar untuk profil WireGuard. Pilih berkas .conf dari penyedia VPN-mu."
                .to_string()
        })?;
    // Provider files are named after their place ("sg-sin-01.conf"),
    // which also decides the timezone the pages present.
    let name = match std::path::Path::new(&path).file_stem() {
        Some(stem) if name.trim().is_empty() && profile_id.is_none() => {
            stem.to_string_lossy().into_owned()
        }
        _ => name,
    };
    import_profile_inner(&app, provider, name, text, profile_id)
}

/// Paste fallback for when the native file picker misbehaves. Same strict
/// parser and encrypted storage; the text is never logged.
#[tauri::command]
async fn import_profile_text(
    app: AppHandle,
    provider: String,
    name: String,
    text: String,
    profile_id: Option<String>,
) -> Result<Snapshot, String> {
    if text.trim().is_empty() {
        return Err("Tempel dulu seluruh isi berkas .conf.".to_string());
    }
    import_profile_inner(&app, provider, name, text, profile_id)
}

#[tauri::command]
async fn select_profile(app: AppHandle, profile_id: String) -> Result<Snapshot, String> {
    let (route_is_vpn, isolation_changed, persisted) = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        if !store.state.profiles.iter().any(|p| p.id == profile_id) {
            return Err("Profil itu sudah tidak ada.".to_string());
        }
        let before = current_effective(&store);
        store.state.selected_profile_id = Some(profile_id);
        // A persist failure must not strand the old tunnel
        // running under the new selection: the reconnect below
        // still happens (and re-persists), then the error is
        // reported.
        let persisted = store.save_state();
        (
            matches!(store.state.route, RoutePref::Vpn),
            effective_values_changed(&before, &current_effective(&store)),
            persisted,
        )
    };
    if route_is_vpn {
        // Switching profile while connected must reconnect through
        // the new profile (fail-closed), never silently stay on the
        // old tunnel. Block first, before emitting a snapshot that
        // shows the new profile as Connected or pushing its
        // isolation values onto pages still exiting via the old
        // profile. The frontend used to be responsible for this;
        // the backend owns it now so no caller can forget.
        request_route(app.clone(), RoutePref::Vpn);
        refresh_isolation(&app, false);
    } else {
        refresh_isolation(&app, isolation_changed);
    }
    emit_state(&app);
    persisted?;
    Ok(snapshot(&app))
}

#[tauri::command]
async fn rename_profile(
    app: AppHandle,
    profile_id: String,
    name: String,
) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let mut store = state.store.lock().unwrap();
    let before = current_effective(&store);
    let Some(profile) = store.state.profiles.iter_mut().find(|p| p.id == profile_id) else {
        return Err("Profil itu sudah tidak ada.".to_string());
    };
    profile.name = wgconf::sanitize_name(&name, "Profil VPN");
    store.save_state()?;
    let changed = effective_values_changed(&before, &current_effective(&store));
    drop(store);
    emit_state(&app);
    // The profile name drives Auto timezone detection; reload only
    // when detection actually landed somewhere else.
    refresh_isolation(&app, changed);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn delete_profile(app: AppHandle, profile_id: String) -> Result<Snapshot, String> {
    let (reapply_vpn, isolation_changed, persisted) = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        if !store.state.profiles.iter().any(|p| p.id == profile_id) {
            return Err("Profil itu sudah tidak ada.".to_string());
        }
        let before = current_effective(&store);
        let was_selected = store.state.selected_profile_id.as_deref() == Some(profile_id.as_str());
        let route_is_vpn = matches!(store.state.route, RoutePref::Vpn);
        store.state.profiles.retain(|p| p.id != profile_id);
        // Last profile gone: a remembered VPN route has nothing
        // left to restore through.
        store.state.forget_deleted_vpn_profiles();
        if was_selected {
            store.state.selected_profile_id = store.state.profiles.first().map(|p| p.id.clone());
        }
        // Vault/persist failure after the in-memory delete must
        // not leave a tunnel running on the deleted profile:
        // reapply below regardless, then report the error.
        let persisted = store
            .vault_remove(&profile_id)
            .and_then(|()| store.save_state());
        (
            was_selected && route_is_vpn,
            effective_values_changed(&before, &current_effective(&store)),
            persisted,
        )
    };
    if reapply_vpn {
        // Never keep a tunnel running on a deleted profile.
        // Block before emitting, so no snapshot shows the
        // fallback profile as Connected on the deleted tunnel.
        request_route(app.clone(), RoutePref::Vpn);
    } else {
        // Selection may have fallen back to another profile (or none
        // -> neutral UTC): pages must follow at once, but only
        // reload when the presented values actually changed.
        refresh_isolation(&app, isolation_changed);
    }
    emit_state(&app);
    persisted?;
    Ok(snapshot(&app))
}

#[tauri::command]
async fn set_manual_password(app: AppHandle, password: String) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let mut store = state.store.lock().unwrap();
    if password.is_empty() {
        store.vault_remove(MANUAL_PASSWORD_KEY)?;
    } else {
        store.vault_put(MANUAL_PASSWORD_KEY, &password)?;
    }
    drop(store);
    Ok(snapshot(&app))
}

// ------------------------------------------------- alternative routes
// (optional VLESS/VMess + SSH; WireGuard stays the default route)

// ------------------------------------------------- account e-mail /
// layout / profile-data cleanup

/// Set, pause, or delete an account's sign-in e-mail. Only the
/// e-mail field is ever autofilled; no Muse password is stored.
#[tauri::command]
async fn set_account_email(
    app: AppHandle,
    account_id: String,
    email: Option<String>,
    autofill: bool,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let lang = ui_lang(&store);
        let cleaned = email
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty());
        if let Some(email) = &cleaned {
            if !autofill::valid_email(email) {
                return Err(if lang == "id" {
                    "Alamat email itu sepertinya belum benar. Cek lagi, contoh: nama@example.com."
                        .to_string()
                } else {
                    "That e-mail address does not look right. Check it, e.g. name@example.com."
                        .to_string()
                });
            }
        }
        let Some(account) = store.state.accounts.iter_mut().find(|a| a.id == account_id) else {
            return Err("Akun itu sudah tidak ada.".to_string());
        };
        account.email = cleaned;
        account.email_autofill = autofill;
        store.save_state()?;
    }
    refresh_autofill(&app);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Delete one account's isolated browser profile data (cookies,
/// storage, cache) while keeping the account itself. The account
/// will need to sign in again. Confirmation is the caller's job and
/// must say exactly that.
#[tauri::command]
async fn clear_account_data(app: AppHandle, account_id: String) -> Result<Snapshot, String> {
    let account = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store
            .state
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned()
            .ok_or_else(|| "Akun itu sudah tidak ada.".to_string())?
    };
    if let Some(webview) = app.get_webview(&account_label(&account_id)) {
        let _ = webview.close();
    }
    close_auth_popups(&app);
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let _ = app.remove_profile(profile_bytes(&account)).await;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let dir = {
            let state = app.state::<AppState>();
            let store = state.store.lock().unwrap();
            store.account_data_dir(&account_id)
        };
        let _ = std::fs::remove_dir_all(dir);
    }
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        if let Some(stored) = store.state.accounts.iter_mut().find(|a| a.id == account_id) {
            stored.last_url = None;
        }
        store.save_state()?;
    }
    // Pending cards belonged to the wiped page; the remembered cards
    // itself is an app setting and stays.
    forget_auto_approve(&app, &account_id);
    // Recreate the permanent webview with a clean profile. It stays
    // hidden while the route is blocked or a modal is open.
    create_account_webview(&app, &account)?;
    show_active_account_webview(&app);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Remember "Skip this version" for the update card. The next newer
/// release is offered again; a manual check always shows its result.
#[tauri::command]
async fn skip_update_version(app: AppHandle, version: String) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        store.state.skipped_update_version = update::parse_version(&version)
            .map(|_| version.trim().trim_start_matches('v').to_string());
        store.save_state()?;
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Frontend-reported startup/panel failure: persist it to
/// startup-error.txt so the user has a file to attach to a report.
#[tauri::command]
async fn report_startup_error(app: AppHandle, stage: String, error: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let store = state.store.lock().unwrap();
    let stage: String = stage.chars().take(80).collect();
    let error: String = error.chars().take(500).collect();
    diag::write_startup_error(store.data_dir(), env!("CARGO_PKG_VERSION"), &stage, &error);
    Ok(())
}

// ------------------------------------------------- download folder /
// notifications

#[tauri::command]
async fn pick_download_dir(app: AppHandle) -> Result<Option<String>, String> {
    let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
    let mut builder = app.dialog().file().set_title("Pilih folder unduhan");
    if let Some(window) = app.get_window("main") {
        builder = builder.set_parent(&window);
    }
    builder.pick_folder(move |folder| {
        let path = folder
            .and_then(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().to_string());
        let _ = tx.send(path);
    });
    tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(None))
        .await
        .map_err(|e| format!("Jendela pilih folder gagal dibuka: {e}"))
}

#[tauri::command]
async fn set_download_dir(app: AppHandle, path: Option<String>) -> Result<Snapshot, String> {
    // Validate now, not at download time: an unusable folder used
    // to be accepted, shown in settings, then silently bypassed.
    if let Some(path) = path.as_deref().filter(|p| !p.trim().is_empty()) {
        let dir = std::path::Path::new(path);
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Folder itu tidak bisa dipakai untuk unduhan: {e}"))?;
        if !dir.is_dir() {
            return Err("Itu bukan folder.".to_string());
        }
    }
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        store.state.download_dir = path.filter(|p| !p.trim().is_empty());
        store.save_state()?;
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn set_notification_settings(
    app: AppHandle,
    enabled: bool,
    sound: bool,
) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        store.state.notifications_enabled = enabled;
        store.state.notification_sound = sound;
        store.save_state()?;
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Frontend-originated notification. Title/body are capped here
/// regardless of what the frontend built.
#[tauri::command]
async fn send_notification(app: AppHandle, title: String, body: String) -> Result<(), String> {
    let title: String = title.chars().take(80).collect();
    let body: String = body.chars().take(200).collect();
    notify(&app, &title, &body);
    Ok(())
}

#[tauri::command]
async fn set_theme(app: AppHandle, theme: String) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let mut store = state.store.lock().unwrap();
    store.state.theme = match theme.as_str() {
        "light" | "dark" => theme,
        _ => "auto".to_string(),
    };
    store.save_state()?;
    drop(store);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Clamp account-webview bounds inside the window and below/right of
/// the shell chrome. The frontend reports the placeholder rect in CSS
/// pixels; if the shell viewport ever disagrees with the visible
/// window (DPI change, maximize/restore race), an unclamped rect
/// makes the native account view cover the toolbar — nav buttons
/// look dead because clicks land on the page — or extend past the
/// window edge, clipping the Muse composer. Clamping in Rust makes
/// both impossible regardless of what the frontend measured.
fn clamp_bounds(x: f64, y: f64, width: f64, height: f64, inner_w: f64, inner_h: f64) -> Bounds {
    // Non-finite input (a frontend measuring bug) must not poison
    // the stored bounds with NaN for every later show/create.
    let finite = |value: f64, fallback: f64| {
        if value.is_finite() {
            value
        } else {
            fallback
        }
    };
    let (x, y, width, height) = (
        finite(x, SIDEBAR_WIDTH),
        finite(y, TOPBAR_HEIGHT),
        finite(width, 960.0),
        finite(height, 752.0),
    );
    let inner_w = finite(inner_w, 1280.0);
    let inner_h = finite(inner_h, 800.0);
    // x may legitimately be the rail width alone: a collapsed
    // column (wide) or a closed drawer (narrow) leaves only the
    // icon rail beside the page. The header (y) stays protected,
    // plus the window edges.
    let x = x.clamp(0.0, (inner_w - 50.0).max(0.0));
    let y = y.clamp(TOPBAR_HEIGHT, (inner_h - 50.0).max(TOPBAR_HEIGHT));
    Bounds {
        x,
        y,
        width: width.clamp(50.0, (inner_w - x).max(50.0)),
        height: height.clamp(50.0, (inner_h - y).max(50.0)),
    }
}

#[tauri::command]
async fn set_ui_language(app: AppHandle, language: String) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let mut store = state.store.lock().unwrap();
    let lang = match language.as_str() {
        "id" => "id",
        _ => "en",
    };
    store.state.ui_language = Some(lang.to_string());
    store.save_state()?;
    drop(store);
    // Tray menu + tooltip follow the UI language live, not only
    // at the next restart (emit_state re-labels the tooltip).
    refresh_tray_menu(&app, lang);
    emit_state(&app);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn set_sidebar_open(app: AppHandle, open: bool) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let mut store = state.store.lock().unwrap();
    store.state.sidebar_open = open;
    store.save_state()?;
    drop(store);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Pin/unpin one account (pinned accounts sort first in the
/// shell; stored order is untouched).
#[tauri::command]
async fn set_account_pinned(
    app: AppHandle,
    account_id: String,
    pinned: bool,
) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let mut store = state.store.lock().unwrap();
    store.state.set_account_pinned(&account_id, pinned)?;
    store.save_state()?;
    drop(store);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Turn auto-approve on/off for one account. Default off.
/// First enable requires `acknowledge_warning` (the shell shows
/// the honest warning first); the backend refuses without it, so
/// no other path can switch clicking on silently.
#[tauri::command]
async fn set_auto_approve(
    app: AppHandle,
    account_id: String,
    enabled: bool,
    acknowledge_warning: bool,
) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(account) = store.state.accounts.iter_mut().find(|a| a.id == account_id) else {
            return Err("Akun itu sudah tidak ada.".to_string());
        };
        if enabled && !account.auto_approve.warned && !acknowledge_warning {
            return Err("auto-approve-warning-required".to_string());
        }
        if acknowledge_warning {
            account.auto_approve.warned = true;
        }
        account.auto_approve.enabled = enabled;
        store.save_state()?;
    }
    if !enabled {
        forget_auto_approve(&app, &account_id);
    }
    refresh_auto_approve(&app, &account_id);
    if enabled {
        reevaluate_pending_auto_approve(&app, &account_id);
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Allow one waiting card the user just read, and remember it: the
/// same request in this account no longer asks. `text` is the card text as it was shown: a card that
/// changed since is refused, and the page checks it once more before
/// the click. Returns only after the page confirmed the click.
#[tauri::command]
async fn allow_card(
    app: AppHandle,
    account_id: String,
    fingerprint: String,
    text: String,
) -> Result<Snapshot, String> {
    const MISSED: &str =
        "Kartunya sudah berubah atau hilang, jadi tidak ditekan. Periksa di halaman Muse.";
    if !auto_approve_gates_open(&app, &account_id) {
        return Err("Akun ini sedang tidur, terkunci, atau belum tersambung.".to_string());
    }
    let (sender, outcome) = tokio::sync::oneshot::channel();
    let card = {
        let state = app.state::<AppState>();
        let mut pending = state.auto_approve_pending.lock().unwrap();
        let Some(index) = pending
            .iter()
            .position(|p| p.account_id == account_id && p.fingerprint == fingerprint)
        else {
            return Err(MISSED.to_string());
        };
        if !pending[index].can_allow {
            return Err("Kartu ini hanya bisa diputuskan di halaman Muse.".to_string());
        }
        if !autoapprove::may_allow(&pending[index], &text) {
            return Err(MISSED.to_string());
        }
        let card = pending.remove(index);
        state.auto_approve_approved.lock().unwrap().insert(
            (account_id, fingerprint),
            ApprovedClick {
                card: card.clone(),
                matched_by: autoapprove::MatchedBy::You,
                outcome: Some(sender),
                expires: std::time::Instant::now() + std::time::Duration::from_secs(30),
            },
        );
        card
    };
    eval_auto_approve_click(&app, &card);
    emit_state(&app);
    match tokio::time::timeout(std::time::Duration::from_secs(8), outcome).await {
        Ok(Ok(true)) => Ok(snapshot(&app)),
        Ok(_) => Err(MISSED.to_string()),
        Err(_) => Err("Halaman Muse belum menjawab. Periksa kartunya di halaman itu.".to_string()),
    }
}

/// Forget one remembered card: that request asks again.
#[tauri::command]
async fn forget_allowed_card(
    app: AppHandle,
    account_id: String,
    id: String,
) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let Some(account) = store.state.accounts.iter_mut().find(|a| a.id == account_id) else {
            return Err("Akun itu sudah tidak ada.".to_string());
        };
        account.auto_approve.allowed.retain(|a| a.id != id);
        store.save_state()?;
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Clear one account's auto-approve click log.
#[tauri::command]
async fn clear_auto_approve_log(app: AppHandle, account_id: String) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        store
            .state
            .auto_approve_log
            .retain(|entry| entry.account_id != account_id);
        store.save_state()?;
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn complete_onboarding(app: AppHandle, tour_done: bool) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let mut store = state.store.lock().unwrap();
    store.state.onboarded = Some(true);
    store.state.tour_done = tour_done;
    store.save_state()?;
    drop(store);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Record that the "What's new" tour for `version` was dismissed
/// (Skip or Done), so it never shows again for that version. Only
/// plain dotted versions are accepted; anything else is ignored
/// rather than stored.
#[tauri::command]
async fn mark_whats_new_seen(app: AppHandle, version: String) -> Result<Snapshot, String> {
    let valid = !version.is_empty()
        && version.len() <= 16
        && version
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    if valid {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        store.state.whats_new_seen_version = Some(version);
        store.save_state()?;
        drop(store);
        emit_state(&app);
    }
    Ok(snapshot(&app))
}

#[tauri::command]
async fn set_view_bounds(
    app: AppHandle,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let (inner_w, inner_h) = webview_room(&app)
        .or_else(|| {
            let w = app.get_window("main")?;
            let size = w.inner_size().ok()?;
            let scale = w.scale_factor().unwrap_or(1.0);
            Some((size.width as f64 / scale, size.height as f64 / scale))
        })
        .unwrap_or((1280.0, 800.0));
    let bounds = clamp_bounds(x, y, width, height, inner_w, inner_h);
    {
        let state = app.state::<AppState>();
        *state.bounds.lock().unwrap() = bounds;
    }
    let active_id = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store.state.active_account_id.clone()
    };
    if let Some(active_id) = active_id {
        if let Some(webview) = app.get_webview(&account_label(&active_id)) {
            let _ = webview.set_position(LogicalPosition::new(bounds.x, bounds.y));
            let _ = webview.set_size(LogicalSize::new(bounds.width, bounds.height));
        }
    }
    Ok(())
}

/// Try again on a page that failed or crashed. Works for any awake
/// account, not only the open one. The route stays in charge: while
/// it is blocked the page simply fails again.
#[tauri::command]
async fn retry_account_page(app: AppHandle, account_id: String) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let account = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store
            .state
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .cloned()
            .ok_or_else(|| "Akun itu sudah tidak ada.".to_string())?
    };
    if account.sleeping {
        return Err("Akun ini sedang tidur. Bangunkan dulu.".to_string());
    }
    if app.get_webview(&account_label(&account.id)).is_some() {
        open_account_page(&app, &account.id, account_start_url(&account))?;
    } else {
        create_account_webview(&app, &account)?;
        emit_state(&app);
    }
    Ok(snapshot(&app))
}

#[tauri::command]
async fn nav_action(app: AppHandle, action: String) -> Result<(), String> {
    let (active_account, traffic_allowed) = {
        let state = app.state::<AppState>();
        let traffic_allowed =
            state.machine.lock().unwrap().traffic_allowed() && !*state.locked.lock().unwrap();
        let store = state.store.lock().unwrap();
        let active = store
            .state
            .active_account_id
            .as_ref()
            .and_then(|id| store.state.accounts.iter().find(|a| &a.id == id).cloned());
        (active, traffic_allowed)
    };
    let Some(account) = active_account else {
        return Err("Belum ada akun yang dipilih.".to_string());
    };
    if account.sleeping {
        return Err("Akun ini sedang tidur. Bangunkan dulu.".to_string());
    }
    if !traffic_allowed {
        return Err(
            "Halaman akun ditahan sampai koneksi terbukti aman. Coba lagi atau matikan VPN."
                .to_string(),
        );
    }
    // Retry creation if the permanent webview is missing, and surface
    // the real error instead of silently doing nothing.
    create_account_webview(&app, &account)?;
    show_active_account_webview(&app);
    let webview = app
        .get_webview(&account_label(&account.id))
        .ok_or_else(|| "Halaman akun belum siap. Coba lagi sebentar lagi.".to_string())?;
    match action.as_str() {
        "back" => {
            webview
                .eval("history.back()")
                .map_err(|e| format!("Tidak bisa kembali: {e}"))?;
        }
        "forward" => {
            webview
                .eval("history.forward()")
                .map_err(|e| format!("Tidak bisa maju: {e}"))?;
        }
        "reload" => {
            // From inside the page, because a native reload does
            // nothing on a page that never loaded (see
            // isolation::reload_script). If the eval cannot be sent,
            // open the address directly: a reload click must never
            // silently do nothing (field report, Windows v0.1.3).
            // The toast makes the action visible even when the SPA
            // restores the same-looking page.
            let start_url = account_start_url(&account);
            let broken = app
                .state::<AppState>()
                .pages
                .lock()
                .unwrap()
                .is_broken(&account.id);
            if broken {
                open_account_page(&app, &account.id, start_url)?;
            } else if webview.eval(isolation::reload_script(&start_url)).is_err() {
                webview
                    .navigate(start_url)
                    .map_err(|e| format!("Halaman akun tidak bisa dimuat ulang: {e}"))?;
            }
            toast(&app, "Memuat ulang halaman akun…");
        }
        "home" => {
            webview
                .navigate(Url::parse(&home_url()).unwrap())
                .map_err(|e| format!("muse.ai tidak bisa dibuka: {e}"))?;
        }
        _ => {}
    }
    Ok(())
}

#[tauri::command]
async fn find_in_page(app: AppHandle, query: String) -> Result<(), String> {
    let active = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store.state.active_account_id.clone()
    }
    .ok_or("Belum ada akun yang dipilih.")?;
    let webview = app
        .get_webview(&account_label(&active))
        .ok_or("Account view not ready.")?;
    webview
        .eval(extras::find_script(&query))
        .map_err(|e| format!("Find failed: {e}"))
}

#[tauri::command]
async fn ping_profile(app: AppHandle, profile_id: String) -> Result<u128, String> {
    let profile = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store
            .state
            .profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
    }
    .ok_or("Profil itu sudah tidak ada.")?;
    extras::ping_endpoint(&profile.endpoint_host, profile.endpoint_port)
}

#[tauri::command]
async fn set_isolation(
    app: AppHandle,
    settings: isolation::IsolationSettings,
) -> Result<Snapshot, String> {
    let changed = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let before = current_effective(&store);
        store.state.isolation = settings.sanitized();
        store.save_state()?;
        effective_values_changed(&before, &current_effective(&store))
    };
    // Apply immediately: push the new config into loaded pages and
    // reload so Intl/Date/navigator present the new values. Without a
    // visible change a reload would only lose unsent text.
    refresh_isolation(&app, changed);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Record the user's answer to a microphone/camera prompt.
/// `decision`: "once" (memory-only grant for a few minutes, so the
/// retried voice click works), "always", or "block" (both stored).
#[tauri::command]
async fn set_media_permission(
    app: AppHandle,
    account_id: String,
    host: String,
    kind: String,
    decision: String,
) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let host = media::sanitize_host(&host).ok_or("Alamat situs tidak sah.")?;
    let test_loopback = test_home_active() && matches!(host.as_str(), "127.0.0.1" | "localhost");
    if !media::valid_kind(&kind) || (!media::host_may_prompt(&host) && !test_loopback) {
        return Err("Izin itu tidak bisa diberikan untuk situs ini.".to_string());
    }
    {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        if !store.state.accounts.iter().any(|a| a.id == account_id) {
            return Err("Akun itu sudah tidak ada.".to_string());
        }
    }
    match decision.as_str() {
        "once" => {
            let state = app.state::<AppState>();
            state.media_once.lock().unwrap().insert(
                (account_id.clone(), host.clone(), kind.clone()),
                std::time::Instant::now() + std::time::Duration::from_secs(300),
            );
            // A once grant overrides a stored block for its window;
            // remove the block so the script state matches.
            let mut store = state.store.lock().unwrap();
            if media::lookup(&store.state.media_permissions, &account_id, &host, &kind)
                == Some("block")
            {
                media::remove(
                    &mut store.state.media_permissions,
                    &account_id,
                    &host,
                    &kind,
                );
                store.save_state()?;
            }
        }
        "always" | "block" => {
            let state = app.state::<AppState>();
            let mut store = state.store.lock().unwrap();
            let stored = if decision == "always" {
                "allow"
            } else {
                "block"
            };
            if !media::upsert(
                &mut store.state.media_permissions,
                &account_id,
                &host,
                &kind,
                stored,
            ) {
                return Err("Izin itu tidak bisa disimpan.".to_string());
            }
            store.save_state()?;
        }
        _ => return Err("Pilihan izin tidak dikenali.".to_string()),
    }
    // Push the new script state (granted/denied/prompt) into pages
    // without reloading: the isolation script reads it live.
    refresh_isolation(&app, false);
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Revoke a stored microphone/camera decision. The account page is
/// reloaded so a live capture track cannot outlive the revocation.
#[tauri::command]
async fn revoke_media_permission(
    app: AppHandle,
    account_id: String,
    host: String,
    kind: String,
) -> Result<Snapshot, String> {
    // Revoking is the safe direction, so it stays available
    // while locked; normalize the host so the once-grant key
    // matches however the caller spelled it.
    let host = media::sanitize_host(&host).unwrap_or(host);
    {
        let state = app.state::<AppState>();
        state
            .media_once
            .lock()
            .unwrap()
            .remove(&(account_id.clone(), host.clone(), kind.clone()));
        let mut store = state.store.lock().unwrap();
        media::remove(
            &mut store.state.media_permissions,
            &account_id,
            &host,
            &kind,
        );
        store.save_state()?;
    }
    refresh_isolation(&app, false);
    if let Some(webview) = app.get_webview(&account_label(&account_id)) {
        let _ = webview.reload();
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn set_zoom(app: AppHandle, zoom: f64) -> Result<Snapshot, String> {
    // NaN survives clamp() and serializes as null, poisoning state.
    let zoom = if zoom.is_finite() {
        zoom.clamp(0.5, 1.5)
    } else {
        1.0
    };
    let accounts = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        store.state.zoom = zoom;
        store.save_state()?;
        store.state.accounts.clone()
    };
    for account in &accounts {
        if let Some(webview) = app.get_webview(&account_label(&account.id)) {
            let _ = webview.set_zoom(zoom);
        }
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

// ------------------------------------------------- app settings / lock /
// backup / update / leak test commands

fn toggle_vpn(app: &AppHandle) {
    let state = app.state::<AppState>();
    if *state.locked.lock().unwrap() {
        show_main_window(app);
        return;
    }
    // Decide inside the gate (see request_route_decided): two
    // rapid tray toggles must alternate, never both land
    // on Direct and leave the real IP exposed.
    let needs_profile = std::sync::Arc::new(std::sync::Mutex::new(false));
    let flag = needs_profile.clone();
    request_route_decided(app.clone(), move |state| {
        let store = state.store.lock().unwrap();
        let target = if matches!(store.state.route, RoutePref::Vpn) {
            Some(RoutePref::Direct)
        } else if !store.state.profiles.is_empty() {
            Some(RoutePref::Vpn)
        } else {
            *flag.lock().unwrap() = true;
            None
        };
        drop(store);
        if target.is_some() {
            *state.reconnect_attempts.lock().unwrap() = 0;
        }
        target
    });
    if *needs_profile.lock().unwrap() {
        show_main_window(app);
        toast(app, "Belum ada profil VPN. Impor berkas .conf dulu.");
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_window("main") {
        let _ = window.unminimize();
        #[cfg(not(target_os = "linux"))]
        let _ = window.show();
        // `window.show()` is GTK's show_all here: it would also show
        // every account page that is meant to stay hidden, over the
        // settings and even over the lock screen.
        #[cfg(target_os = "linux")]
        {
            let window = window.clone();
            let _ = app.run_on_main_thread(move || {
                use gtk::prelude::WidgetExt;
                if let Ok(gtk_window) = window.gtk_window() {
                    gtk_window.show();
                }
            });
        }
        let _ = window.set_focus();
    }
}

/// The user touched the app: restart the auto-lock countdown.
fn note_activity(app: &AppHandle) {
    *app.state::<AppState>().last_activity.lock().unwrap() = std::time::Instant::now();
}

/// Count real keyboard, mouse and touch input on a page as activity.
/// Page traffic does not count: Muse keeps talking to its server on
/// its own, so the app would never lock itself.
#[cfg(target_os = "linux")]
fn watch_input(app: &AppHandle, page: &impl gtk::prelude::IsA<gtk::Widget>) {
    use gtk::{gdk::EventType, prelude::WidgetExt};
    let app = app.clone();
    page.connect_event(move |_, event| {
        if matches!(
            event.event_type(),
            EventType::KeyPress
                | EventType::ButtonPress
                | EventType::MotionNotify
                | EventType::Scroll
                | EventType::TouchBegin
        ) {
            note_activity(&app);
        }
        gtk::glib::Propagation::Proceed
    });
}

fn lock_app(app: &AppHandle) {
    let state = app.state::<AppState>();
    let enabled = {
        let store = state.store.lock().unwrap();
        // Enabled without a hash (damaged/imported state) can never
        // be unlocked; do not strand the app in that state.
        store.state.lock_enabled && store.state.lock_hash.is_some()
    };
    if !enabled {
        return;
    }
    *state.locked.lock().unwrap() = true;
    // Account traffic is blocked while locked; the tunnel process
    // may stay up, but nothing flows until unlock re-verifies.
    state.forwarder.set_mode(Upstream::Blocked);
    hide_account_webviews(app);
    close_auth_popups(app);
    emit_state(app);
}

#[tauri::command]
async fn set_app_settings(
    app: AppHandle,
    close_to_tray: bool,
    auto_lock_minutes: u32,
) -> Result<Snapshot, String> {
    if !matches!(auto_lock_minutes, 0 | 1 | 5 | 15 | 30 | 60) {
        return Err("Pilihan waktu kunci otomatis tidak dikenal.".to_string());
    }
    {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        store.state.close_to_tray = close_to_tray;
        store.state.auto_lock_minutes = auto_lock_minutes;
        store.save_state()?;
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn set_lock_password(
    app: AppHandle,
    new_password: Option<String>,
    current_password: Option<String>,
) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    // The lock screen has its own way in, with a delay after wrong
    // guesses (unlock_app).
    if *state.locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let old_hash = {
        let store = state.store.lock().unwrap();
        store
            .state
            .lock_enabled
            .then(|| store.state.lock_hash.clone().unwrap_or_default())
    };
    // Argon2 is slow on purpose: not on the async threads, and not
    // while holding the store.
    let new_hash = tauri::async_runtime::spawn_blocking(move || {
        if let Some(hash) = old_hash {
            if !lock::verify_password(&current_password.unwrap_or_default(), &hash) {
                return Err("Password kunci yang sekarang salah.".to_string());
            }
        }
        new_password.as_deref().map(lock::hash_password).transpose()
    })
    .await
    .map_err(|e| e.to_string())??;
    {
        let mut store = state.store.lock().unwrap();
        store.state.lock_enabled = new_hash.is_some();
        if new_hash.is_none() {
            store.state.auto_lock_minutes = 0;
        }
        store.state.lock_hash = new_hash;
        store.save_state()?;
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn unlock_app(app: AppHandle, password: String) -> Result<Snapshot, String> {
    // One unlock attempt at a time: concurrent calls used to all
    // pass the lockout check before any of them recorded a failure,
    // defeating the escalating delay (and stacking Argon2 work).
    static UNLOCK_IN_PROGRESS: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    if UNLOCK_IN_PROGRESS
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Password sebelumnya masih diperiksa. Tunggu sebentar.".to_string());
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            UNLOCK_IN_PROGRESS.store(false, Ordering::SeqCst);
        }
    }
    let _guard = Guard;

    let state = app.state::<AppState>();
    if !*state.locked.lock().unwrap() {
        // Already unlocked (double submit): do not churn the route.
        return Ok(snapshot(&app));
    }
    if let Some(until) = *state.lockout_until.lock().unwrap() {
        if std::time::Instant::now() < until {
            let secs = until.duration_since(std::time::Instant::now()).as_secs() + 1;
            return Err(format!("Tunggu {secs} detik sebelum mencoba lagi."));
        }
    }
    let hash = {
        let store = state.store.lock().unwrap();
        store.state.lock_hash.clone().unwrap_or_default()
    };
    // Argon2 is deliberately expensive; keep it off the async
    // executor threads.
    let verified =
        tauri::async_runtime::spawn_blocking(move || lock::verify_password(&password, &hash))
            .await
            .map_err(|e| e.to_string())?;
    if !verified {
        let attempts = {
            let mut guard = state.lock_attempts.lock().unwrap();
            *guard += 1;
            *guard
        };
        let delay = lock::lockout_delay_secs(attempts);
        *state.lockout_until.lock().unwrap() =
            Some(std::time::Instant::now() + std::time::Duration::from_secs(delay));
        return Err(format!("Password salah. Coba lagi dalam {delay} detik."));
    }
    *state.lock_attempts.lock().unwrap() = 0;
    *state.lockout_until.lock().unwrap() = None;
    *state.locked.lock().unwrap() = false;
    note_activity(&app);
    let pref = {
        let store = state.store.lock().unwrap();
        store.state.route.clone()
    };
    emit_state(&app);
    if state.download_cut_by_lock.swap(false, Ordering::SeqCst) {
        toast(
            &app,
            "Unduhan terputus saat aplikasi terkunci. File yang belum lengkap sudah dihapus, coba unduh lagi.",
        );
    }
    // Re-verify the route before account traffic flows again.
    request_route(app.clone(), pref);
    Ok(snapshot(&app))
}

#[tauri::command]
async fn lock_now(app: AppHandle) -> Result<Snapshot, String> {
    lock_app(&app);
    Ok(snapshot(&app))
}

/// Delete the browser data of an account that is gone for good.
/// WebKit's network process shuts down a moment after the page is
/// closed and can write part of the folder again, so look twice more.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn remove_account_folder(app: &AppHandle, account_id: &str) {
    let dir = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store.account_data_dir(account_id)
    };
    let _ = std::fs::remove_dir_all(&dir);
    let (app, account_id) = (app.clone(), account_id.to_string());
    tauri::async_runtime::spawn(async move {
        for wait in [2, 13] {
            tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
            // A restored backup can bring the same account back.
            let state = app.state::<AppState>();
            let store = state.store.lock().unwrap();
            if store.state.accounts.iter().any(|a| a.id == account_id) {
                return;
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    });
}

/// Forgot the lock password: wipe app data. There is no recovery —
/// VPN profiles and accounts are forgotten and must be re-imported /
/// signed in again. The UI warns loudly before calling this.
#[tauri::command]
async fn reset_app_data(app: AppHandle) -> Result<Snapshot, String> {
    let old_accounts = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store.state.accounts.clone()
    };
    for account in &old_accounts {
        if let Some(webview) = app.get_webview(&account_label(&account.id)) {
            let _ = webview.close();
        }
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        {
            let _ = app.remove_profile(profile_bytes(account)).await;
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            remove_account_folder(&app, &account.id);
        }
    }
    {
        let state = app.state::<AppState>();
        if let Some(mut tunnel) = state.engine.lock().unwrap().take() {
            tunnel.stop();
        }
        let mut store = state.store.lock().unwrap();
        store.reset()?;
        store.state.ensure_account();
        store.save_state()?;
    }
    *app.state::<AppState>().locked.lock().unwrap() = false;
    app.state::<AppState>().agent_radar.lock().unwrap().clear();
    clear_auto_approve_state(&app);
    close_auth_popups(&app);
    emit_state(&app);
    // apply_route creates the fresh account webview once Direct is
    // in place; creating it here would load through the old route.
    request_route(app.clone(), RoutePref::Direct);
    Ok(snapshot(&app))
}

/// Download & install the newest release in-app: verified against
/// the release SHA256SUMS.txt before anything runs, then the
/// platform installer takes over and the app exits so it can be
/// replaced (the helper relaunches Muse Deck afterwards).
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    if !update::UPDATES_ENABLED {
        return Err(update::DISABLED_MESSAGE.to_string());
    }
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    // One install at a time: concurrent clicks used to race two
    // downloads into the same temp file and launch two installers.
    static INSTALL_IN_PROGRESS: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    if INSTALL_IN_PROGRESS
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("An update install is already in progress.".to_string());
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            INSTALL_IN_PROGRESS.store(false, Ordering::SeqCst);
        }
    }
    let _guard = Guard;
    let package = tauri::async_runtime::spawn_blocking(|| {
        update::download_verified_update(env!("CARGO_PKG_VERSION"))
    })
    .await
    .map_err(|e| e.to_string())??;
    update::launch_installer(&package)?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn check_update(app: AppHandle, manual: bool) -> Result<Option<update::UpdateInfo>, String> {
    if !update::UPDATES_ENABLED {
        return if manual {
            Err(update::DISABLED_MESSAGE.to_string())
        } else {
            Ok(None)
        };
    }
    let (enabled, skipped) = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        (
            store.state.check_updates,
            store.state.skipped_update_version.clone(),
        )
    };
    if !manual && !enabled {
        return Ok(None);
    }
    let result = tauri::async_runtime::spawn_blocking(|| {
        update::check_for_update(env!("CARGO_PKG_VERSION"))
    })
    .await
    .map_err(|e| e.to_string())?;
    match result {
        Ok(info) => {
            // "Skip this version": automatic checks stay quiet for
            // exactly that release; a manual check still shows it,
            // and any newer release is offered again.
            if let Some(info) = &info {
                if !update::should_offer(&info.latest_version, skipped.as_deref(), manual) {
                    return Ok(None);
                }
                // Log each found version once, not on every
                // startup check. Detail is the version only.
                let already_logged = {
                    let state = app.state::<AppState>();
                    let store = state.store.lock().unwrap();
                    store
                        .state
                        .activity
                        .iter()
                        .rev()
                        .find(|entry| entry.kind == "update-found")
                        .map(|entry| entry.detail == info.latest_version)
                        .unwrap_or(false)
                };
                if !already_logged {
                    record_activity(&app, "update-found", None, &info.latest_version);
                    emit_state(&app);
                }
            }
            Ok(info)
        }
        Err(e) => {
            if manual {
                Err(e)
            } else {
                Ok(None) // silent on startup
            }
        }
    }
}

#[tauri::command]
async fn open_leak_test(app: AppHandle) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    if *state.locked.lock().unwrap() {
        return Err("Buka dulu kunci Muse-All-In-One.".to_string());
    }
    let phase = state.machine.lock().unwrap().phase;
    if !matches!(phase, Phase::Off | Phase::Connected) {
        return Err(
            "VPN belum tersambung, jadi halaman uji juga ikut diblokir. Sambungkan atau matikan VPN dulu."
                .to_string(),
        );
    }
    let (route_kind, direct_ip, expected_tz, active_id) = {
        let store = state.store.lock().unwrap();
        let eff = current_effective(&store);
        (
            match store.state.route.kind_label() {
                "manual" => "manual",
                other => other,
            },
            state.direct_ip.lock().unwrap().clone().unwrap_or_default(),
            eff.timezone.unwrap_or_default(),
            store.state.active_account_id.clone(),
        )
    };
    let Some(active_id) = active_id else {
        return Err("Belum ada akun yang dipilih.".to_string());
    };
    let account = {
        let store = state.store.lock().unwrap();
        store
            .state
            .accounts
            .iter()
            .find(|a| a.id == active_id)
            .cloned()
    };
    if let Some(account) = account {
        if account.sleeping {
            // The leak test runs in the active account page; wake
            // it explicitly instead of failing on a missing webview.
            switch_account(app.clone(), account.id.clone()).await?;
        } else {
            create_account_webview(&app, &account)?;
        }
    }
    show_active_account_webview(&app);
    let url = format!(
        "http://127.0.0.1:{}/leak?route={}&directIp={}&expectedTz={}",
        state.leak_port,
        percent_encode(route_kind),
        percent_encode(&direct_ip),
        percent_encode(&expected_tz)
    );
    let webview = app
        .get_webview(&account_label(&active_id))
        .ok_or_else(|| "Halaman akun belum siap.".to_string())?;
    webview
        .navigate(Url::parse(&url).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Uji kebocoran tidak bisa dibuka: {e}"))?;
    // The isolation config lives in per-origin localStorage, and the
    // leak page is a fresh loopback origin that has never received it.
    // Push the current config into the page and reload once so the
    // values it measures are the ones muse.ai would see.
    {
        let app_thread = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1200));
            let state = app_thread.state::<AppState>();
            if *state.locked.lock().unwrap() {
                return;
            }
            let script = {
                let store = state.store.lock().unwrap();
                isolation::update_script(&current_effective_for(&store, &active_id))
            };
            if let Some(webview) = app_thread.get_webview(&account_label(&active_id)) {
                let on_leak_page = webview.url().map(|u| u.path() == "/leak").unwrap_or(false);
                if on_leak_page {
                    let _ = webview.eval(&script);
                    let _ = webview.reload();
                }
            }
        });
    }
    toast(
        &app,
        "Uji kebocoran dibuka di halaman akun ini. Tekan Kembali untuk kembali ke Muse.",
    );
    Ok(snapshot(&app))
}

#[tauri::command]
async fn export_backup(
    app: AppHandle,
    password: String,
) -> Result<Option<backup::ExportReport>, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let (payload, skipped) = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        let (entries, skipped) = store.export_vault_entries();
        let mut state_copy = store.state.clone();
        // Never export the lock hash: a backup must not become a way
        // to carry (or crack offline) the app-lock credential.
        state_copy.lock_enabled = false;
        state_copy.lock_hash = None;
        (
            backup::BackupPayload {
                state: state_copy,
                vault_entries: entries,
            },
            skipped,
        )
    };
    let text =
        tauri::async_runtime::spawn_blocking(move || backup::encrypt_backup(&payload, &password))
            .await
            .map_err(|e| e.to_string())??;
    let (tx, rx) = std::sync::mpsc::channel::<Option<std::path::PathBuf>>();
    let mut builder = app
        .dialog()
        .file()
        .set_title("Simpan cadangan Muse-All-In-One")
        .set_file_name("cadangan-muse-all-in-one.json")
        .add_filter("Cadangan Muse-All-In-One", &["json"]);
    if let Some(window) = app.get_window("main") {
        builder = builder.set_parent(&window);
    }
    builder.save_file(move |file| {
        let _ = tx.send(file.and_then(|f| f.into_path().ok()));
    });
    let path = tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(None))
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = path else {
        return Ok(None);
    };
    // Atomic: a full disk must not destroy the backup it replaces.
    store::atomic_write(&path, &text).map_err(|e| format!("Cadangan tidak bisa disimpan: {e}"))?;
    Ok(Some(backup::ExportReport {
        path: path.to_string_lossy().to_string(),
        skipped_secrets: skipped,
    }))
}

#[tauri::command]
async fn pick_backup_file(app: AppHandle) -> Result<Option<String>, String> {
    let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
    let mut builder = app
        .dialog()
        .file()
        .set_title("Pilih cadangan Muse-All-In-One")
        .add_filter("Cadangan Muse-All-In-One", &["json"]);
    if let Some(window) = app.get_window("main") {
        builder = builder.set_parent(&window);
    }
    builder.pick_file(move |file| {
        let path = file
            .and_then(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().to_string());
        let _ = tx.send(path);
    });
    tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(None))
        .await
        .map_err(|e| format!("Jendela pilih berkas gagal dibuka: {e}"))
}

/// What a backup holds and what restoring it would delete. Changes
/// nothing.
#[tauri::command]
async fn read_backup(
    app: AppHandle,
    path: String,
    password: String,
) -> Result<backup::BackupSummary, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let payload = tauri::async_runtime::spawn_blocking(move || backup::open(&path, &password))
        .await
        .map_err(|e| e.to_string())??;
    let state = app.state::<AppState>();
    let store = state.store.lock().unwrap();
    Ok(backup::summary(&payload, &store.state.accounts))
}

#[tauri::command]
async fn import_backup(app: AppHandle, path: String, password: String) -> Result<Snapshot, String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err("Muse-All-In-One sedang terkunci.".to_string());
    }
    let payload = tauri::async_runtime::spawn_blocking(move || backup::open(&path, &password))
        .await
        .map_err(|e| e.to_string())??;
    let old_accounts = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store.state.accounts.clone()
    };
    let imported_route = payload.state.route.clone();
    // A vault/persist failure after the in-memory state swap
    // must not leave the previous route carrying traffic behind
    // imported state: the reapply below still runs (and blocks
    // first), then the error is reported instead of success.
    let persisted = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        // Keep this machine's lock and download folder; the backup
        // carries neither.
        let lock_enabled = store.state.lock_enabled;
        let lock_hash = store.state.lock_hash.clone();
        let auto_lock = store.state.auto_lock_minutes;
        let download_dir = store.state.download_dir.clone();
        store.state = payload.state;
        // Same as first run / reset: never land on a zero-account app
        // with a permanent "Preparing…" placeholder.
        store.state.ensure_account();
        store.state.fill_account_colors();
        store.state.max_awake_accounts = awake::clamp(store.state.max_awake_accounts);
        store.state.lock_enabled = lock_enabled;
        store.state.lock_hash = lock_hash;
        store.state.auto_lock_minutes = auto_lock;
        store.state.download_dir = download_dir;
        store
            .replace_vault_entries(&payload.vault_entries)
            .and_then(|()| store.save_state())
    };
    app.state::<AppState>().agent_radar.lock().unwrap().clear();
    clear_auto_approve_state(&app);
    // Imported auto-approve arrives switched off (backup.rs);
    // push the flag so existing pages stop reporting at once.
    for account in &old_accounts {
        refresh_auto_approve(&app, &account.id);
    }
    // Imported accounts all arrive awake; the limit applies here too.
    // An error is reported below, after the route has been blocked.
    let limited = enforce_awake_limit(&app);
    // Close webviews of accounts that no longer exist, create the rest.
    let new_ids: Vec<String> = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store.state.accounts.iter().map(|a| a.id.clone()).collect()
    };
    for account in &old_accounts {
        if !new_ids.contains(&account.id) {
            if let Some(webview) = app.get_webview(&account_label(&account.id)) {
                let _ = webview.close();
            }
            app.state::<AppState>()
                .pages
                .lock()
                .unwrap()
                .forget(&account.id);
            // The account is gone for good, so its sign-in must not
            // stay on disk where nobody can see or delete it.
            if persisted.is_ok() {
                #[cfg(any(target_os = "windows", target_os = "macos"))]
                let _ = app.remove_profile(profile_bytes(account)).await;
                #[cfg(not(any(target_os = "windows", target_os = "macos")))]
                remove_account_folder(&app, &account.id);
            }
        }
    }
    close_auth_popups(&app);
    // Imported zoom must take effect now, not at next restart.
    {
        let (zoom, accounts) = {
            let state = app.state::<AppState>();
            let store = state.store.lock().unwrap();
            (store.state.zoom, store.state.accounts.clone())
        };
        for account in &accounts {
            if let Some(webview) = app.get_webview(&account_label(&account.id)) {
                let _ = webview.set_zoom(zoom);
            }
        }
    }
    // Route first (request_route blocks immediately and apply_route
    // creates webviews only after verification): creating account
    // webviews before this used to load them on the *previous*
    // route, e.g. direct, while the imported route was a VPN.
    // Emit only after the block, so no snapshot shows the
    // imported route as Connected on the previous exit.
    request_route(app.clone(), imported_route);
    emit_state(&app);
    persisted?;
    limited?;
    Ok(snapshot(&app))
}

#[tauri::command]
async fn pick_conf_file(app: AppHandle) -> Result<Option<String>, String> {
    // Non-blocking picker with an explicit parent window so the dialog
    // reliably comes to the front on Windows instead of opening behind
    // the account webview.
    let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
    let mut builder = app
        .dialog()
        .file()
        .set_title("Pilih berkas WireGuard (.conf)")
        .add_filter("Profil WireGuard", &["conf", "txt"]);
    if let Some(window) = app.get_window("main") {
        builder = builder.set_parent(&window);
    }
    builder.pick_file(move |file| {
        let path = file
            .and_then(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().to_string());
        let _ = tx.send(path);
    });
    tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(None))
        .await
        .map_err(|e| format!("Jendela pilih berkas gagal dibuka: {e}"))
}

#[tauri::command]
async fn open_external(url: String) -> Result<(), String> {
    let parsed = Url::parse(&url).map_err(|e| e.to_string())?;
    if parsed.scheme() != "https" {
        return Err("Only https links can be opened.".to_string());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------- setup

const MAX_AUTO_RECONNECTS: u32 = 3;

/// Opening words of the reconnect notice. `apply_route` reads them back
/// to know that an attempt belongs to an automatic reconnect.
const RECONNECTING: &str = "Menyambung lagi";

/// A confirmed route drop: block everything first (fail-closed), then
/// either auto-reconnect with backoff or land in an honest Failed
/// state once the attempt budget is spent. Pages stay hidden/blocked
/// for the whole reconnect; nothing ever falls back to the real IP.
fn handle_route_drop(app: &AppHandle, reason: &str, generation: u64) {
    let state = app.state::<AppState>();
    // Gated on the generation the monitor observed: if the user
    // already switched route (e.g. no-VPN mode on) while the
    // monitor was probing, this drop is stale and must not stop
    // the newer engine, re-block its forwarder, or strand the
    // app in Failed. The newer request owns the route now.
    enum Drop {
        ReapplyDirect(RoutePref),
        Handled,
    }
    let mut taken_engine = None;
    let outcome = state.route_gate.run_if_current(generation, || {
        notify(
            app,
            "Muse-All-In-One: VPN terputus",
            "Koneksi akun ditahan selama aplikasi menyambung lagi.",
        );
        taken_engine = state.engine.lock().unwrap().take();
        state.forwarder.set_mode(Upstream::Blocked);
        hide_account_webviews(app);
        close_auth_popups(app);
        let pref = {
            let store = state.store.lock().unwrap();
            store.state.route.clone()
        };
        if pref.is_direct() {
            // Direct preference with a Connected phase should not
            // happen (the monitor only watches Connected), but
            // re-applying Direct is the safe landing either way.
            // Done outside the gate: request_route takes it.
            return Drop::ReapplyDirect(pref);
        }
        if !schedule_auto_reconnect(app, &pref, reason) {
            set_phase(app, Event::Failed);
            set_message(
                app,
                Some(format!(
                    "{reason} Sudah dicoba {MAX_AUTO_RECONNECTS} kali dan belum tersambung. Koneksi akun tetap ditahan supaya IP aslimu tidak terlihat. Coba lagi atau matikan VPN."
                )),
            );
            emit_state(app);
        }
        Drop::Handled
    });
    if let Some(mut tunnel) = taken_engine {
        tunnel.stop();
    }
    if let Some(Drop::ReapplyDirect(pref)) = outcome {
        request_route(app.clone(), pref);
    }
}

/// Schedule the next automatic reconnect attempt with backoff.
/// Returns false when the attempt budget is spent (caller lands in
/// Failed). Used both when a live route drops and when a reconnect
/// attempt itself fails, so the budget means total attempts.
fn schedule_auto_reconnect(app: &AppHandle, pref: &RoutePref, reason: &str) -> bool {
    let state = app.state::<AppState>();
    let attempt = {
        let mut attempts = state.reconnect_attempts.lock().unwrap();
        *attempts += 1;
        *attempts
    };
    if pref.is_direct() || attempt > MAX_AUTO_RECONNECTS {
        return false;
    }
    set_phase(app, Event::BeginConnect);
    set_message(
        app,
        Some(format!(
            "{RECONNECTING} (percobaan {attempt} dari {MAX_AUTO_RECONNECTS})… {reason} Koneksi akun ditahan sampai IP baru terbukti."
        )),
    );
    emit_state(app);
    let app_clone = app.clone();
    let pref = pref.clone();
    let generation = state.route_gate.current();
    std::thread::spawn(move || {
        // Backoff: 2s, 4s, 8s. If the user picked another route in
        // the meantime, their choice wins and this attempt dies.
        // The generation check also covers switch-away-and-back to
        // the same preference, which pref+phase alone cannot see.
        std::thread::sleep(std::time::Duration::from_secs(1u64 << attempt));
        let state = app_clone.state::<AppState>();
        if *state.locked.lock().unwrap() {
            return;
        }
        // Generation + preference + phase are rechecked inside
        // the gate, atomically with the bump: a user toggle
        // landing after a bare check here used to be overridden
        // by this stale reconnect.
        request_route_decided_if(app_clone, Some(generation), move |state| {
            let current_pref = state.store.lock().unwrap().state.route.clone();
            let phase = state.machine.lock().unwrap().phase;
            (current_pref == pref && phase == Phase::Connecting).then_some(pref)
        });
    });
    true
}

fn monitor_loop(app: AppHandle) {
    std::thread::spawn(move || {
        let mut health = HealthTracker::default();
        let mut reverify = ReverifyTracker::default();
        let mut tick = 0u64;
        let mut connected_ticks = 0u64;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            tick += 1;
            // Every ~30 minutes, drop Cache Storage on awake pages
            // so a long-lived account page does not grow without
            // bound. Sessions/cookies are untouched.
            if tick.is_multiple_of(900) {
                clear_page_caches(&app);
            }
            let state = app.state::<AppState>();
            // Radar: derived stuck appears with time alone, so push
            // a snapshot at the crossing instead of waiting for an
            // unrelated event.
            if state
                .agent_radar
                .lock()
                .unwrap()
                .take_newly_stuck(now_secs())
            {
                emit_state(&app);
            }
            // Auto-lock after minutes without input (watch_input).
            {
                let (enabled, minutes) = {
                    let store = state.store.lock().unwrap();
                    (store.state.lock_enabled, store.state.auto_lock_minutes)
                };
                if enabled && minutes > 0 && !*state.locked.lock().unwrap() {
                    let idle = state.last_activity.lock().unwrap().elapsed().as_secs();
                    if idle >= u64::from(minutes) * 60 {
                        lock_app(&app);
                    }
                }
            }
            let phase = state.machine.lock().unwrap().phase;
            if phase != Phase::Connected {
                connected_ticks = 0;
                health.reset();
                reverify.reset();
            } else {
                let generation = state.route_gate.current();
                let route_changed = |state: &AppState| !state.route_gate.is_current(generation);
                connected_ticks += 1;
                // Five stable minutes earn a fresh reconnect budget.
                if connected_ticks == 150 {
                    *state.reconnect_attempts.lock().unwrap() = 0;
                }

                // Tunnel health. Process exit = proof of death.
                // A stale ICMP pong is only a suspicion (providers
                // drop/rate-limit ICMP; v0.1.4 dropped healthy
                // tunnels ~1 minute in on exactly this) and must be
                // cross-checked with a TCP exit-IP probe through the
                // tunnel before the route is dropped.
                let (has_tunnel, process_exited, pong_ready) = {
                    let mut tunnel_guard = state.engine.lock().unwrap();
                    match tunnel_guard.as_mut() {
                        Some(tunnel) => (true, tunnel.process_exited(), tunnel.pong_ready()),
                        None => (false, false, true), // manual proxy: no tunnel
                    }
                };
                if has_tunnel && process_exited {
                    let _ = health.observe_process_exited();
                    reverify.reset();
                    handle_route_drop(&app, "Mesin VPN berhenti.", generation);
                    continue;
                }
                if has_tunnel && health.observe_pong(pong_ready) == HealthAction::CrossCheck {
                    let proxy = state.forwarder.proxy_url();
                    let direct_ip = state.direct_ip.lock().unwrap().clone();
                    match ip::probe_public_ip_quick(Some(proxy.as_str())) {
                        Ok(ip)
                            if !direct_ip
                                .as_deref()
                                .is_some_and(|direct| route::same_ip(direct, &ip)) =>
                        {
                            if route_changed(&state) {
                                continue;
                            }
                            // TCP through the tunnel works; only
                            // ICMP is being dropped. Stay connected.
                            write_public_ip_if_current(&state, generation, ip);
                            emit_state(&app);
                        }
                        Ok(_) => {
                            if route_changed(&state) {
                                continue;
                            }
                            handle_route_drop(
                                &app,
                                "IP publik kembali ke koneksi aslimu, jadi VPN sudah tidak dipakai.",
                                generation,
                            );
                            continue;
                        }
                        Err(_) => {
                            if route_changed(&state) {
                                continue;
                            }
                            handle_route_drop(
                                &app,
                                "VPN tidak menjawab lagi dan tidak ada lalu lintas yang lewat.",
                                generation,
                            );
                            continue;
                        }
                    }
                }

                // Periodic exit-IP verification (~every 60 s). One
                // failed probe is never a drop: echo services
                // rate-limit and time out. A direct-IP result must
                // be confirmed by a second probe. Three failed
                // probes cross-check tunnel health first.
                if tick.is_multiple_of(30) {
                    let proxy = state.forwarder.proxy_url();
                    let direct_ip = state.direct_ip.lock().unwrap().clone();
                    let outcome = match ip::probe_public_ip_quick(Some(proxy.as_str())) {
                        Ok(ip) => {
                            if direct_ip
                                .as_deref()
                                .is_some_and(|direct| route::same_ip(direct, &ip))
                            {
                                ProbeOutcome::Direct
                            } else {
                                write_public_ip_if_current(&state, generation, ip);
                                ProbeOutcome::Changed
                            }
                        }
                        Err(_) => ProbeOutcome::Failed,
                    };
                    if route_changed(&state) {
                        continue;
                    }
                    match reverify.observe(outcome) {
                        HealthAction::Keep => {}
                        HealthAction::Drop => {
                            handle_route_drop(
                                &app,
                                "IP publik kembali ke koneksi aslimu, jadi VPN sudah tidak dipakai.",
                                generation,
                            );
                            continue;
                        }
                        HealthAction::CrossCheck => {
                            if outcome == ProbeOutcome::Direct {
                                // Confirm immediately with a second
                                // probe before believing a leak.
                                match ip::probe_public_ip_quick(Some(proxy.as_str())) {
                                    Ok(ip)
                                        if direct_ip
                                            .as_deref()
                                            .is_some_and(|direct| route::same_ip(direct, &ip)) =>
                                    {
                                        if reverify.observe(ProbeOutcome::Direct)
                                            == HealthAction::Drop
                                        {
                                            handle_route_drop(
                                                &app,
                                                "IP publik kembali ke koneksi aslimu, jadi VPN sudah tidak dipakai.",
                                                generation,
                                            );
                                            continue;
                                        }
                                    }
                                    Ok(ip) => {
                                        if route_changed(&state) {
                                            continue;
                                        }
                                        write_public_ip_if_current(&state, generation, ip);
                                        reverify.observe(ProbeOutcome::Changed);
                                    }
                                    Err(_) => {
                                        // Inconclusive: keep the
                                        // suspicion, re-check next
                                        // cycle. Traffic still routes
                                        // through the forwarder, so
                                        // nothing leaks meanwhile.
                                    }
                                }
                            } else {
                                // Repeated probe failures: drop only
                                // if the tunnel itself also looks
                                // dead; otherwise the echo services
                                // are the problem, not the route.
                                let tunnel_dead = {
                                    let mut tunnel_guard = state.engine.lock().unwrap();
                                    match tunnel_guard.as_mut() {
                                        Some(engine) => {
                                            engine.process_exited() || !engine.pong_ready()
                                        }
                                        // Manual proxy: no engine to
                                        // interrogate, and failed echo
                                        // probes alone are not proof
                                        // the proxy died (traffic fails
                                        // closed at the proxy itself).
                                        // Treating it as dead dropped
                                        // healthy manual routes whenever
                                        // echo services hiccuped 3x.
                                        None => false,
                                    }
                                };
                                if tunnel_dead {
                                    handle_route_drop(
                                        &app,
                                        "Koneksi tidak menjawab lagi (pemeriksaan IP terus gagal).",
                                        generation,
                                    );
                                    continue;
                                }
                            }
                        }
                    }
                }
            }

            // Keep the URL pill and last_url fresh for SPA navigations.
            if tick.is_multiple_of(2) && state.machine.lock().unwrap().traffic_allowed() {
                let active_id = {
                    let store = state.store.lock().unwrap();
                    store.state.active_account_id.clone()
                };
                if let Some(active_id) = active_id {
                    if let Some(webview) = app.get_webview(&account_label(&active_id)) {
                        if let Ok(url) = webview.url() {
                            if is_account_page_url(&url) {
                                let url = url.to_string();
                                let mut changed = false;
                                {
                                    let mut store = state.store.lock().unwrap();
                                    if let Some(account) =
                                        store.state.accounts.iter_mut().find(|a| a.id == active_id)
                                    {
                                        if account.last_url.as_deref() != Some(url.as_str()) {
                                            account.last_url = Some(url);
                                            changed = true;
                                        }
                                    }
                                    if changed {
                                        let _ = store.save_state();
                                    }
                                }
                                if changed {
                                    emit_state(&app);
                                }
                            }
                        }
                    }
                }
            }
        }
    });
}

/// The measured room for webviews, once GTK has laid the window out.
/// None on other platforms, where the inner size is already right.
fn webview_room(app: &AppHandle) -> Option<(f64, f64)> {
    #[cfg(target_os = "linux")]
    return *app.state::<AppState>().webview_room.lock().unwrap();
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        None
    }
}

/// Measure the webview room on every layout pass and refit when it
/// changes. Field bug: on GNOME Wayland the shell was one title bar
/// taller than the window, so the last row of the account menu
/// ("Delete") sat below the screen and could not be clicked.
#[cfg(target_os = "linux")]
fn track_webview_room(app: &AppHandle, window: &tauri::window::Window) {
    use gtk::prelude::*;
    let Ok(vbox) = window.default_vbox() else {
        return;
    };
    let app = app.clone();
    let window = window.clone();
    vbox.connect_size_allocate(move |_, allocation| {
        // GTK reports 1x1 before the first real layout.
        if allocation.width() <= 1 || allocation.height() <= 1 {
            return;
        }
        let room = Some((allocation.width() as f64, allocation.height() as f64));
        {
            let state = app.state::<AppState>();
            let mut stored = state.webview_room.lock().unwrap();
            if *stored == room {
                return;
            }
            *stored = room;
        }
        // GTK drops a resize requested during a layout pass, so the
        // refit has to run right after this one.
        let app = app.clone();
        let window = window.clone();
        gtk::glib::idle_add_local_once(move || fit_shell(&app, &window));
    });
}

/// Keep the shell webview exactly the window's client size. Do not rely
/// on auto_resize alone: if the shell viewport stays at its initial
/// 1280x800 while the window is smaller, CSS viewport units and fixed
/// overlays are computed against a taller viewport than the one
/// visible, and modal footers render below the window (field bug,
/// Windows v0.1.2). Explicitly refit on every resize/scale change.
fn fit_shell(app: &AppHandle, window: &tauri::window::Window) {
    if let Some(shell) = app.get_webview("shell") {
        let _ = shell.set_position(tauri::PhysicalPosition::new(0, 0));
        if let Some((width, height)) = webview_room(app) {
            // GTK already measures in logical pixels, no conversion.
            let _ = shell.set_size(LogicalSize::new(width, height));
        } else if let Ok(size) = window.inner_size() {
            // Physical pixels, no scale-factor arithmetic: converting
            // through LogicalSize shrank the shell below the window
            // when the reported scale factor disagreed with the
            // webview's.
            let _ = shell.set_size(size);
        }
    }
    // The account pane rect changed with the window; ask the shell to
    // re-measure and resend bounds (ResizeObserver alone can miss
    // maximize/restore and DPI transitions).
    let _ = app.emit("refit-bounds", ());
}

pub fn run() {
    tauri::Builder::default()
        // Single instance: a second launch focuses the running app
        // instead of opening a rival copy that would clobber
        // state.json/vault.json on its next save.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // Startup diagnostics: any panel/webview failure below is
            // written to startup-error.txt in the data folder and the
            // UI points at that file instead of dying silently.
            let data_dir = match app.path().app_data_dir() {
                Ok(dir) => dir,
                Err(e) => {
                    let fallback = std::env::temp_dir().join("muse-all-in-one");
                    diag::write_startup_error(
                        &fallback,
                        env!("CARGO_PKG_VERSION"),
                        "app data dir",
                        &e.to_string(),
                    );
                    return Err(Box::new(e));
                }
            };
            let diag_dir = data_dir.clone();
            let mut store = Store::load(data_dir);
            sanitize_loaded_state(&mut store.state);
            // Engine configs a crash left behind contain credentials;
            // clear them before any new route starts.
            tunnel::cleanup_stale_configs(&store.runtime_dir());
            if store.state.ensure_account() {
                let _ = store.save_state();
            }
            store.state.fill_account_colors();
            // Older data may have more running accounts than the limit.
            let _ = awake::trim(&mut store.state, &std::collections::HashSet::new());
            let initial_route = store.state.route.clone();
            let start_locked = store.state.lock_enabled && store.state.lock_hash.is_some();
            let initial_ui_lang = ui_lang(&store);
            // The forwarder starts Blocked; the restored route must be
            // verified before any account traffic flows.
            let forwarder = match Forwarder::start() {
                Ok(forwarder) => forwarder,
                Err(e) => {
                    diag::write_startup_error(
                        &diag_dir,
                        env!("CARGO_PKG_VERSION"),
                        "route forwarder",
                        &e,
                    );
                    return Err(e.into());
                }
            };
            // Leak-test exit-IP probes go through this forwarder, the
            // exact upstream account traffic uses.
            let leak_port = leak::start_server(forwarder.proxy_url()).unwrap_or(0);
            // WebKitGTK sends the loopback leak page through the
            // forwarder (no loopback proxy bypass); let exactly
            // that port dial locally once a route is allowed.
            // Blocked mode still refuses it (forwarder module docs).
            forwarder.allow_loopback_port(leak_port);
            let mut machine = RouteMachine::default();
            machine.apply(Event::BeginConnect);
            #[cfg(target_os = "windows")]
            let browser_args = {
                let selected = store
                    .state
                    .selected_profile_id
                    .as_ref()
                    .and_then(|id| store.state.profiles.iter().find(|p| &p.id == id));
                let eff =
                    isolation::effective(&store.state.isolation, &store.state.route, selected);
                windows_browser_args(&forwarder.proxy_url(), eff.language.as_deref())
            };
            #[cfg(target_os = "linux")]
            {
                page_privacy::set_language(current_effective(&store).language);
                page_privacy::install();
            }
            app.manage(AppState {
                store: Mutex::new(store),
                machine: Mutex::new(machine),
                engine: Mutex::new(None),
                bounds: Mutex::new(Bounds::default()),
                public_ip: Mutex::new(None),
                direct_ip: Mutex::new(None),
                message: Mutex::new(None),
                route_lock: Arc::new(Mutex::new(())),
                route_gate: route::RouteGate::new(),
                forwarder: forwarder.clone(),
                modal_open: Mutex::new(false),
                #[cfg(target_os = "linux")]
                webview_room: Mutex::new(None),
                reconnect_attempts: Mutex::new(0),
                leak_port,
                locked: Mutex::new(start_locked),
                lock_attempts: Mutex::new(0),
                lockout_until: Mutex::new(None),
                download_cut_by_lock: std::sync::atomic::AtomicBool::new(false),
                last_activity: Mutex::new(std::time::Instant::now()),
                media_once: Mutex::new(std::collections::HashMap::new()),
                media_prompted: Mutex::new(std::collections::HashMap::new()),
                agent_radar: Mutex::new(radar::Tracker::default()),
                pages: Mutex::new(pages::Tracker::default()),
                auto_approve_pending: Mutex::new(Vec::new()),
                auto_approve_clicked: Mutex::new(std::collections::HashSet::new()),
                auto_approve_approved: Mutex::new(std::collections::HashMap::new()),
                last_applied_route_kind: Mutex::new(None),
                new_chat_tracking: Mutex::new(None),
                #[cfg(target_os = "windows")]
                browser_args: browser_args.clone(),
            });

            let window = match WindowBuilder::new(app, "main")
                .title("Muse-All-In-One")
                .inner_size(1280.0, 800.0)
                .min_inner_size(900.0, 600.0)
                .build()
            {
                Ok(window) => window,
                Err(e) => {
                    diag::write_startup_error(
                        &diag_dir,
                        env!("CARGO_PKG_VERSION"),
                        "main window",
                        &e.to_string(),
                    );
                    return Err(Box::new(e));
                }
            };
            // On Windows the shell must use the exact same proxy +
            // browser args as the account webviews: WebView2 rejects
            // webviews whose environment options differ within the
            // shared user data folder (0x8007139F) — that mismatch was
            // the v0.1.1 "VPN connected but account page never appears"
            // bug. Chromium bypasses the proxy for *.localhost, so the
            // local shell UI and Tauri IPC are unaffected there.
            // On macOS/Linux each account has its own data store, there
            // is no shared-environment conflict, and WebKitGTK would
            // route the local shell page itself through the proxy — so
            // the shell stays proxy-free off Windows.
            #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
            // No auto_resize: it scales the shell by the window resize
            // ratio, which fights the explicit fit_shell below and can
            // leave the shell viewport smaller than the window (modal
            // backdrop ending mid-window). fit_shell owns the size.
            let mut shell = WebviewBuilder::new("shell", WebviewUrl::App("index.html".into()));
            #[cfg(target_os = "windows")]
            {
                // Fail closed like every other webview: a shell
                // without the shared proxy/args would also break
                // the WebView2 environment match (0x8007139F).
                match validated_forwarder_proxy_url(&forwarder.proxy_url()) {
                    Ok(proxy_url) => shell = shell.proxy_url(proxy_url),
                    Err(e) => {
                        diag::write_startup_error(
                            &diag_dir,
                            env!("CARGO_PKG_VERSION"),
                            "route forwarder",
                            &e,
                        );
                        return Err(e.into());
                    }
                }
                shell = shell.additional_browser_args(&browser_args);
            }
            let shell = window.add_child(
                shell,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(1280.0, 800.0),
            );
            #[cfg(target_os = "linux")]
            if let Ok(shell) = &shell {
                let app = app.handle().clone();
                let _ = shell.with_webview(move |platform| watch_input(&app, &platform.inner()));
            }
            if let Err(e) = shell {
                // Most often a missing/broken WebView2 runtime on
                // Windows. The installer ships the bootstrapper;
                // this file is what support asks for first.
                diag::write_startup_error(
                    &diag_dir,
                    env!("CARGO_PKG_VERSION"),
                    "shell webview",
                    &e.to_string(),
                );
                return Err(Box::new(e));
            }
            // The shell viewport must always equal the visible window:
            // refit explicitly on resize and DPI change instead of
            // trusting auto_resize proportions (see fit_shell).
            fit_shell(app.handle(), &window);
            #[cfg(target_os = "linux")]
            track_webview_room(app.handle(), &window);
            {
                let app_handle = app.handle().clone();
                let window_clone = window.clone();
                window.on_window_event(move |event| {
                    match event {
                        tauri::WindowEvent::Resized(_)
                        | tauri::WindowEvent::ScaleFactorChanged { .. } => {
                            fit_shell(&app_handle, &window_clone);
                        }
                        tauri::WindowEvent::CloseRequested { api, .. } => {
                            // Close-to-tray is opt-in (default off):
                            // only hide instead of quitting when the
                            // user enabled it and a tray icon exists.
                            let state = app_handle.state::<AppState>();
                            let close_to_tray = {
                                let store = state.store.lock().unwrap();
                                store.state.close_to_tray
                            };
                            if close_to_tray && app_handle.tray_by_id("main").is_some() {
                                api.prevent_close();
                                let _ = window_clone.hide();
                            }
                        }
                        _ => {}
                    }
                });
            }

            // Create the permanent account webviews once, hidden behind
            // the blocked forwarder. They load only after the restored
            // route is verified (fail-closed startup), and are never
            // recreated for route changes again.
            if let Err(e) = ensure_account_webviews(app.handle()) {
                diag::write_startup_error(
                    &diag_dir,
                    env!("CARGO_PKG_VERSION"),
                    "account webview",
                    &e,
                );
                set_message(
                    app.handle(),
                    Some(format!(
                        "{e} Rinciannya disimpan di {}.",
                        diag::startup_error_path(&diag_dir).display()
                    )),
                );
            }
            hide_account_webviews(app.handle());

            // Tray icon: best-effort. On Linux it may be unavailable
            // (no StatusNotifier host) — degrade honestly, never crash.
            {
                use tauri::tray::TrayIconBuilder;
                if let Some(menu) = build_tray_menu(app.handle(), initial_ui_lang) {
                    let mut tray = TrayIconBuilder::with_id("main")
                        .menu(&menu)
                        .tooltip("Muse-All-In-One")
                        .on_menu_event(|app, event| match event.id().as_ref() {
                            "show" => show_main_window(app),
                            "toggle-vpn" => toggle_vpn(app),
                            "lock" => lock_app(app),
                            "quit" => app.exit(0),
                            _ => {}
                        });
                    if let Some(icon) = app.default_window_icon().cloned() {
                        tray = tray.icon(icon);
                    }
                    if let Err(e) = tray.build(app) {
                        eprintln!("tray icon unavailable: {e}");
                    }
                }
            }

            // A notification click focuses the app.
            {
                use tauri_plugin_notification::NotificationExt;
                let app_handle = app.handle().clone();
                let _ = app
                    .notification()
                    .on_action(move |_| show_main_window(&app_handle));
            }

            monitor_loop(app.handle().clone());
            request_route(app.handle().clone(), initial_route);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            set_route,
            set_no_vpn_mode,
            retry_route,
            check_ip,
            add_account,
            switch_account,
            view_account,
            set_account_sleeping,
            set_max_awake_accounts,
            clean_up,
            rename_account,
            delete_account,
            set_modal_open,
            import_profile,
            import_profile_text,
            select_profile,
            rename_profile,
            delete_profile,
            set_manual_password,
            set_account_email,
            clear_account_data,
            skip_update_version,
            report_startup_error,
            pick_download_dir,
            set_download_dir,
            set_notification_settings,
            send_notification,
            set_theme,
            set_ui_language,
            set_sidebar_open,
            set_account_pinned,
            create_folder,
            rename_folder,
            delete_folder,
            set_folder_collapsed,
            move_folder,
            move_account_to_folder,
            create_project,
            rename_project,
            delete_project,
            set_project_collapsed,
            move_project,
            add_saved_chat,
            save_current_chat,
            update_saved_chat,
            delete_saved_chat,
            add_chat_tag,
            remove_chat_tag,
            set_chat_status,
            add_decision_note,
            update_decision_note,
            delete_decision_note,
            move_saved_chat,
            open_saved_chat,
            open_account_thread,
            start_new_side_chat,
            cancel_new_side_chat,
            restore_organize,
            set_auto_approve,
            allow_card,
            forget_allowed_card,
            clear_auto_approve_log,
            complete_onboarding,
            mark_whats_new_seen,
            set_view_bounds,
            nav_action,
            retry_account_page,
            find_in_page,
            ping_profile,
            set_isolation,
            set_media_permission,
            revoke_media_permission,
            set_zoom,
            pick_conf_file,
            open_external,
            set_app_settings,
            set_lock_password,
            unlock_app,
            lock_now,
            reset_app_data,
            check_update,
            install_update,
            open_leak_test,
            export_backup,
            pick_backup_file,
            read_backup,
            import_backup,
            profile_file::export_accounts,
            profile_file::pick_accounts_file,
            profile_file::read_accounts_file,
            profile_file::import_accounts,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Muse-All-In-One")
        .run(|app, event| {
            // Every graceful exit path lands here: last window
            // closed, tray Quit (app.exit), OS shutdown. Stop the
            // wireproxy sidecar explicitly instead of relying on
            // destructors running during process teardown — an
            // orphaned sidecar locks wireproxy.exe and breaks the
            // next installer (v0.1.6 field bug). On Windows the
            // kill-on-close job object covers ungraceful exits.
            if matches!(
                event,
                tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
            ) {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Some(mut tunnel) = state.engine.lock().unwrap().take() {
                        tunnel.stop();
                    }
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_never_cover_chrome_or_leave_window() {
        // A rect measured against a taller viewport than the window
        // (the clipped-composer / dead-toolbar class of bug).
        let b = clamp_bounds(0.0, 0.0, 4000.0, 4000.0, 1280.0, 800.0);
        assert_eq!(b.x, 0.0);
        assert_eq!(b.y, TOPBAR_HEIGHT);
        assert_eq!(b.x + b.width, 1280.0);
        assert_eq!(b.y + b.height, 800.0);
        // A correct rect passes through unchanged.
        let b = clamp_bounds(316.0, 48.0, 964.0, 752.0, 1280.0, 800.0);
        assert_eq!((b.x, b.y, b.width, b.height), (316.0, 48.0, 964.0, 752.0));
        // Minimum window.
        let b = clamp_bounds(124.0, 48.0, 776.0, 552.0, 900.0, 600.0);
        assert_eq!(b.x + b.width, 900.0);
        assert_eq!(b.y + b.height, 600.0);
        // Smaller than the minimum window still stays inside.
        let b = clamp_bounds(44.0, 36.0, 376.0, 717.0, 420.0, 753.0);
        assert_eq!((b.x, b.width), (44.0, 376.0));
        assert_eq!(b.y + b.height, 753.0);
    }

    #[test]
    fn bounds_survive_non_finite_input() {
        let b = clamp_bounds(f64::NAN, f64::INFINITY, f64::NAN, -1.0, 1280.0, 800.0);
        assert!(b.x.is_finite() && b.y.is_finite());
        assert!(b.width.is_finite() && b.height.is_finite());
        assert!(b.x >= 0.0 && b.y >= TOPBAR_HEIGHT);
    }

    #[test]
    fn account_page_url_excludes_auth_and_leak_pages() {
        assert!(is_account_page_url(
            &Url::parse("https://muse.ai/chat/1").unwrap()
        ));
        assert!(!is_account_page_url(
            &Url::parse("https://accounts.google.com/o/oauth2?code=secret").unwrap()
        ));
        assert!(!is_account_page_url(
            &Url::parse("http://127.0.0.1:1234/leak?directIp=1.2.3.4").unwrap()
        ));
    }

    #[test]
    fn new_side_chat_url_is_thread_new_never_home() {
        // Regression: "+ New side chat" navigated home, which
        // redirects to the main chat.
        assert_eq!(
            new_side_chat_url_for(HOME_URL),
            "https://muse.ai/thread/new"
        );
        assert_ne!(new_side_chat_url_for(HOME_URL), HOME_URL);
        // Smoke home override stays on its loopback origin,
        // same /thread/new shape, no query/fragment carried.
        assert_eq!(
            new_side_chat_url_for("http://127.0.0.1:8765/"),
            "http://127.0.0.1:8765/thread/new"
        );
        assert_eq!(
            new_side_chat_url_for("http://localhost:9000/?x=1#y"),
            "http://localhost:9000/thread/new"
        );
    }

    #[test]
    fn sign_in_url_detection_uses_path_segments() {
        assert!(looks_like_sign_in_url("https://muse.ai/login"));
        assert!(looks_like_sign_in_url("https://muse.ai/auth/callback?x=1"));
        assert!(looks_like_sign_in_url("https://muse.ai/sign-in/"));
        // Substring lookalikes must not flag a healthy session.
        assert!(!looks_like_sign_in_url("https://muse.ai/author/jane"));
        assert!(!looks_like_sign_in_url("https://muse.ai/login-help"));
        assert!(!looks_like_sign_in_url(
            "https://muse.ai/chat/1?next=/login"
        ));
        assert!(!looks_like_sign_in_url("not a url"));
    }

    #[test]
    fn damaged_loaded_state_is_repaired() {
        let mut state = store::State {
            lock_enabled: true,
            lock_hash: None,
            auto_lock_minutes: 7,
            zoom: f64::NAN,
            theme: "neon".into(),
            ui_language: Some("fr".into()),
            active_account_id: Some("ghost".into()),
            selected_profile_id: Some("ghost".into()),
            ..Default::default()
        };
        sanitize_loaded_state(&mut state);
        assert!(!state.lock_enabled);
        assert_eq!(state.auto_lock_minutes, 0);
        assert_eq!(state.zoom, 1.0);
        assert_eq!(state.theme, "auto");
        assert!(state.ui_language.is_none());
        assert!(state.active_account_id.is_none());
        assert!(state.selected_profile_id.is_none());
    }

    #[test]
    fn tray_text_follows_ui_language() {
        assert_eq!(
            tray_labels("en"),
            ["Show Muse-All-In-One", "Toggle VPN", "Lock now", "Quit"]
        );
        assert_eq!(
            tray_labels("id"),
            [
                "Tampilkan Muse-All-In-One",
                "Nyalakan atau matikan VPN",
                "Kunci sekarang",
                "Keluar"
            ]
        );
        // Unknown/absent language falls back to English, like ui_lang.
        assert_eq!(tray_labels("fr"), tray_labels("en"));
        assert_eq!(
            tray_tooltip("id", true, Phase::Connected, "vpn", Some("1.2.3.4")),
            "Muse-All-In-One — terkunci"
        );
        assert_eq!(
            tray_tooltip("id", false, Phase::Connected, "manual", Some("1.2.3.4")),
            "Muse-All-In-One — proxy tersambung (1.2.3.4)"
        );
        assert_eq!(
            tray_tooltip("en", false, Phase::Connected, "vpn", None),
            "Muse-All-In-One — VPN connected"
        );
        assert_eq!(
            tray_tooltip("id", false, Phase::Off, "direct", None),
            "Muse-All-In-One — langsung tanpa VPN"
        );
        assert_eq!(
            tray_tooltip("en", false, Phase::Failed, "vpn", None),
            "Muse-All-In-One — route blocked (fail-closed)"
        );
    }

    #[test]
    fn duplicate_config_hash_is_stable() {
        assert_eq!(
            config_hash("[Interface]\nA=1\n"),
            config_hash("[Interface]\r\nA=1\r\n")
        );
        assert_ne!(
            config_hash("[Interface]\nA=1"),
            config_hash("[Interface]\nA=2")
        );
    }
}
