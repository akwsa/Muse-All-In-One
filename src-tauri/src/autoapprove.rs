//! Per-account auto-approve for muse.ai approval cards.
//!
//! Off by default for every account. When the user turns it on for
//! one account (after an explicit warning), an approval card — a
//! visible Allow + Deny button pair inside one card container — is
//! clicked, except when there is a `Reason` to ask: money, sensitive
//! actions (deleting, passwords, codes, terms), joining a network,
//! and cards that cannot be read with confidence. Those surface in
//! the decision inbox.
//!
//! A sensitive or network card the user allowed there once is
//! remembered for that account, and the same request is clicked from
//! then on. Money and unreadable cards are never clicked.
//!
//! Every rule lives here in Rust, on the full card text. The page
//! script only finds cards and reports their text over the same
//! intercepted-navigation signal channel as the radar
//! (`/__muse-deck-approve/…`, muse.ai hosts only, account bound by
//! the webview closure, zero IPC for account pages). The click
//! script it evals back clicks only a card whose whole text is
//! still exactly the text that was judged.
//!
//! Detection is heuristic — muse.ai exposes no approval API and
//! its real card DOM is not yet verified against this script. A
//! card that does not match the pair/container/context rules is
//! simply left for the user, which is the safe failure mode.

use serde::{Deserialize, Serialize};
use tauri::Url;

/// Path prefix the init script navigates to; intercepted in
/// `on_navigation` and never actually loaded.
pub const SIGNAL_PREFIX: &str = "/__muse-deck-approve/";

/// Remembered cards per account (oldest dropped).
pub const ALLOWED_CAP: usize = 100;
/// Click-log cap across all accounts (oldest dropped).
pub const LOG_CAP: usize = 200;
/// Pending unknown cards kept per account.
pub const PENDING_CAP: usize = 20;
/// Card summary length kept for the inbox and the log.
pub const SUMMARY_CAP: usize = 240;
/// Longest card text that is judged. The page script reports a
/// longer card as unreadable, so nothing is ever clicked on the
/// strength of a partly seen card.
pub const TEXT_CAP: usize = 2000;
/// Signal size bound: `TEXT_CAP` characters, percent-encoded.
const QUERY_CAP: usize = 26_000;

/// The fixed action categories a card can be classified into,
/// derived from card text by `categories_for`. Only a label for the
/// user; it decides nothing. Order in `CATEGORY_RULES` is the
/// priority when several keywords appear: higher-risk
/// categories (send/post/upload/connector/device) outrank
/// download/open-site, so a mixed card never reads low-risk.
pub const CATEGORIES: &[&str] = &[
    "open-site",
    "send-email",
    "send-message",
    "post",
    "download",
    "upload",
    "connector",
    "device",
];

/// Keyword rules per category (English + Indonesian), matched with
/// `has_term` against the judged card text.
const CATEGORY_RULES: &[(&str, &[&str])] = &[
    (
        "send-email",
        &["email", "e-mail", "mail", "surel", "gmail", "outlook"],
    ),
    (
        "send-message",
        &[
            "message", "dm", "pesan", "whatsapp", "telegram", "sms", "slack", "discord", "reply",
            "replies", "balas", "membalas",
        ],
    ),
    (
        "post",
        &[
            "post",
            "publish",
            "publikasi",
            "tweet",
            "comment",
            "komentar",
            "postingan",
            "memposting",
            "mempublikasikan",
        ],
    ),
    (
        "upload",
        &[
            "upload",
            "unggah",
            "mengunggah",
            "attach",
            "attachment",
            "lampirkan",
            "lampiran",
            "melampirkan",
        ],
    ),
    (
        "connector",
        &[
            "connector",
            "konektor",
            "integration",
            "integrasi",
            "mcp",
            "plugin",
        ],
    ),
    (
        "device",
        &["device", "perangkat", "phone", "ponsel", "telepon"],
    ),
    (
        "download",
        &[
            "download",
            "unduh",
            "mengunduh",
            "save the file",
            "simpan file",
            "simpan berkas",
        ],
    ),
    (
        "open-site",
        &[
            "open",
            "visit",
            "browse",
            "buka",
            "membuka",
            "kunjungi",
            "mengunjungi",
        ],
    ),
];

/// Categories that say nothing next to a riskier one.
const LOW_RISK: &[&str] = &["open-site", "download"];

/// Words that make a card a money card. Too many matches only
/// cost the user a click; a missed one could cost money.
const MONEY_WORDS: &[&str] = &[
    // English
    "checkout",
    "check out",
    "check-out",
    "buy",
    "purchase",
    "purchasing",
    "pay",
    "payment",
    "paid",
    "payout",
    "order",
    "price",
    "pricing",
    "priced",
    "cart",
    "basket",
    "bill",
    "billing",
    "billed",
    "invoice",
    "invoicing",
    "refund",
    "subscribe",
    "subscribing",
    "subscription",
    "free trial",
    "credit card",
    "debit card",
    "gift card",
    "voucher",
    "bank",
    "transfer",
    "transferring",
    "total due",
    "amount due",
    "donate",
    "donating",
    "donation",
    "top up",
    "top-up",
    "topup",
    "booking",
    "booked",
    "book now",
    "book a",
    "book the",
    "reserve",
    "reserving",
    "reservation",
    "rent",
    "rental",
    "wallet",
    "fee",
    "cost",
    "charge",
    "charging",
    "deposit",
    "withdraw",
    "withdrawal",
    "sell",
    "selling",
    "bid",
    "auction",
    "invest",
    "investment",
    "loan",
    "crypto",
    "bitcoin",
    "ethereum",
    "usdt",
    "money",
    "cash",
    "upgrade",
    "upgrading",
    "premium",
    // Indonesian
    "beli",
    "membeli",
    "pembelian",
    "dibeli",
    "bayar",
    "membayar",
    "pembayaran",
    "dibayar",
    "harga",
    "seharga",
    "keranjang",
    "tagihan",
    "menagih",
    "langganan",
    "berlangganan",
    "pesan sekarang",
    "pesanan",
    "memesan",
    "pemesanan",
    "dipesan",
    "pesan tiket",
    "kasir",
    "transaksi",
    "bertransaksi",
    "kartu kredit",
    "kartu debit",
    "biaya",
    "donasi",
    "berdonasi",
    "isi saldo",
    "saldo",
    "isi ulang",
    "sewa",
    "menyewa",
    "penyewaan",
    "dompet",
    "tarik tunai",
    "setor",
    "jual",
    "menjual",
    "penjualan",
    "lelang",
    "pinjam",
    "pinjaman",
    "investasi",
    "berinvestasi",
    "uang",
    "rekening",
    "uji coba gratis",
    // Services
    "paypal",
    "stripe",
    "gopay",
    "ovo",
    "dana",
    "qris",
    "shopeepay",
    "venmo",
    "apple pay",
    "google pay",
];

