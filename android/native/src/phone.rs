//! The Android app without its screens: accounts, the one that is
//! open, its agent status and usage, auto-approve, and the accounts
//! file from the desktop app. The rules themselves are the desktop's
//! (`muse_core`). Sign-ins are not here: each account has its own
//! WebView profile, and Android keeps those.

use muse_core::accounts_file::{self, Payload};
use muse_core::autoapprove::{self, AutoApproveConfig, LogEntry, MatchedBy, PendingCard, Reason};
use muse_core::radar::{self, AgentStatus, PageSignal, Tracker};
use muse_core::{autofill, extlink, filenames, names};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use url::Url;

const HOME: &str = "https://muse.ai/";
const COLORS: u8 = 10;
/// A click the page has not confirmed after this long does not count.
const CLICK_SECS: u64 = 30;
const PENDING_SECS: u64 = 30 * 60;
const GONE: &str = "Akun itu sudah tidak ada.";
const MISSED: &str =
    "Kartunya sudah berubah atau hilang, jadi tidak ditekan. Periksa di halaman Muse.";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    id: String,
    name: String,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    color_index: u8,
    #[serde(default)]
    last_url: Option<String>,
    #[serde(default)]
    auto_approve: AutoApproveConfig,
    #[serde(default)]
    weekly_used_pct: Option<u8>,
    #[serde(default)]
    additional_millions: Option<u64>,
    #[serde(default)]
    usage_seen_at: Option<u64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Saved {
    accounts: Vec<Account>,
    active_id: Option<String>,
    log: Vec<LogEntry>,
}

struct Click {
    card: PendingCard,
    matched_by: MatchedBy,
    expires: u64,
}

/// What Kotlin has to do after a call, next to the answer itself.
#[derive(Default)]
struct Effects {
    /// Run in the open page, in this order.
    eval: Vec<String>,
    /// Replaces the start script of the open page from its next load on.
    script: Option<String>,
    changed: bool,
    /// The user's own "allow" got its answer: fingerprint, clicked.
    allowed: Option<(String, bool)>,
}

struct Phone {
    path: PathBuf,
    /// Debug builds may open a test page on this phone itself.
    test_home: Option<String>,
    saved: Saved,
    /// The account whose page is running. Only its signals count.
    live: Option<String>,
    radar: Tracker,
    shown: AgentStatus,
    pending: Vec<PendingCard>,
    approved: HashMap<String, Click>,
    clicked: HashSet<String>,
    file: Option<Payload>,
}

static PHONE: Mutex<Option<Phone>> = Mutex::new(None);

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Args {
    dir: String,
    test_home: Option<String>,
    now: u64,
    id: String,
    name: String,
    email: Option<String>,
    enabled: bool,
    acknowledged: bool,
    fingerprint: String,
    text: String,
    password: String,
    indexes: Vec<usize>,
    url: String,
    path: String,
    popup: bool,
    suggested: Option<String>,
    mime: Option<String>,
    head: Vec<u8>,
}

pub fn call(method: &str, json: &str) -> String {
    let mut fx = Effects::default();
    let result = serde_json::from_str::<Args>(json)
        .map_err(|e| e.to_string())
        .and_then(|args| dispatch(method, args, &mut fx));
    let mut answer = match result {
        Ok(value) => json!({ "ok": value }),
        Err(error) => json!({ "error": error }),
    };
    if !fx.eval.is_empty() {
        answer["eval"] = json!(fx.eval);
    }
    if let Some(script) = fx.script {
        answer["script"] = json!(script);
    }
    if fx.changed {
        answer["changed"] = json!(true);
    }
    if let Some((fingerprint, clicked)) = fx.allowed {
        answer["allowed"] = json!({ "fingerprint": fingerprint, "clicked": clicked });
    }
    answer.to_string()
}