/// Words for actions that are hard to undo or give away access.
const SENSITIVE_WORDS: &[&str] = &[
    // English
    "delete",
    "deleting",
    "deletion",
    "erase",
    "erasing",
    "remove",
    "removing",
    "removal",
    "destroy",
    "format",
    "formatting",
    "uninstall",
    "revoke",
    "revoking",
    "wipe",
    "wiping",
    "overwrite",
    "overwriting",
    "drop table",
    "terminate",
    "terminating",
    "deactivate",
    "deactivating",
    "password",
    "passcode",
    "passkey",
    "credential",
    "secret",
    "api key",
    "access token",
    "private key",
    "recovery code",
    "backup code",
    "verification code",
    "security code",
    "one-time code",
    "one time code",
    "otp",
    "2fa",
    "two-factor",
    "pin",
    "terms",
    "agreement",
    "contract",
    "sign the",
    "signature",
    "consent",
    "identity",
    "passport",
    "social security",
    "full access",
    "admin",
    "administrator",
    "sudo",
    "root",
    // Indonesian
    "hapus",
    "menghapus",
    "penghapusan",
    "dihapus",
    "hilangkan",
    "menghilangkan",
    "musnahkan",
    "timpa",
    "menimpa",
    "copot",
    "mencopot",
    "cabut akses",
    "mencabut",
    "nonaktifkan",
    "menonaktifkan",
    "sandi",
    "kredensial",
    "rahasia",
    "kode verifikasi",
    "kode keamanan",
    "kode pemulihan",
    "kode otp",
    "syarat",
    "ketentuan",
    "perjanjian",
    "kontrak",
    "persetujuan data",
    "tanda tangan",
    "menandatangani",
    "identitas",
    "ktp",
    "paspor",
    "akses penuh",
];

/// Words for letting Muse into a network or another machine.
const NETWORK_WORDS: &[&str] = &[
    "network",
    "tailscale",
    "tailnet",
    "zerotier",
    "wireguard",
    "vpn",
    "ngrok",
    "tunnel",
    "ssh",
    "remote desktop",
    "remote access",
    "remote control",
    "jaringan",
    "terowongan",
    "akses jarak jauh",
    "kendali jarak jauh",
];

/// Per-account auto-approve settings, stored on the account.
/// Everything defaults to off/empty: a state file written before
/// this feature, or a fresh account, can never auto-click.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoApproveConfig {
    pub enabled: bool,
    /// The first-enable warning was shown and accepted. Enabling
    /// without it is refused by the command layer.
    pub warned: bool,
    /// Cards that normally ask, allowed by the user before.
    pub allowed: Vec<AllowedCard>,
}

/// One remembered card. Holds a hash and the question only: the full
/// text of a sensitive card does not belong on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowedCard {
    pub id: String,
    pub label: String,
    pub ts: u64,
}

impl AutoApproveConfig {
    /// Repair a loaded/imported config: valid entries only,
    /// deduplicated, capped. `force_off` is for backup import —
    /// a crafted backup must not switch clicking on or bring its own
    /// remembered cards.
    pub fn sanitized(mut self, force_off: bool) -> Self {
        if force_off {
            return Self::default();
        }
        for card in std::mem::take(&mut self.allowed) {
            if card.id.len() == 64 && card.id.chars().all(|c| c.is_ascii_hexdigit()) {
                self.remember(AllowedCard {
                    label: summary_of(&card.label),
                    ..card
                });
            }
        }
        self
    }

    pub fn remember(&mut self, card: AllowedCard) {
        if self.allowed.iter().any(|a| a.id == card.id) {
            return;
        }
        self.allowed.push(card);
        if self.allowed.len() > ALLOWED_CAP {
            self.allowed.remove(0);
        }
    }
}

/// A site a card names: a bare lowercase host name with a dotted
/// suffix, no scheme/port/path, never muse.ai itself.
pub fn sanitize_site(raw: &str) -> Option<String> {
    let host = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.len() > 253 || !host.contains('.') {
        return None;
    }
    if host == "muse.ai" || host.ends_with(".muse.ai") {
        return None;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return None;
    }
    for label in &labels {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return None;
        }
    }
    // The last label must look like a TLD, not a file extension or
    // a version number the card happened to mention.
    let tld = labels[labels.len() - 1];
    if tld.len() < 2
        || !tld.chars().all(|c| c.is_ascii_alphabetic())
        || matches!(
            tld,
            "png"
                | "jpg"
                | "jpeg"
                | "gif"
                | "webp"
                | "svg"
                | "pdf"
                | "txt"
                | "md"
                | "zip"
                | "mp4"
                | "mp3"
                | "json"
                | "html"
        )
    {
        return None;
    }
    Some(host)
}

/// Exactly the muse.ai path of one chat, `/thread/<id>`. Any other
/// page (home, settings, a list) is refused.
pub fn sanitize_chat(raw: &str) -> Option<String> {
    let path = raw.trim();
    let id = path.strip_prefix("/thread/")?;
    ((8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .then(|| path.to_string())
}

/// One approval card as reported by the page script. The chat is
/// filled in by Rust from the webview's own URL, never taken from
/// the page.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CardReport {
    pub fingerprint: String,
    /// The whole card text, whitespace collapsed by the page.
    #[serde(default)]
    pub text: String,
    /// False when the page script could not pin the card down: the
    /// text was too long, or the only allow button is a permanent
    /// one ("Always allow").
    #[serde(default)]
    pub clear: bool,
}

impl CardReport {
    pub fn sanitized(mut self) -> Option<Self> {
        if !valid_fingerprint(&self.fingerprint) || self.text.trim().is_empty() {
            return None;
        }
        if self.text.chars().count() > TEXT_CAP {
            self.text = self.text.chars().take(TEXT_CAP).collect();
            self.clear = false;
        }
        Some(self)
    }
}

fn valid_fingerprint(raw: &str) -> bool {
    !raw.is_empty() && raw.len() <= 32 && raw.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Why a card is not clicked without asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    Payment,
    Sensitive,
    Network,
    Unclear,
}

/// Everything the rules derive from one card's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub sites: Vec<String>,
    pub categories: Vec<&'static str>,
    pub reason: Option<Reason>,
    /// Identifies "the same request" for the cards the user may allow
    /// from the app. None for money and unreadable cards: those are
    /// answered on Muse's own page every time.
    pub same: Option<String>,
}

pub fn judge(card: &CardReport) -> Verdict {
    let text = judged_text(&card.text);
    let has = |words: &[&str]| words.iter().any(|w| has_term(&text, w));
    let reason = if is_money_text(&text) {
        Some(Reason::Payment)
    } else if !card.clear || has_foreign_letters(&text) {
        Some(Reason::Unclear)
    } else if has(SENSITIVE_WORDS) {
        Some(Reason::Sensitive)
    } else if has(NETWORK_WORDS) {
        Some(Reason::Network)
    } else {
        None
    };
    let sites = sites_in(&text);
    Verdict {
        same: same_request(&text, &sites, reason),
        categories: categories_for(&text),
        sites,
        reason,
    }
}