fn dispatch(method: &str, args: Args, fx: &mut Effects) -> Result<Value, String> {
    // Slow or needs no state: must not hold up the screen.
    match method {
        "fileName" => {
            return Ok(json!(filenames::finished_name(
                &args.url,
                args.suggested.as_deref(),
                args.mime.as_deref(),
                &args.head,
            )))
        }
        "readFile" => {
            let payload = accounts_file::open(&args.text, &args.password)?;
            return with(|phone| Ok(phone.show_file(payload, args.now)));
        }
        "start" => {
            let phone = Phone::load(Path::new(&args.dir), args.test_home)?;
            *lock() = Some(phone);
            return Ok(Value::Null);
        }
        _ => {}
    }
    with(|phone| match method {
        "state" => Ok(phone.state(args.now)),
        "profiles" => Ok(json!(phone
            .saved
            .accounts
            .iter()
            .map(|a| profile_of(&a.id))
            .collect::<Vec<_>>())),
        "open" => phone.open(&args.id),
        "add" => phone.add(&args.name, fx),
        "rename" => phone.rename(&args.id, &args.name, fx),
        "email" => phone.set_email(&args.id, args.email.as_deref(), fx),
        "delete" => phone.delete(&args.id, fx),
        "page" => phone.page_changed(&args.id, &args.url),
        "seen" => {
            phone.seen(args.now, fx);
            Ok(Value::Null)
        }
        "left" => {
            phone.forget_live(fx);
            Ok(Value::Null)
        }
        "reloaded" => {
            // The cards on screen are gone with the page; it reports
            // again what is still waiting.
            phone.forget_cards();
            fx.changed = true;
            Ok(Value::Null)
        }
        "link" => Ok(phone.link(&args.url, args.popup)),
        "signal" => {
            phone.signal(&args, fx);
            Ok(Value::Null)
        }
        "autoApprove" => phone.set_auto_approve(&args, fx),
        "allow" => phone.allow(&args, fx),
        "forgetAllowed" => {
            let account = phone.account(&args.id)?;
            account
                .auto_approve
                .allowed
                .retain(|a| a.id != args.fingerprint);
            fx.changed = true;
            phone.save()?;
            Ok(Value::Null)
        }
        "clearLog" => {
            phone.saved.log.retain(|entry| entry.account_id != args.id);
            fx.changed = true;
            phone.save()?;
            Ok(Value::Null)
        }
        "prepareImport" => phone.prepare_import(&args.indexes, args.now),
        "finishImport" => phone.finish_import(&args.text, fx),
        "closeFile" => {
            phone.file = None;
            Ok(Value::Null)
        }
        _ => Err(format!("unknown method {method}")),
    })
}

fn lock() -> std::sync::MutexGuard<'static, Option<Phone>> {
    PHONE.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn with<T>(run: impl FnOnce(&mut Phone) -> Result<T, String>) -> Result<T, String> {
    run(lock().as_mut().ok_or("not started")?)
}

fn profile_of(id: &str) -> String {
    format!("akun-{id}")
}

fn new_id() -> String {
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whole file or old file, never half of one.
fn write_whole(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&tmp, path)
}