/// Muse words the explanation on a card differently every time. For a
/// network card the question and the named sites are enough, as long
/// as the question itself is about the network. A sensitive card has
/// to match to the letter: what gets deleted may only be in the rest.
fn same_request(text: &str, sites: &[String], reason: Option<Reason>) -> Option<String> {
    use sha2::Digest;
    let question = text.split_inclusive('?').next().unwrap_or(text);
    let request = match reason? {
        Reason::Network if NETWORK_WORDS.iter().any(|w| has_term(question, w)) => {
            format!("network\n{question}\n{}", sites.join(" "))
        }
        Reason::Network | Reason::Sensitive => format!("exact\n{text}"),
        Reason::Payment | Reason::Unclear => return None,
    };
    let digest = sha2::Sha256::digest(request.as_bytes());
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// Lowercase, single-spaced, and without invisible characters or
/// combining marks, which could split a word the rules look for.
fn judged_text(raw: &str) -> String {
    raw.chars()
        .filter(|c| !is_invisible(*c) && !matches!(*c, '\u{300}'..='\u{36f}'))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Characters nobody sees, some of which reorder the text around
/// them: what the user reads must be what the card says.
fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{180e}' | '\u{feff}'
        | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}')
}

/// Letters or digits outside the Latin alphabet: another language,
/// or look-alikes. The word lists cannot read either.
fn has_foreign_letters(text: &str) -> bool {
    text.chars().any(|c| {
        c.is_alphanumeric()
            && !c.is_ascii()
            && !matches!(c, '\u{c0}'..='\u{24f}' | '\u{1e00}'..='\u{1eff}')
    })
}

/// Every distinct site the text names, in order.
fn sites_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for site in address_parts(text).filter_map(sanitize_site) {
        if !out.contains(&site) {
            out.push(site);
        }
    }
    out
}

/// The text cut into words and host-like parts.
fn address_parts(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
        .map(|part| part.trim_matches(['.', '-']))
        .filter(|part| !part.is_empty())
}

/// The action categories a card asks for. Sending, posting,
/// uploading and so on hide the low-risk ones.
fn categories_for(text: &str) -> Vec<&'static str> {
    let text = &without_chat_title(text);
    // Addresses are not actions: "mail" in mail.example.com.
    let words = address_parts(text)
        .filter(|part| sites_in(part).is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let found: Vec<&'static str> = CATEGORY_RULES
        .iter()
        .filter(|(_, terms)| terms.iter().any(|t| has_term(&words, t)))
        .map(|(category, _)| *category)
        .collect();
    let risky: Vec<&'static str> = found
        .iter()
        .copied()
        .filter(|c| !LOW_RISK.contains(c))
        .collect();
    if !risky.is_empty() {
        return risky;
    }
    // Downloading covers opening the page it comes from.
    found.into_iter().take(1).collect()
}

/// Muse names the chat a card comes from. Its title is not an action.
fn without_chat_title(text: &str) -> String {
    const INTRO: &str = "this task comes from the side chat ";
    let Some((before, rest)) = text.split_once(INTRO) else {
        return text.to_string();
    };
    let quote = |c: char| matches!(c, '"' | '\u{201c}' | '\u{201d}');
    match rest.strip_prefix(quote).and_then(|r| r.split_once(quote)) {
        Some((_, after)) => format!("{before}{after}"),
        None => text.to_string(),
    }
}

fn is_money_text(text: &str) -> bool {
    // Phrases that contain a word without meaning money.
    let text = text
        .replace("in order to", " ")
        .replace("pay attention", " ");
    MONEY_WORDS.iter().any(|w| has_term(&text, w)) || has_currency_amount(&text)
}

/// `Rp 50.000`, `US$12`, `12 USD`, `9,99 €`, `50rb`, `2 juta`.
fn has_currency_amount(text: &str) -> bool {
    const SIGNS: &[char] = &['$', '€', '£', '¥', '₹', '₩', '₿'];
    const CODES: &[&str] = &[
        "rp", "idr", "usd", "eur", "gbp", "jpy", "sgd", "myr", "rm", "aud", "cad", "cny", "inr",
    ];
    const UNITS: &[&str] = &[
        "rb", "ribu", "jt", "juta", "miliar", "rupiah", "dollar", "dolar", "euro", "pound", "yen",
        "ringgit", "buck", "cent",
    ];
    if text.contains(SIGNS) {
        return true;
    }
    // Split "50rb" and "rp50.000" into a number and a word.
    let mut tokens: Vec<String> = Vec::new();
    let mut last_digit = None;
    for c in text.chars() {
        if !c.is_ascii_alphanumeric() {
            // Keep "50.000" one number, everything else splits.
            if !(matches!(c, '.' | ',') && last_digit == Some(true)) {
                last_digit = None;
            }
            continue;
        }
        let digit = c.is_ascii_digit();
        if last_digit == Some(digit) {
            tokens.last_mut().expect("started").push(c);
        } else {
            tokens.push(c.to_string());
        }
        last_digit = Some(digit);
    }
    let number = |t: &String| t.starts_with(|c: char| c.is_ascii_digit());
    let unit = |t: &String| UNITS.contains(&t.strip_suffix('s').unwrap_or(t));
    tokens.windows(2).any(|pair| {
        (CODES.contains(&pair[0].as_str()) && number(&pair[1]))
            || (number(&pair[0]) && (CODES.contains(&pair[1].as_str()) || unit(&pair[1])))
    })
}

/// Whether the lowercased text has the term as a whole word, also
/// with a common English or Indonesian ending ("orders",
/// "belikan"). "buyer" does not match "buy".
fn has_term(text: &str, term: &str) -> bool {
    const ENDINGS: &[&str] = &["s", "es", "ed", "ing", "an", "kan", "nya", "lah"];
    let bytes = text.as_bytes();
    text.match_indices(term).any(|(start, _)| {
        if start > 0 && bytes[start - 1].is_ascii_alphanumeric() {
            return false;
        }
        let rest = &text[start + term.len()..];
        let ending = rest
            .find(|c: char| !c.is_ascii_alphanumeric())
            .map_or(rest, |end| &rest[..end]);
        ending.is_empty() || ENDINGS.contains(&ending)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchedBy {
    /// Nothing on the card needs asking.
    Auto,
    /// The user allowed the same request before.
    Same,
    /// The user read this card in the app and allowed it.
    You,
}

impl MatchedBy {
    pub fn as_str(&self) -> &'static str {
        match self {
            MatchedBy::Auto => "auto",
            MatchedBy::Same => "same",
            MatchedBy::You => "once",
        }
    }
}

/// The whole decision, pure and unit-tested: Some = click Allow
/// once, None = ask the user. The caller checks the live gates first
/// (account awake, app unlocked, route allowed).
pub fn decide(config: &AutoApproveConfig, card: &Verdict) -> Option<MatchedBy> {
    if !config.enabled {
        return None;
    }
    if card.reason.is_none() {
        return Some(MatchedBy::Auto);
    }
    let same = card.same.as_ref()?;
    config
        .allowed
        .iter()
        .any(|a| a.id == *same)
        .then_some(MatchedBy::Same)
}

/// A card waiting in the decision inbox. Memory only: after a
/// restart the page re-reports cards that are still on screen.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingCard {
    pub account_id: String,
    pub fingerprint: String,
    pub sites: Vec<String>,
    pub category: Option<String>,
    pub chat: String,
    pub summary: String,
    /// The whole card text, for the user who allows it from here.
    pub text: String,
    pub reason: Option<Reason>,
    /// The user may allow it from the app. Otherwise only on Muse's
    /// own page.
    pub can_allow: bool,
    pub first_seen: u64,
    /// The report the verdict came from, for a later re-check and
    /// for the exact-text check of the click script.
    #[serde(skip)]
    pub report: CardReport,
}

impl PendingCard {
    pub fn new(account_id: &str, report: CardReport, chat: String, now: u64) -> Self {
        let verdict = judge(&report);
        Self {
            account_id: account_id.to_string(),
            fingerprint: report.fingerprint.clone(),
            category: verdict.categories.first().map(|c| c.to_string()),
            reason: verdict.reason,
            can_allow: verdict.same.is_some(),
            sites: verdict.sites,
            chat,
            summary: summary_of(&report.text),
            text: readable_text(&report.text),
            first_seen: now,
            report,
        }
    }

    /// What the click log keeps. The text of a sensitive card does
    /// not belong on disk.
    pub fn stored_summary(&self) -> String {
        if self.reason == Some(Reason::Sensitive) {
            self.question()
        } else {
            self.summary.clone()
        }
    }

    /// The question only. On a sensitive card without words that hold
    /// digits: those may be a code or a password.
    pub fn question(&self) -> String {
        let question = self.text.split_inclusive('?').next().unwrap_or_default();
        let hide = self.reason == Some(Reason::Sensitive);
        let words: Vec<&str> = question
            .split(' ')
            .map(|w| {
                if hide && w.contains(|c: char| c.is_ascii_digit()) {
                    "•••"
                } else {
                    w
                }
            })
            .collect();
        summary_of(&words.join(" "))
    }
}

fn readable_text(text: &str) -> String {
    text.chars()
        .filter(|c| !is_invisible(*c))
        .collect::<String>()
        .split(|c: char| c.is_control() || c.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn summary_of(text: &str) -> String {
    readable_text(text).chars().take(SUMMARY_CAP).collect()
}

/// May this waiting card be clicked because the user allowed it by
/// hand? `seen` is the text the user was shown: only that very card
/// counts.
pub fn may_allow(card: &PendingCard, seen: &str) -> bool {
    card.can_allow && judge(&card.report).same.is_some() && card.text == seen
}

/// One auto-click, recorded after the page confirms the click.
/// Stored locally, capped at `LOG_CAP`, viewable and clearable
/// in the account sheet.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub ts: u64,
    pub account_id: String,
    #[serde(default)]
    pub site: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub chat: String,
    #[serde(default)]
    pub summary: String,
    /// "auto" | "same" | "once"; up to 0.3.2 also "site" |
    /// "category" | "chat"
    #[serde(default)]
    pub matched_by: String,
}

impl LogEntry {
    pub fn sanitized(mut self) -> Option<Self> {
        if self.account_id.is_empty() || self.account_id.len() > 128 {
            return None;
        }
        self.site = sanitize_site(&self.site).unwrap_or_default();
        self.category = self.category.filter(|c| CATEGORIES.contains(&c.as_str()));
        self.chat = sanitize_chat(&self.chat).unwrap_or_default();
        self.summary = summary_of(&self.summary);
        if !matches!(
            self.matched_by.as_str(),
            "auto" | "same" | "once" | "site" | "category" | "chat"
        ) {
            self.matched_by = String::new();
        }
        Some(self)
    }
}

/// Append to the click log, dropping the oldest beyond the cap.
pub fn push_log(log: &mut Vec<LogEntry>, entry: LogEntry) {
    log.push(entry);
    if log.len() > LOG_CAP {
        let excess = log.len() - LOG_CAP;
        log.drain(..excess);
    }
}

pub fn sanitize_log(raw: Vec<LogEntry>) -> Vec<LogEntry> {
    let mut out: Vec<LogEntry> = raw.into_iter().filter_map(LogEntry::sanitized).collect();
    if out.len() > LOG_CAP {
        let excess = out.len() - LOG_CAP;
        out.drain(..excess);
    }
    out
}

/// One signal from the page script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    Card(CardReport),
    Clicked(String),
    ClickMissed(String),
    Gone(String),
}

pub fn is_signal(url: &Url) -> bool {
    url.path().starts_with(SIGNAL_PREFIX)
}

/// Parse `/__muse-deck-approve/<kind>?d=<percent-encoded JSON>`.
/// Exact kinds only; the payload is size-bounded before decoding.
pub fn parse_signal(url: &Url) -> Option<Signal> {
    let kind = url.path().strip_prefix(SIGNAL_PREFIX)?;
    if !matches!(kind, "card" | "clicked" | "click-missed" | "gone") {
        return None;
    }
    let query = url.query()?;
    if query.len() > QUERY_CAP {
        return None;
    }
    let encoded = query.split('&').find_map(|pair| pair.strip_prefix("d="))?;
    let decoded = percent_decode(encoded)?;
    if kind == "card" {
        let card: CardReport = serde_json::from_str(&decoded).ok()?;
        card.sanitized().map(Signal::Card)
    } else {
        #[derive(Deserialize)]
        struct FingerprintOnly {
            fingerprint: String,
        }
        let parsed: FingerprintOnly = serde_json::from_str(&decoded).ok()?;
        let fp = parsed.fingerprint;
        if !valid_fingerprint(&fp) {
            return None;
        }
        Some(match kind {
            "clicked" => Signal::Clicked(fp),
            "click-missed" => Signal::ClickMissed(fp),
            _ => Signal::Gone(fp),
        })
    }
}

fn percent_decode(raw: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hex = raw.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            // No '+'-as-space: the page encodes with
            // encodeURIComponent, where a literal '+' stays '+'
            // and a space is %20.
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Page-side card finder, shared by the init and click scripts.
///
/// Rules that keep a fake or half-read card from being clicked:
/// real visible enabled buttons, an Allow + Deny pair inside one
/// bounded container with approval wording, never inside a
/// `role="log"` transcript, never the page body. The card text
/// reaches past a bare button row to the wording around it, so the
/// rules in Rust see what the user would read.
const PAGE_CORE: &str = r#"
  var ALLOW = /^(allow|approve|accept|always allow|izinkan|setujui|terima|selalu izinkan)\b/;
  var DENY = /^(deny|don.t allow|reject|decline|tolak|jangan izinkan|batalkan|batal|cancel|not now|skip|no)\b/;
  var LASTING = /\b(always|all|every|everything|forever|future|remember|session|don.t ask|selalu|semua|setiap|seterusnya|selamanya|ingat|sesi|jangan tanya)\b/;
  var ONCE = /\b(once|this time|sekali)\b/;
  var CONTEXT = /(allow|approve|permission|izinkan|izin|setujui|persetujuan)/;
  var BUTTONS = 'button, [role="button"]';
  var TEXT_CAP = 2000;

  function visible(el) {
    if (!el || el.disabled) return false;
    if (el.getAttribute && el.getAttribute('aria-disabled') === 'true') return false;
    if (!el.getClientRects || !el.getClientRects().length) return false;
    var rect = el.getBoundingClientRect();
    if (rect.width < 8 || rect.height < 8) return false;
    var style = getComputedStyle(el);
    return style.display !== 'none' && style.visibility !== 'hidden' &&
      Number(style.opacity) !== 0;
  }

  // In order and confirmed, see outbox.rs.
  function send(kind, payload) {
    window.__museDeckSignal('/__muse-deck-approve/' + kind + '?d=' +
      encodeURIComponent(JSON.stringify(payload)));
  }

  function normalize(text) {
    return (text || '').replace(/\s+/g, ' ').trim();
  }

  function shown(el) {
    return normalize(el.innerText || el.textContent || '');
  }

  // The visible text the way it is seen: a space wherever boxes or
  // gaps separate words, none inside a word or address. Null when
  // there is too much to read.
  function readable(box, withButtons) {
    var out = '';
    var budget = 1500;
    function walk(node) {
      if (--budget < 0) return;
      if (node.nodeType === 3) { out += node.nodeValue; return; }
      if (node.nodeType !== 1) return;
      if (!withButtons && node.matches(BUTTONS)) { out += ' '; return; }
      if (node.tagName === 'BR') { out += ' '; return; }
      if (node.tagName === 'IMG') { out += ' ' + (node.alt || '') + ' '; return; }
      if (/^(SCRIPT|STYLE|TEMPLATE|NOSCRIPT)$/.test(node.tagName)) return;
      var style = getComputedStyle(node);
      if (style.display === 'none') return;
      var gap = !/^(inline|contents)$/.test(style.display) ||
        parseFloat(style.marginLeft) > 0 || parseFloat(style.marginRight) > 0 ||
        parseFloat(style.paddingLeft) > 0 || parseFloat(style.paddingRight) > 0;
      if (gap) out += ' ';
      for (var child = node.firstChild; child; child = child.nextSibling) walk(child);
      if (gap) out += ' ';
    }
    walk(box);
    return budget < 0 ? null : normalize(out);
  }

  function label(el) {
    return (normalize(el.getAttribute('aria-label') || el.getAttribute('title')) ||
      shown(el)).toLowerCase();
  }

  // Both the visible and the spoken label must be a plain allow.
  function allowOnce(el) {
    var text = label(el);
    var seen = shown(el).toLowerCase();
    return ALLOW.test(text) && !LASTING.test(text) &&
      (!seen || (ALLOW.test(seen) && !LASTING.test(seen)));
  }

  function fingerprint(text) {
    var h1 = 0x811c9dc5, h2 = 0x01000193;
    var s = text.toLowerCase() + '|' + location.pathname;
    for (var i = 0; i < s.length; i++) {
      var c = s.charCodeAt(i);
      h1 = Math.imul(h1 ^ c, 0x01000193);
      h2 = Math.imul(h2 ^ (c + i), 0x85ebca6b);
    }
    function hex(n) {
      var out = (n >>> 0).toString(16);
      while (out.length < 8) out = '0' + out;
      return out;
    }
    return hex(h1) + hex(h2);
  }

  function isPage(node) {
    return !node || node === document.body || node === document.documentElement ||
      node.matches('main, [role="main"], [role="feed"], [role="log"]');
  }

  // From the smallest box around both buttons up to the whole
  // card: as long as at most one other button joins (such as
  // "Details"), the text around the pair belongs to it.
  function wholeCard(box) {
    var count = box.querySelectorAll(BUTTONS).length;
    for (var i = 0; i < 8; i++) {
      if (box.matches('dialog, [role="dialog"], [role="alertdialog"]')) break;
      var up = box.parentElement;
      if (isPage(up) || up.querySelectorAll(BUTTONS).length > count + 1) break;
      if (shown(up).length > TEXT_CAP) break;
      box = up;
    }
    return box;
  }

  function findCards() {
    var buttons = document.querySelectorAll(BUTTONS);
    var cards = [];
    var seen = [];
    for (var i = 0; i < buttons.length && i < 600 && cards.length < 5; i++) {
      var first = buttons[i];
      var text = label(first);
      if (!text || text.length > 40 || !ALLOW.test(text) || !visible(first)) continue;
      if (first.closest('[role="log"]')) continue;
      var box = first.parentElement;
      var pair = null;
      for (var depth = 0; !isPage(box) && depth < 10; depth++) {
        pair = Array.prototype.slice.call(box.querySelectorAll(BUTTONS));
        if (pair.length > 8) { pair = null; break; }
        if (pair.some(function (b) {
          var t = label(b);
          return t.length <= 40 && DENY.test(t) && visible(b);
        })) break;
        pair = null;
        box = box.parentElement;
      }
      if (!pair) continue;
      box = wholeCard(box);
      if (seen.indexOf(box) >= 0) continue;
      seen.push(box);
      var read = readable(box, true);
      var cardText = read === null ? shown(box) : read;
      if (!CONTEXT.test(cardText.toLowerCase())) continue;
      // What is left without the buttons must say something.
      var wording = readable(box, false) || '';
      var allows = pair.filter(function (b) {
        return visible(b) && label(b).length <= 40 && allowOnce(b);
      });
      var single = allows.filter(function (b) { return ONCE.test(label(b)); });
      var target = single.length ? single[0] : allows[0];
      cards.push({
        // Two different plain allows without a "once": ambiguous.
        allowBtn: target,
        clear: !!target && (single.length === 1 || allows.length === 1) &&
          wording.length >= 8 && read !== null && cardText.length <= TEXT_CAP,
        text: cardText.slice(0, TEXT_CAP),
        fingerprint: fingerprint(cardText)
      });
    }
    return cards;
  }
"#;

/// Init script for account webviews (never sign-in popups).
/// `enabled_seed` is baked at webview creation; the live value
/// lives in localStorage and is force-written by `update_script`
/// on every toggle, because webviews outlive setting changes.
/// The flag only gates scanning/reporting — Rust re-checks the
/// stored setting before any click, so a forged flag is inert.
pub fn init_script(enabled_seed: bool, allow_loopback: bool) -> String {
    let loopback_check = if allow_loopback {
        " || host === '127.0.0.1' || host === 'localhost'"
    } else {
        ""
    };
    format!(
        r#"(function () {{
  var host = location.hostname.toLowerCase();
  if (!(host === 'muse.ai' || host.endsWith('.muse.ai'){loopback_check})) return;
  var seed = {enabled_seed};
  try {{
    if (localStorage.getItem('__museDeckAutoApprove') === null) {{
      localStorage.setItem('__museDeckAutoApprove', seed ? '1' : '0');
    }}
  }} catch (e) {{}}
  if (window.__museDeckAutoApproveInstalled) return;
  window.__museDeckAutoApproveInstalled = true;
  window.__museDeckAutoApproveClicked = window.__museDeckAutoApproveClicked || {{}};
{PAGE_CORE}
  function enabled() {{
    try {{
      return localStorage.getItem('__museDeckAutoApprove') === '1';
    }} catch (e) {{
      return false;
    }}
  }}


  var lastSentAt = {{}};
  var present = {{}};

  function scan() {{
    if (!enabled()) {{
      present = {{}};
      // Switched on again: a card still waiting is news again.
      lastSentAt = {{}};
      return;
    }}
    if (document.readyState !== 'complete') return;
    var cards;
    try {{ cards = findCards(); }} catch (e) {{ return; }}
    var now = Date.now();
    var stillPresent = {{}};
    for (var i = 0; i < cards.length; i++) {{
      var card = cards[i];
      stillPresent[card.fingerprint] = true;
      // Still here long after the click: the click did nothing, so
      // report it again and let the user see it.
      var clickedAt = window.__museDeckAutoApproveClicked[card.fingerprint];
      if (clickedAt && now - clickedAt < 15000) continue;
      var last = lastSentAt[card.fingerprint] || 0;
      // Re-report a card that is still waiting every 20s, so a
      // toggle, unlock, or route restore takes effect
      // without a page reload. Rust deduplicates.
      if (now - last < 20000) continue;
      lastSentAt[card.fingerprint] = now;
      send('card', {{
        fingerprint: card.fingerprint,
        text: card.text,
        clear: card.clear
      }});
    }}
    for (var fp in present) {{
      if (stillPresent[fp]) continue;
      // The same question asked again later is a new card.
      delete window.__museDeckAutoApproveClicked[fp];
      delete lastSentAt[fp];
      send('gone', {{ fingerprint: fp }});
    }}
    present = stillPresent;
  }}

  window.__museDeckAutoApproveScan = scan;
  setInterval(scan, 1500);
  setTimeout(scan, 800);
}})();
"#
    )
}