impl Phone {
    fn load(dir: &Path, test_home: Option<String>) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join("state.json");
        // A list that cannot be read is an error, not an empty list:
        // the caller deletes sign-ins of accounts that are not in it.
        let saved = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|e| format!("Daftar akun di HP ini rusak: {e}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Saved::default(),
            Err(e) => return Err(format!("Daftar akun tidak bisa dibaca: {e}")),
        };
        let mut phone = Self {
            path,
            test_home,
            saved,
            live: None,
            radar: Tracker::default(),
            shown: AgentStatus::Unknown,
            pending: Vec::new(),
            approved: HashMap::new(),
            clicked: HashSet::new(),
            file: None,
        };
        phone.saved.log = autoapprove::sanitize_log(std::mem::take(&mut phone.saved.log));
        phone.repair_active();
        Ok(phone)
    }

    fn save(&self) -> Result<(), String> {
        let text = serde_json::to_string(&self.saved).map_err(|e| e.to_string())?;
        write_whole(&self.path, &text).map_err(|e| format!("Tidak bisa disimpan di HP ini: {e}"))
    }

    fn repair_active(&mut self) {
        let known = |id: &String| self.saved.accounts.iter().any(|a| a.id == *id);
        if !self.saved.active_id.as_ref().is_some_and(known) {
            self.saved.active_id = self.saved.accounts.first().map(|a| a.id.clone());
        }
    }

    fn account(&mut self, id: &str) -> Result<&mut Account, String> {
        self.saved
            .accounts
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| GONE.to_string())
    }

    fn is_live(&self, id: &str) -> bool {
        self.live.as_deref() == Some(id)
    }

    fn loopback(&self) -> bool {
        self.test_home.is_some()
    }

    fn home(&self) -> &str {
        self.test_home.as_deref().unwrap_or(HOME)
    }

    fn state(&self, now: u64) -> Value {
        let accounts: Vec<Value> = self
            .saved
            .accounts
            .iter()
            .map(|a| {
                let log: Vec<&LogEntry> = self
                    .saved
                    .log
                    .iter()
                    .rev()
                    .filter(|entry| entry.account_id == a.id)
                    .collect();
                let status = if self.is_live(&a.id) {
                    self.radar.view(&a.id, now).0
                } else {
                    AgentStatus::Unknown
                };
                json!({
                    "id": a.id,
                    "name": a.name,
                    "email": a.email,
                    "colorIndex": a.color_index.min(COLORS - 1),
                    "status": status,
                    "weeklyUsedPct": a.weekly_used_pct,
                    "additionalMillions": a.additional_millions,
                    "usageSeenAt": a.usage_seen_at,
                    "autoApprove": a.auto_approve.enabled,
                    "autoApproveWarned": a.auto_approve.warned,
                    "allowed": a.auto_approve.allowed,
                    "log": log,
                })
            })
            .collect();
        let pending: Vec<Value> = self
            .pending
            .iter()
            .map(|card| {
                json!({
                    "fingerprint": card.fingerprint,
                    "text": card.text,
                    "sites": card.sites,
                    "reason": card.reason.unwrap_or(Reason::Unclear),
                    "canAllow": card.can_allow,
                    "firstSeen": card.first_seen,
                })
            })
            .collect();
        json!({ "accounts": accounts, "activeId": self.saved.active_id, "pending": pending })
    }

    /// Everything Kotlin needs to run the page of one account.
    fn open(&mut self, id: &str) -> Result<Value, String> {
        let loopback = self.loopback();
        let home = self.home().to_string();
        let account = self.account(id)?;
        let script = page_script(account, loopback);
        let answer = json!({
            "profile": profile_of(id),
            "url": account.last_url.clone().unwrap_or_else(|| home.clone()),
            "home": home,
            "script": script,
            // A window opened by the page can hold the sign-in form too.
            "popupScript": autofill::init_script(account.email.as_deref(), true, loopback),
        });
        if !self.is_live(id) {
            self.forget_live(&mut Effects::default());
            self.live = Some(id.to_string());
        }
        self.saved.active_id = Some(id.to_string());
        self.save()?;
        Ok(answer)
    }

    fn push(&mut self, name: String, color: Option<u8>) -> &mut Account {
        let uses = |color: &u8| {
            self.saved
                .accounts
                .iter()
                .filter(|a| a.color_index == *color)
                .count()
        };
        let color_index = color
            .filter(|c| *c < COLORS)
            .or_else(|| (0..COLORS).min_by_key(uses))
            .unwrap_or_default();
        self.saved.accounts.push(Account {
            id: new_id(),
            name,
            email: None,
            color_index,
            last_url: None,
            auto_approve: AutoApproveConfig::default(),
            weekly_used_pct: None,
            additional_millions: None,
            usage_seen_at: None,
        });
        self.saved.accounts.last_mut().expect("just added")
    }

    fn names(&self) -> impl Iterator<Item = &str> + Clone {
        self.saved.accounts.iter().map(|a| a.name.as_str())
    }

    fn add(&mut self, name: &str, fx: &mut Effects) -> Result<Value, String> {
        let name = names::sanitize_name(name, &names::next_account_name(self.names()));
        let id = self.push(name, None).id.clone();
        if let Err(e) = self.save() {
            self.saved.accounts.pop();
            return Err(e);
        }
        fx.changed = true;
        Ok(json!(id))
    }

    fn rename(&mut self, id: &str, name: &str, fx: &mut Effects) -> Result<Value, String> {
        let account = self.account(id)?;
        account.name = names::sanitize_name(name, &account.name);
        fx.changed = true;
        self.save()?;
        Ok(Value::Null)
    }

    fn set_email(
        &mut self,
        id: &str,
        email: Option<&str>,
        fx: &mut Effects,
    ) -> Result<Value, String> {
        let email = email.map(str::trim).filter(|e| !e.is_empty());
        if email.is_some_and(|e| !autofill::valid_email(e)) {
            return Err("Alamat email itu belum benar.".to_string());
        }
        let loopback = self.loopback();
        let account = self.account(id)?;
        account.email = email.map(str::to_string);
        let script = page_script(account, loopback);
        if self.is_live(id) {
            fx.eval.push(autofill::update_script(email, true, loopback));
            fx.script = Some(script);
        }
        fx.changed = true;
        self.save()?;
        Ok(Value::Null)
    }

    /// Kotlin deletes the profile with the sign-in. An account that is
    /// not in the list any more loses its profile at the next start at
    /// the latest.
    fn delete(&mut self, id: &str, fx: &mut Effects) -> Result<Value, String> {
        self.account(id)?;
        if self.is_live(id) {
            self.forget_live(fx);
        }
        self.saved.accounts.retain(|a| a.id != id);
        self.saved.log.retain(|entry| entry.account_id != id);
        self.repair_active();
        fx.changed = true;
        self.save()?;
        Ok(json!({ "profile": profile_of(id), "next": self.saved.active_id }))
    }

    /// The page to come back to.
    fn page_changed(&mut self, id: &str, url: &str) -> Result<Value, String> {
        let ours =
            accounts_file::is_muse_page(url) || (self.loopback() && url.starts_with(self.home()));
        let account = self.account(id)?;
        if ours && account.last_url.as_deref() != Some(url) {
            account.last_url = Some(url.to_string());
            self.save()?;
        }
        Ok(Value::Null)
    }

    fn seen(&mut self, now: u64, fx: &mut Effects) {
        if let Some(id) = self.live.clone() {
            self.radar.mark_viewed(&id, now);
            self.status_moved(&id, now, fx);
        }
    }

    fn status_moved(&mut self, id: &str, now: u64, fx: &mut Effects) {
        let status = self.radar.view(id, now).0;
        if status != self.shown {
            self.shown = status;
            fx.changed = true;
        }
    }

    fn forget_cards(&mut self) {
        self.pending.clear();
        self.approved.clear();
        self.clicked.clear();
    }

    fn forget_live(&mut self, fx: &mut Effects) {
        self.live = None;
        self.radar.clear();
        self.shown = AgentStatus::Unknown;
        self.forget_cards();
        fx.changed = true;
    }

    /// Where a page may go: on in the app, out to the phone's browser,
    /// or nowhere. Links the user taps are signalled by the page
    /// script; other steps, such as connecting a service, may pass
    /// hosts nobody can list, so any public https address is fine.
    fn link(&self, raw: &str, popup: bool) -> Value {
        let nowhere = json!({ "go": "nowhere" });
        let Ok(url) = Url::parse(raw) else {
            return nowhere;
        };
        if extlink::is_signal(&url) {
            return match extlink::parse_signal(&url) {
                Some(target) if !popup => json!({ "go": "browser", "url": target }),
                _ => nowhere,
            };
        }
        if radar::is_signal(&url) || autoapprove::is_signal(&url) {
            return nowhere;
        }
        if extlink::popup_navigation_allowed(&url, self.loopback()) {
            json!({ "go": "app" })
        } else {
            nowhere
        }
    }

    /// One message from the page of the open account. `url` is the
    /// address Android says the message came from, never something
    /// the page wrote itself.
    fn signal(&mut self, args: &Args, fx: &mut Effects) {
        if !self.is_live(&args.id) || !args.path.starts_with("/__muse-deck-") {
            return;
        }
        let Ok(page) = Url::parse(&args.url) else {
            return;
        };
        if !radar::signal_host_allowed(&page, self.loopback()) {
            return;
        }
        let Ok(url) = page.join(&args.path) else {
            return;
        };
        if let Some(signal) = radar::parse_signal(&url) {
            self.agent_signal(&args.id, signal, args.now, fx);
        } else if let Some(signal) = autoapprove::parse_signal(&url) {
            self.card_signal(&args.id, signal, page.path(), args.now, fx);
        }
    }

    fn agent_signal(&mut self, id: &str, signal: PageSignal, now: u64, fx: &mut Effects) {
        let PageSignal::Usage {
            weekly_used_pct,
            additional_millions,
        } = signal
        else {
            self.radar.apply(id, signal, now);
            self.status_moved(id, now, fx);
            return;
        };
        let Ok(account) = self.account(id) else {
            return;
        };
        let next = (
            weekly_used_pct.merge(account.weekly_used_pct),
            additional_millions.merge(account.additional_millions),
        );
        let stale = account
            .usage_seen_at
            .is_none_or(|seen| now.saturating_sub(seen) >= 60);
        if stale || next != (account.weekly_used_pct, account.additional_millions) {
            (account.weekly_used_pct, account.additional_millions) = next;
            account.usage_seen_at = Some(now);
            let _ = self.save();
            fx.changed = true;
        }
    }

    fn click(&mut self, card: PendingCard, matched_by: MatchedBy, now: u64, fx: &mut Effects) {
        fx.eval
            .push(autoapprove::click_script(&card.report, self.loopback()));
        self.pending.retain(|p| p.fingerprint != card.fingerprint);
        self.approved.insert(
            card.fingerprint.clone(),
            Click {
                card,
                matched_by,
                expires: now + CLICK_SECS,
            },
        );
        fx.changed = true;
    }

    /// Same steps as `handle_auto_approve_signal` on the desktop.
    fn card_signal(
        &mut self,
        id: &str,
        signal: autoapprove::Signal,
        chat: &str,
        now: u64,
        fx: &mut Effects,
    ) {
        match signal {
            autoapprove::Signal::Card(report) => {
                self.approved.retain(|_, click| click.expires > now);
                let Ok(account) = self.account(id) else {
                    return;
                };
                let config = account.auto_approve.clone();
                if !config.enabled || self.approved.contains_key(&report.fingerprint) {
                    return;
                }
                let verdict = autoapprove::judge(&report);
                let chat = autoapprove::sanitize_chat(chat).unwrap_or_default();
                let mut card = PendingCard::new(id, report, chat, now);
                // Already clicked and still on screen: the click did
                // not help, so clicking again is not the answer.
                let stuck = self.clicked.contains(&card.fingerprint);
                if stuck {
                    card.reason = Some(Reason::Unclear);
                    card.can_allow = false;
                }
                if let Some(by) = autoapprove::decide(&config, &verdict).filter(|_| !stuck) {
                    return self.click(card, by, now, fx);
                }
                self.pending.retain(|p| p.first_seen + PENDING_SECS >= now);
                let full = self.pending.len() >= autoapprove::PENDING_CAP;
                match self
                    .pending
                    .iter_mut()
                    .find(|p| p.fingerprint == card.fingerprint)
                {
                    Some(known) => {
                        card.first_seen = known.first_seen;
                        *known = card;
                    }
                    None if !full => self.pending.push(card),
                    None => {}
                }
                fx.changed = true;
            }
            autoapprove::Signal::Clicked(fingerprint) => {
                // Only a click decided here counts; a page cannot make
                // one up.
                let Some(click) = self
                    .approved
                    .remove(&fingerprint)
                    .filter(|click| click.expires > now)
                else {
                    return;
                };
                self.clicked.insert(fingerprint.clone());
                let by_hand = click.matched_by == MatchedBy::You;
                if by_hand {
                    let same = autoapprove::judge(&click.card.report).same;
                    if let (Ok(account), Some(same)) = (self.account(id), same) {
                        account.auto_approve.remember(autoapprove::AllowedCard {
                            id: same,
                            label: click.card.question(),
                            ts: now,
                        });
                    }
                }
                autoapprove::push_log(
                    &mut self.saved.log,
                    LogEntry {
                        ts: now,
                        account_id: id.to_string(),
                        site: click.card.sites.first().cloned().unwrap_or_default(),
                        category: click.card.category.clone(),
                        chat: click.card.chat.clone(),
                        summary: click.card.stored_summary(),
                        matched_by: click.matched_by.as_str().to_string(),
                    },
                );
                let _ = self.save();
                fx.changed = true;
                if by_hand {
                    fx.allowed = Some((fingerprint, true));
                    self.look_again(id, now, fx);
                }
            }
            autoapprove::Signal::ClickMissed(fingerprint) => {
                let click = self.approved.remove(&fingerprint);
                if click.is_some_and(|click| click.matched_by == MatchedBy::You) {
                    fx.allowed = Some((fingerprint, false));
                }
            }
            autoapprove::Signal::Gone(fingerprint) => {
                self.clicked.remove(&fingerprint);
                let before = self.pending.len();
                self.pending.retain(|p| p.fingerprint != fingerprint);
                fx.changed |= self.pending.len() != before;
            }
        }
    }

    /// Cards that no longer need asking are clicked now.
    fn look_again(&mut self, id: &str, now: u64, fx: &mut Effects) {
        let Ok(account) = self.account(id) else {
            return;
        };
        let config = account.auto_approve.clone();
        for card in self.pending.clone() {
            if self.clicked.contains(&card.fingerprint) {
                continue;
            }
            if let Some(by) = autoapprove::decide(&config, &autoapprove::judge(&card.report)) {
                self.click(card, by, now, fx);
            }
        }
    }

    fn set_auto_approve(&mut self, args: &Args, fx: &mut Effects) -> Result<Value, String> {
        let loopback = self.loopback();
        let account = self.account(&args.id)?;
        let config = &mut account.auto_approve;
        if args.enabled && !config.warned && !args.acknowledged {
            return Err("Baca dan setujui peringatannya dulu.".to_string());
        }
        config.warned |= args.acknowledged;
        config.enabled = args.enabled;
        let script = page_script(account, loopback);
        self.save()?;
        if self.is_live(&args.id) {
            if !args.enabled {
                self.forget_cards();
            }
            fx.eval
                .push(autoapprove::update_script(args.enabled, loopback));
            fx.script = Some(script);
        }
        fx.changed = true;
        Ok(Value::Null)
    }

    fn allow(&mut self, args: &Args, fx: &mut Effects) -> Result<Value, String> {
        let card = self
            .pending
            .iter()
            .find(|p| p.fingerprint == args.fingerprint)
            .ok_or(MISSED)?;
        if !card.can_allow {
            return Err("Kartu ini hanya bisa diputuskan di halaman Muse.".to_string());
        }
        if !autoapprove::may_allow(card, &args.text) {
            return Err(MISSED.to_string());
        }
        self.click(card.clone(), MatchedBy::You, args.now, fx);
        Ok(Value::Null)
    }

    fn show_file(&mut self, payload: Payload, now: u64) -> Value {
        let here: Vec<(&str, Option<&str>)> = self
            .saved
            .accounts
            .iter()
            .map(|a| (a.name.as_str(), a.email.as_deref()))
            .collect();
        let summary = accounts_file::summary(&payload, &here, now);
        self.file = Some(payload);
        json!(summary)
    }

    /// The chosen accounts as they will be, with the cookies Kotlin
    /// puts into their new profiles. Nothing is saved yet: an account
    /// appears only when its sign-in is in place.
    fn prepare_import(&self, indexes: &[usize], now: u64) -> Result<Value, String> {
        let file = self
            .file
            .as_ref()
            .ok_or("Berkasnya sudah ditutup. Buka lagi.")?;
        let chosen: Vec<Value> = file
            .accounts
            .iter()
            .enumerate()
            .filter(|(index, _)| indexes.contains(index))
            .map(|(index, account)| {
                let id = new_id();
                json!({
                    "index": index,
                    "id": id,
                    "profile": profile_of(&id),
                    "cookies": account
                        .cookies
                        .iter()
                        .filter(|cookie| cookie.is_wanted(now))
                        .map(|cookie| cookie.set_cookie(now))
                        .collect::<Vec<_>>(),
                })
            })
            .collect();
        if chosen.is_empty() {
            return Err("Pilih paling sedikit satu akun.".to_string());
        }
        Ok(json!(chosen))
    }

    /// `ready` = `[[index, id], ...]` of the profiles that are filled.
    fn finish_import(&mut self, ready: &str, fx: &mut Effects) -> Result<Value, String> {
        let ready: Vec<(usize, String)> = serde_json::from_str(ready).map_err(|e| e.to_string())?;
        let file = self
            .file
            .as_ref()
            .ok_or("Berkasnya sudah ditutup. Buka lagi.")?;
        let chosen: Vec<_> = ready
            .into_iter()
            .filter_map(|(index, id)| Some((id, file.accounts.get(index)?.clone())))
            .collect();
        let before = self.saved.accounts.len();
        for (id, saved) in chosen {
            let name = names::imported_name(&saved.name, self.names());
            let account = self.push(name, saved.color_index);
            account.id = id;
            account.email = saved.email;
            account.last_url = saved.last_url;
        }
        if let Err(e) = self.save() {
            self.saved.accounts.truncate(before);
            return Err(e);
        }
        self.repair_active();
        fx.changed = true;
        Ok(json!(self.saved.active_id))
    }
}