/// Push a toggle into a loaded page without
/// recreating the webview: force-write the flag, then scan now
/// so a waiting card proceeds immediately.
pub fn update_script(enabled: bool, allow_loopback: bool) -> String {
    let loopback_check = if allow_loopback {
        " || h === '127.0.0.1' || h === 'localhost'"
    } else {
        ""
    };
    let value = if enabled { "1" } else { "0" };
    format!(
        "try {{ var h = location.hostname.toLowerCase(); \
         if (h === 'muse.ai' || h.endsWith('.muse.ai'){loopback_check}) {{ \
           localStorage.setItem('__museDeckAutoApprove', '{value}'); \
           if (window.__museDeckAutoApproveScan) window.__museDeckAutoApproveScan(); \
         }} }} catch (e) {{}}"
    )
}

/// Click script eval'd by Rust after `decide`. It
/// re-finds the card by fingerprint and clicks its one-time allow
/// button once, only while the whole card text is exactly the text
/// that was judged. A card that changed or vanished is a miss,
/// never a guess.
pub fn click_script(card: &CardReport, allow_loopback: bool) -> String {
    let loopback_check = if allow_loopback {
        " || host === '127.0.0.1' || host === 'localhost'"
    } else {
        ""
    };
    let fp_json = js_string(&card.fingerprint);
    let text_json = js_string(&card.text);
    format!(
        r#"(function () {{
  var host = location.hostname.toLowerCase();
  if (!(host === 'muse.ai' || host.endsWith('.muse.ai'){loopback_check})) return;
  window.__museDeckAutoApproveClicked = window.__museDeckAutoApproveClicked || {{}};
{PAGE_CORE}
  var target = {fp_json};
  var judged = {text_json};
  if (window.__museDeckAutoApproveClicked[target]) return;
  var cards;
  try {{ cards = findCards(); }} catch (e) {{ return; }}
  for (var i = 0; i < cards.length; i++) {{
    var card = cards[i];
    if (card.fingerprint !== target) continue;
    if (!card.clear || card.text !== judged) break;
    window.__museDeckAutoApproveClicked[target] = Date.now();
    card.allowBtn.click();
    send('clicked', {{ fingerprint: target }});
    return;
  }}
  send('click-missed', {{ fingerprint: target }});
}})();
"#
    )
}