/// Runs before the page's own scripts. A page keeps its settings from the
/// last visit, so the current ones are written over them first.
fn page_script(account: &Account, loopback: bool) -> String {
    let auto = account.auto_approve.enabled;
    [
        SEND,
        &autofill::update_script(account.email.as_deref(), true, loopback),
        extlink::init_script(),
        radar::init_script(),
        &autoapprove::update_script(auto, loopback),
        &autoapprove::init_script(auto, loopback),
    ]
    .join("\n")
}

const SEND: &str = include_str!("send.js");

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;
    const PLAIN: &str = "Allow Muse to open example.com?";
    const SENSITIVE: &str = "Allow Muse to use your password for example.com?";

    fn phone() -> Phone {
        let dir = std::env::temp_dir().join(format!("muse-aio-phone-{}", new_id()));
        Phone::load(&dir, None).unwrap()
    }

    fn opened(phone: &mut Phone, name: &str) -> String {
        let id = phone.add(name, &mut Effects::default()).unwrap();
        let id = id.as_str().unwrap().to_string();
        phone.open(&id).unwrap();
        id
    }

    fn send(phone: &mut Phone, id: &str, url: &str, path: &str, now: u64) -> Effects {
        let mut fx = Effects::default();
        let args = Args {
            id: id.into(),
            url: url.into(),
            path: path.into(),
            now,
            ..Args::default()
        };
        phone.signal(&args, &mut fx);
        fx
    }

    fn card(kind: &str, text: &str) -> String {
        let print = fingerprint(text);
        let body = json!({ "fingerprint": print, "text": text, "clear": true });
        let encoded: String = body
            .to_string()
            .bytes()
            .map(|b| format!("%{b:02x}"))
            .collect();
        format!("/__muse-deck-approve/{kind}?d={encoded}")
    }

    fn fingerprint(text: &str) -> String {
        format!("{:08x}", text.len())
    }

    fn enable(phone: &mut Phone, id: &str) {
        let args = Args {
            id: id.into(),
            enabled: true,
            acknowledged: true,
            ..Args::default()
        };
        phone
            .set_auto_approve(&args, &mut Effects::default())
            .unwrap();
    }

    const PAGE: &str = "https://muse.ai/thread/1";

    #[test]
    fn only_the_open_account_on_a_muse_page_can_report() {
        let mut phone = phone();
        let first = opened(&mut phone, "");
        let second = opened(&mut phone, "");
        let working = "/__muse-deck-agent/working";
        assert!(!send(&mut phone, &first, PAGE, working, NOW).changed);
        assert!(!send(&mut phone, &second, "https://evil.com/", working, NOW).changed);
        assert!(send(&mut phone, &second, PAGE, working, NOW).changed);
        let state = phone.state(NOW);
        assert_eq!(state["accounts"][0]["name"], "Account 1");
        assert_eq!(state["accounts"][0]["status"], "unknown");
        assert_eq!(state["accounts"][1]["status"], "working");
        // Quiet for long: noticed at the page's own next heartbeat.
        let quiet = "/__muse-deck-agent/working-quiet";
        assert!(send(&mut phone, &second, PAGE, quiet, NOW + 1900).changed);
        assert!(!send(&mut phone, &second, PAGE, quiet, NOW + 1960).changed);
        phone.open(&first).unwrap();
        assert_eq!(phone.state(NOW)["accounts"][1]["status"], "unknown");
    }

    #[test]
    fn usage_stays_after_a_restart() {
        let mut phone = phone();
        let id = opened(&mut phone, "Kerja");
        assert!(
            send(
                &mut phone,
                &id,
                PAGE,
                "/__muse-deck-agent/usage-w42-a7",
                NOW
            )
            .changed
        );
        let again = Phone::load(phone.path.parent().unwrap(), None).unwrap();
        let account = &again.state(NOW)["accounts"][0];
        assert_eq!(account["weeklyUsedPct"], 42);
        assert_eq!(account["additionalMillions"], 7);
        assert_eq!(account["usageSeenAt"], NOW);
    }

    #[test]
    fn a_plain_card_is_clicked_and_a_sensitive_one_waits_for_the_user() {
        let mut phone = phone();
        let id = opened(&mut phone, "Kerja");
        assert!(send(&mut phone, &id, PAGE, &card("card", PLAIN), NOW)
            .eval
            .is_empty());
        enable(&mut phone, &id);
        let fx = send(&mut phone, &id, PAGE, &card("card", PLAIN), NOW);
        assert_eq!(fx.eval.len(), 1);
        send(&mut phone, &id, PAGE, &card("clicked", PLAIN), NOW + 1);
        assert_eq!(
            phone.state(NOW)["accounts"][0]["log"][0]["matchedBy"],
            "auto"
        );
        // A click nobody decided is not logged.
        send(&mut phone, &id, PAGE, &card("clicked", "x"), NOW + 1);
        assert_eq!(phone.saved.log.len(), 1);

        let ask = card("card", SENSITIVE);
        assert!(send(&mut phone, &id, PAGE, &ask, NOW).eval.is_empty());
        let waiting = phone.state(NOW)["pending"][0].clone();
        assert_eq!(waiting["reason"], "sensitive");
        assert_eq!(waiting["canAllow"], true);
        let mut args = Args {
            fingerprint: fingerprint(SENSITIVE),
            text: "teks lain".into(),
            now: NOW,
            ..Args::default()
        };
        assert!(phone.allow(&args, &mut Effects::default()).is_err());
        args.text = waiting["text"].as_str().unwrap().into();
        let mut fx = Effects::default();
        phone.allow(&args, &mut fx).unwrap();
        assert_eq!(fx.eval.len(), 1);
        let fx = send(&mut phone, &id, PAGE, &card("clicked", SENSITIVE), NOW + 1);
        assert_eq!(fx.allowed, Some((fingerprint(SENSITIVE), true)));
        // The same request later runs by itself.
        send(&mut phone, &id, PAGE, &card("gone", SENSITIVE), NOW + 2);
        assert_eq!(send(&mut phone, &id, PAGE, &ask, NOW + 3).eval.len(), 1);
    }

    #[test]
    fn pages_go_on_in_the_app_and_tapped_links_go_out() {
        let phone = phone();
        let go = |url: &str| phone.link(url, false)["go"].as_str().unwrap().to_string();
        assert_eq!(go("https://muse.ai/x"), "app");
        assert_eq!(go("https://accounts.google.com/o/oauth2"), "app");
        assert_eq!(
            go("https://muse.ai/__muse-deck-external/https%3A%2F%2Fgithub.com%2F"),
            "browser"
        );
        for url in [
            "http://muse.ai/",
            "https://192.168.1.1/",
            "intent://x#Intent;end",
            "file:///etc/hosts",
            "javascript:alert(1)",
            "http://127.0.0.1/",
            "https://muse.ai/__muse-deck-external/intent%3A%2F%2Fx",
            "https://muse.ai/__muse-deck-agent/idle",
        ] {
            assert_eq!(go(url), "nowhere", "{url}");
        }
    }

    #[test]
    fn an_imported_account_appears_with_its_sign_in_only_when_ready() {
        let mut phone = phone();
        let old = opened(&mut phone, "Kerja");
        let cookie = json!({
            "name": "hatch_sess", "value": "abc", "domain": ".muse.ai", "path": "/",
            "expires": NOW + 100, "secure": true, "httpOnly": true, "sameSite": "Lax"
        });
        let payload: Payload = serde_json::from_value(json!({
            "savedAt": NOW,
            "accounts": [
                { "name": "Kerja", "email": "a@contoh.id", "colorIndex": 4, "cookies": [cookie] },
                { "name": "Lain" }
            ]
        }))
        .unwrap();
        let text = accounts_file::lock(&payload, "kata sandi uji").unwrap();
        let summary = phone.show_file(accounts_file::open(&text, "kata sandi uji").unwrap(), NOW);
        assert_eq!(summary["accounts"][0]["exists"], true);
        assert_eq!(summary["accounts"][0]["login"], "ok");
        assert_eq!(summary["accounts"][1]["login"], "none");
        let plan = phone.prepare_import(&[0], NOW).unwrap();
        assert_eq!(phone.saved.accounts.len(), 1);
        let id = plan[0]["id"].as_str().unwrap();
        assert!(plan[0]["cookies"][0][1]
            .as_str()
            .unwrap()
            .starts_with("hatch_sess=abc; Path=/; Max-Age=100; Domain=muse.ai; Secure"));
        let ready = json!([[0, id]]).to_string();
        phone
            .finish_import(&ready, &mut Effects::default())
            .unwrap();
        let state = phone.state(NOW);
        assert_eq!(state["accounts"][1]["name"], "Kerja (cadangan)");
        assert_eq!(state["accounts"][1]["colorIndex"], 4);
        assert_eq!(state["activeId"], json!(old));
    }

    #[test]
    fn a_broken_list_is_an_error_and_stays_on_the_phone() {
        let phone = phone();
        std::fs::write(&phone.path, "{ rusak").unwrap();
        assert!(Phone::load(phone.path.parent().unwrap(), None).is_err());
        assert_eq!(std::fs::read_to_string(&phone.path).unwrap(), "{ rusak");
    }

    #[test]
    fn deleting_moves_on_to_another_account() {
        let mut phone = phone();
        let first = opened(&mut phone, "Satu");
        let second = opened(&mut phone, "Dua");
        let answer = phone.delete(&second, &mut Effects::default()).unwrap();
        assert_eq!(answer["next"], json!(first));
        assert_eq!(phone.live, None);
        let answer = phone.delete(&first, &mut Effects::default()).unwrap();
        assert_eq!(answer["next"], Value::Null);
    }
}