/// A JSON string literal that is also safe inside a script.
fn js_string(value: &str) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|_| "\"\"".into())
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: &str = "/thread/abc-12345";

    fn on() -> AutoApproveConfig {
        AutoApproveConfig {
            enabled: true,
            warned: true,
            ..Default::default()
        }
    }

    fn pending(text: &str) -> PendingCard {
        PendingCard::new("a", report(text), String::new(), 1)
    }

    /// The config after the user allowed this card in the app.
    fn after_allowing(text: &str) -> AutoApproveConfig {
        let mut config = on();
        if let Some(id) = judge(&report(text)).same {
            config.remember(AllowedCard {
                id,
                label: pending(text).question(),
                ts: 1,
            });
        }
        config
    }

    fn report(text: &str) -> CardReport {
        CardReport {
            fingerprint: "abc123".into(),
            text: text.into(),
            clear: true,
        }
        .sanitized()
        .unwrap()
    }

    fn click(config: &AutoApproveConfig, text: &str) -> Option<MatchedBy> {
        decide(config, &judge(&report(text)))
    }

    #[test]
    fn default_is_fully_off() {
        let config = AutoApproveConfig::default();
        assert!(!config.enabled && !config.warned);
        let text = "Allow Muse to join a VPN? Allow Deny";
        let off = AutoApproveConfig {
            enabled: false,
            ..after_allowing(text)
        };
        for config in [config, off] {
            assert_eq!(click(&config, "Allow Muse to open example.com?"), None);
            assert_eq!(click(&config, text), None);
        }
    }

    #[test]
    fn everything_without_a_reason_to_ask_is_clicked() {
        for text in [
            "Allow Muse to open unknown.net? Allow Deny",
            "Izinkan Muse membuka https://example.com/a?b=1? Izinkan Tolak",
            "Allow Muse to send an email to Budi? Allow Deny",
            "Allow Muse to download and upload the file? Allow Deny",
            "Allow Muse to post a comment? Allow Deny",
            "Allow Muse to do something new? Allow Deny",
        ] {
            assert_eq!(click(&on(), text), Some(MatchedBy::Auto), "{text}");
        }
    }

    const TAILSCALE: &str = "Allow SigmaRoy666 to join a Tailscale network in Tailscale? SigmaRoy666 ingin menyambungkan komputer ini ke jaringan Tailscale. This task comes from the side chat \u{201c}Interpretation of OIOIOI message\u{201d}. Request Registers this device with its configured login server. Allow Always allow Deny";

    #[test]
    fn a_network_card_asks_once_then_runs() {
        let verdict = judge(&report(TAILSCALE));
        assert_eq!(verdict.reason, Some(Reason::Network));
        // Not "send-message", which is only in the chat title.
        assert_eq!(verdict.categories, ["device"]);
        assert_eq!(click(&on(), TAILSCALE), None);
        let config = after_allowing(TAILSCALE);
        assert_eq!(click(&config, TAILSCALE), Some(MatchedBy::Same));
        // Muse explains the same request in other words.
        let reworded = TAILSCALE.replace("ingin menyambungkan", "mau menghubungkan lagi");
        assert_eq!(click(&config, &reworded), Some(MatchedBy::Same));
        for other in [
            TAILSCALE.replace("in Tailscale?", "in ZeroTier?"),
            TAILSCALE.replace("Request", "Request evil.example.com"),
            TAILSCALE.replace("Request", "Request delete all files"),
            TAILSCALE.replace("Request", "Request pay $5"),
        ] {
            assert_eq!(click(&config, &other), None, "{other}");
        }
        // A question that says nothing about the network needs the
        // whole card to be the same.
        let vague = "Allow Muse to run a command? ssh one Allow Deny";
        let config = after_allowing(vague);
        assert_eq!(click(&config, vague), Some(MatchedBy::Same));
        assert_eq!(click(&config, &vague.replace("one", "two")), None);
    }

    #[test]
    fn allowing_needs_the_very_card_the_user_read() {
        let plain = pending("Allow Muse to join\u{202e} a VPN? Allow Deny");
        assert_eq!(plain.text, "Allow Muse to join a VPN? Allow Deny");
        assert!(may_allow(&plain, &plain.text));
        assert!(!may_allow(&plain, "Allow Muse to open example.com?"));
        // Longer than the summary: the user still gets all of it.
        let long = pending(&format!(
            "Allow Muse to delete: {}? Allow",
            "halo ".repeat(90)
        ));
        assert!(long.text.len() > SUMMARY_CAP && long.text.ends_with("Allow"));
        assert!(!may_allow(&long, &long.summary));
        let pay = pending("Allow Muse to pay $12 on shop.example.com? Allow Deny");
        assert!(!pay.can_allow && !may_allow(&pay, &pay.text));
        let mut stuck = pending("Allow Muse to join a VPN? Allow Deny");
        stuck.can_allow = false;
        assert!(!may_allow(&stuck, &stuck.text));
    }

    #[test]
    fn a_sensitive_card_keeps_no_secret_on_disk() {
        let card = pending("Allow Muse to enter the password hunter2? Use hunter2 Allow Deny");
        assert_eq!(
            card.stored_summary(),
            "Allow Muse to enter the password •••"
        );
        assert_eq!(
            pending(TAILSCALE).question(),
            "Allow SigmaRoy666 to join a Tailscale network in Tailscale?"
        );
        let config = after_allowing(&card.text);
        assert!(!serde_json::to_string(&config).unwrap().contains("hunter2"));
    }

    #[test]
    fn money_is_never_clicked() {
        for text in [
            "Allow Muse to complete checkout on example.com?",
            "Allow Muse to buy this item?",
            "Allow Muse to pay for it?",
            "Allow Muse to place 2 orders?",
            "Allow Muse to download the invoices from example.com?",
            "Allow Muse to subscribe on example.com?",
            "Allow Muse to start a free trial?",
            "Allow Muse to donate on example.com?",
            "Allow Muse to finish the booking on example.com?",
            "Allow Muse to open paypal.com?",
            "Allow Muse to open example.com/checkout?",
            "Allow Muse to open example.com for $12?",
            "Allow Muse to open example.com for US$12?",
            "Allow Muse to open example.com for 12 USD?",
            "Allow Muse to open example.com for 9,99 €?",
            "Allow Muse to open example.com, 10 dollars?",
            "Allow Muse to b\u{200b}uy this item?",
            "Izinkan Muse membeli barang di example.com?",
            "Izinkan Muse membelikan pulsa? Harganya nanti",
            "Izinkan Muse membayar tagihan?",
            "Izinkan Muse membuat pesanan di example.com?",
            "Izinkan Muse memesan tiket?",
            "Izinkan Muse isi saldo GoPay?",
            "Izinkan Muse berdonasi?",
            "Izinkan Muse membuka example.com, total Rp 150.000?",
            "Izinkan Muse membuka example.com, total Rp150.000?",
            "Izinkan Muse membuka example.com, 50rb?",
            "Izinkan Muse membuka example.com, 50 ribu?",
            "Izinkan Muse membuka example.com, 1,5 juta?",
        ] {
            let verdict = judge(&report(text));
            assert_eq!(verdict.reason, Some(Reason::Payment), "{text}");
            assert_eq!(click(&after_allowing(text), text), None, "{text}");
        }
    }

    #[test]
    fn sensitive_actions_ask_until_the_same_was_allowed() {
        for text in [
            "Allow Muse to delete all files on example.com?",
            "Allow Muse to remove the page?",
            "Allow Muse to enter your password on example.com?",
            "Allow Muse to read the verification code?",
            "Allow Muse to use the OTP?",
            "Allow Muse to accept the terms on example.com?",
            "Izinkan Muse menghapus semua data?",
            "Izinkan Muse hapus berkas ini?",
            "Izinkan Muse memakai kata sandi?",
            "Izinkan Muse menyetujui syarat dan ketentuan?",
        ] {
            let verdict = judge(&report(text));
            assert_eq!(verdict.reason, Some(Reason::Sensitive), "{text}");
            assert_eq!(click(&on(), text), None, "{text}");
            let config = after_allowing(text);
            assert_eq!(click(&config, text), Some(MatchedBy::Same), "{text}");
            // One word more is another request.
            assert_eq!(click(&config, &format!("{text} all")), None, "{text}");
        }
    }

    #[test]
    fn unreadable_cards_are_never_clicked() {
        let mut unclear = report("Allow Muse to open example.com? Always allow Deny");
        unclear.clear = false;
        let too_long = report(&format!(
            "Allow Muse to open example.com? {}",
            "a ".repeat(1500)
        ));
        for card in [
            unclear,
            too_long,
            report("Allow Muse to 购买 this on example.com?"),
            report("Allow Muse to b\u{443}y this on example.com?"), // Cyrillic "y"
        ] {
            let verdict = judge(&card);
            assert_eq!(verdict.reason, Some(Reason::Unclear), "{card:?}");
            assert!(verdict.same.is_none() && decide(&on(), &verdict).is_none());
        }
    }

    #[test]
    fn a_danger_past_the_summary_still_counts() {
        let text = format!(
            "Allow Muse to open example.com? {} It will pay the bill.",
            "Muse reads the page for you. ".repeat(12)
        );
        let card = pending(&text);
        assert!(!card.summary.contains("pay"));
        assert_eq!(card.reason, Some(Reason::Payment));
    }

    #[test]
    fn harmless_words_do_not_block() {
        for text in [
            "Allow Muse to open example.com in order to read it?",
            "Allow Muse to pay attention to example.com?",
            "Allow Muse to open buyer-guide.example.com?",
            "Allow Muse to open the news feed on example.com?",
            "Allow Muse to open example.com, 3 pages?",
            "Izinkan Muse membuka situs example.com?",
        ] {
            assert_eq!(judge(&report(text)).reason, None, "{text}");
        }
    }

    #[test]
    fn categories_are_derived_from_card_text() {
        for (text, want) in [
            ("Allow Muse to open example.com?", "open-site"),
            ("Izinkan Muse membuka situs berita?", "open-site"),
            ("Allow Muse to open mail.example.com?", "open-site"),
            ("Allow Muse to send an email to the team?", "send-email"),
            ("Izinkan Muse mengirim surel?", "send-email"),
            ("Allow Muse to send a message to Budi?", "send-message"),
            ("Izinkan Muse kirim pesan ke grup?", "send-message"),
            ("Allow Muse to post this update?", "post"),
            ("Izinkan Muse posting pengumuman?", "post"),
            ("Allow Muse to open and download the file?", "download"),
            ("Izinkan Muse mengunduh berkas?", "download"),
            ("Allow Muse to upload the photo?", "upload"),
            ("Izinkan Muse unggah foto?", "upload"),
            ("Allow Muse to use this connector?", "connector"),
            ("Izinkan Muse memakai konektor ini?", "connector"),
            ("Allow Muse to access your device?", "device"),
            ("Izinkan Muse mengakses perangkat?", "device"),
        ] {
            assert_eq!(judge(&report(text)).categories, [want], "{text}");
        }
        assert!(judge(&report("Allow Muse to do something new?"))
            .categories
            .is_empty());
    }

    #[test]
    fn site_and_chat_validation() {
        assert_eq!(sanitize_site("Example.COM."), Some("example.com".into()));
        for bad in [
            "",
            "example",
            "https://example.com",
            "example.com/path",
            "example.com:8080",
            "muse.ai",
            "www.muse.ai",
            "report.pdf",
            "-bad.example.com",
            "bad..example.com",
            "exam ple.com",
        ] {
            assert_eq!(sanitize_site(bad), None, "{bad}");
        }
        assert_eq!(sanitize_chat(CHAT), Some(CHAT.into()));
        for bad in [
            "",
            "/",
            "/settings",
            "/thread",
            "/thread/",
            "/thread/short",
            "thread/abc-12345",
            "/thread/abc-12345/",
            "/thread/abc 12345",
            "/thread/abc-12345?x=1",
        ] {
            assert_eq!(sanitize_chat(bad), None, "{bad}");
        }
        for category in CATEGORIES {
            assert!(CATEGORY_RULES.iter().any(|(c, _)| c == category));
        }
    }

    #[test]
    fn sanitized_config_caps_and_force_off() {
        let entry = |id: String| AllowedCard {
            id,
            label: "x".repeat(500),
            ts: 1,
        };
        let mut raw = on();
        raw.allowed = (0..ALLOWED_CAP + 5)
            .map(|n| entry(format!("{n:064x}")))
            .collect();
        raw.allowed.push(entry("not-a-hash".into()));
        raw.allowed.push(raw.allowed[50].clone());
        let cleaned = raw.clone().sanitized(false);
        assert!(cleaned.enabled);
        assert_eq!(cleaned.allowed.len(), ALLOWED_CAP);
        assert_eq!(cleaned.allowed[0].id, format!("{:064x}", 5));
        assert_eq!(cleaned.allowed[0].label.len(), SUMMARY_CAP);
        // Backup import: nothing can arrive switched on or allowed.
        let imported = raw.sanitized(true);
        assert!(!imported.enabled && !imported.warned && imported.allowed.is_empty());
        // Written by 0.3.2: the old trust lists are simply gone.
        let old = r#"{"enabled":true,"warned":true,"trustedSites":["example.com"]}"#;
        let old: AutoApproveConfig = serde_json::from_str(old).unwrap();
        assert!(old.enabled && old.allowed.is_empty());
    }

    #[test]
    fn log_is_capped_and_sanitized() {
        let entry = LogEntry {
            ts: 1,
            account_id: "a1".into(),
            site: "muse.ai".into(),
            category: Some("everything".into()),
            chat: "/".into(),
            summary: "x".repeat(500),
            matched_by: "forged".into(),
        };
        let mut log = Vec::new();
        for ts in 0..(LOG_CAP as u64 + 5) {
            push_log(
                &mut log,
                LogEntry {
                    ts,
                    ..entry.clone()
                },
            );
        }
        assert_eq!((log.len(), log[0].ts), (LOG_CAP, 5));
        let cleaned = &sanitize_log(vec![entry])[0];
        assert_eq!((cleaned.site.as_str(), cleaned.chat.as_str()), ("", ""));
        assert_eq!(cleaned.category, None);
        assert_eq!(cleaned.summary.chars().count(), SUMMARY_CAP);
        assert_eq!(cleaned.matched_by, "");
    }

    fn signal(kind: &str, json: &str) -> Option<Signal> {
        let encoded: String = json.bytes().map(|b| format!("%{b:02X}")).collect();
        let url = format!("https://muse.ai/__muse-deck-approve/{kind}?d={encoded}");
        let url = Url::parse(&url).unwrap();
        assert!(is_signal(&url));
        parse_signal(&url)
    }

    #[test]
    fn signal_parsing_is_strict() {
        let text = "Allow C++ on example.com? ".to_string() + &"ü".repeat(1900);
        let json = serde_json::json!({"fingerprint": "abc123", "text": text, "clear": true});
        match signal("card", &json.to_string()) {
            Some(Signal::Card(card)) => assert!(card.clear && card.text == text),
            other => panic!("expected card, got {other:?}"),
        }
        // A report without the flag counts as unreadable.
        match signal("card", r#"{"fingerprint":"abc123","text":"Allow?"}"#) {
            Some(Signal::Card(card)) => assert!(!card.clear),
            other => panic!("expected card, got {other:?}"),
        }
        assert_eq!(
            signal("clicked", r#"{"fingerprint":"abc123"}"#),
            Some(Signal::Clicked("abc123".into()))
        );
        for (kind, json) in [
            ("card", "not-json"),
            ("card", r#"{"fingerprint":"abc123","text":" "}"#),
            ("enable", "{}"),
            ("clicked", r#"{"fingerprint":"a b"}"#),
        ] {
            assert_eq!(signal(kind, json), None, "{kind} {json}");
        }
        let plain = Url::parse("https://muse.ai/__muse-deck-approve/card").unwrap();
        assert_eq!(parse_signal(&plain), None);
        assert!(!is_signal(
            &Url::parse("https://muse.ai/thread/abc").unwrap()
        ));
    }

    #[test]
    fn scripts_stay_on_muse_and_carry_the_exact_text() {
        assert!(init_script(false, false).contains("var seed = false"));
        for script in [
            init_script(true, false),
            update_script(true, false),
            click_script(&report("Allow?"), false),
        ] {
            assert!(!script.contains("127.0.0.1"), "no loopback in production");
            assert!(script.contains("muse.ai"));
        }
        let click = click_script(&report("Allow \"x\"\u{2028}</script>?"), false);
        assert!(click.contains(r#"var judged = "Allow \"x\"\u2028</script>?";"#));
    }
}
