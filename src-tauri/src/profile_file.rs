//! "Backup profil" on the desktop: the four commands, and reading and
//! writing the cookie file of an account. What the file looks like
//! and what may be in it: `muse_core::accounts_file`.

use crate::store::{self, State};
use crate::{
    emit_state, now_secs, read_text_capped, record_activity, snapshot, AppState, Snapshot,
};
use muse_core::accounts_file::{self, Cookie, Login, Payload, SameSite, SavedAccount, Summary};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

const LOCKED: &str = "Muse-All-In-One sedang terkunci.";
/// WebKit's cookie file inside an account folder.
const JAR: &str = "cookies";
const JAR_MAX: usize = 4 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    path: String,
    accounts: usize,
    /// In the file, but not signed in at the moment.
    without_login: Vec<String>,
}

fn refuse_while_locked(app: &AppHandle) -> Result<(), String> {
    if *app.state::<AppState>().locked.lock().unwrap() {
        return Err(LOCKED.to_string());
    }
    Ok(())
}

#[tauri::command]
pub async fn export_accounts(
    app: AppHandle,
    account_ids: Vec<String>,
    password: String,
) -> Result<Option<Report>, String> {
    refuse_while_locked(&app)?;
    accounts_file::check_password(&password)?;
    let chosen: Vec<(store::Account, PathBuf)> = {
        let state = app.state::<AppState>();
        let store = state.store.lock().unwrap();
        store
            .state
            .accounts
            .iter()
            .filter(|a| account_ids.contains(&a.id))
            .map(|a| (a.clone(), store.account_data_dir(&a.id).join(JAR)))
            .collect()
    };
    if chosen.is_empty() {
        return Err("Pilih paling sedikit satu akun.".to_string());
    }
    let (text, accounts, without_login) = tauri::async_runtime::spawn_blocking(move || {
        let now = now_secs();
        let payload = Payload {
            saved_at: now,
            accounts: chosen
                .iter()
                .map(|(account, jar)| {
                    Ok(SavedAccount {
                        name: account.name.clone(),
                        email: account.email.clone(),
                        color_index: account.color_index,
                        last_url: account
                            .last_url
                            .clone()
                            .filter(|url| accounts_file::is_muse_page(url)),
                        cookies: read_jar(jar)
                            .map_err(|e| {
                                format!("Login akun {} tidak bisa dibaca: {e}", account.name)
                            })?
                            .into_iter()
                            .filter(|cookie| cookie.is_wanted(now))
                            .collect(),
                    })
                })
                .collect::<Result<_, String>>()?,
        };
        let without_login: Vec<String> = payload
            .accounts
            .iter()
            .filter(|a| accounts_file::login_of(&a.cookies, now) != Login::Ok)
            .map(|a| a.name.clone())
            .collect();
        let text = accounts_file::lock(&payload, &password)?;
        Ok::<_, String>((text, payload.accounts.len(), without_login))
    })
    .await
    .map_err(|e| e.to_string())??;

    let (tx, rx) = std::sync::mpsc::channel::<Option<PathBuf>>();
    let mut builder = app
        .dialog()
        .file()
        .set_title("Simpan backup profil")
        .set_file_name("akun-muse-all-in-one.json")
        .add_filter("Backup profil Muse-All-In-One", &["json"]);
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
    store::atomic_write(&path, &text)
        .map_err(|e| format!("Backup profil tidak bisa disimpan: {e}"))?;
    Ok(Some(Report {
        path: path.to_string_lossy().to_string(),
        accounts,
        without_login,
    }))
}

#[tauri::command]
pub async fn pick_accounts_file(app: AppHandle) -> Result<Option<String>, String> {
    let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
    let mut builder = app
        .dialog()
        .file()
        .set_title("Pilih backup profil")
        .add_filter("Backup profil Muse-All-In-One", &["json"]);
    if let Some(window) = app.get_window("main") {
        builder = builder.set_parent(&window);
    }
    builder.pick_file(move |file| {
        let _ = tx.send(
            file.and_then(|f| f.into_path().ok())
                .map(|p| p.to_string_lossy().to_string()),
        );
    });
    tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(None))
        .await
        .map_err(|e| format!("Jendela pilih berkas gagal dibuka: {e}"))
}

async fn open(path: String, password: String) -> Result<Payload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let text = read_text_capped(&path, accounts_file::MAX_BYTES)
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::InvalidData => {
                    "Berkas itu bukan backup profil Muse-All-In-One.".to_string()
                }
                _ => format!("Berkas tidak bisa dibaca: {e}"),
            })?
            .ok_or("Berkas itu bukan backup profil Muse-All-In-One.")?;
        accounts_file::open(&text, &password)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What the file holds. Changes nothing.
#[tauri::command]
pub async fn read_accounts_file(
    app: AppHandle,
    path: String,
    password: String,
) -> Result<Summary, String> {
    refuse_while_locked(&app)?;
    let payload = open(path, password).await?;
    let state = app.state::<AppState>();
    let store = state.store.lock().unwrap();
    let here: Vec<(&str, Option<&str>)> = store
        .state
        .accounts
        .iter()
        .map(|a| (a.name.as_str(), a.email.as_deref()))
        .collect();
    Ok(accounts_file::summary(&payload, &here, now_secs()))
}

#[tauri::command]
pub async fn import_accounts(
    app: AppHandle,
    path: String,
    password: String,
    indexes: Vec<usize>,
) -> Result<Snapshot, String> {
    refuse_while_locked(&app)?;
    let payload = open(path, password).await?;
    // The app may have been locked while the file was opening.
    refuse_while_locked(&app)?;
    let chosen: Vec<SavedAccount> = payload
        .accounts
        .into_iter()
        .enumerate()
        .filter(|(index, _)| indexes.contains(index))
        .map(|(_, account)| account)
        .collect();
    if chosen.is_empty() {
        return Err("Pilih paling sedikit satu akun.".to_string());
    }
    let added = {
        let state = app.state::<AppState>();
        let mut store = state.store.lock().unwrap();
        let before = store.state.clone();
        let added = add(&mut store.state, &chosen);
        let now = now_secs();
        // The sign-in is in place before any page of the account can
        // open. If anything fails, nothing of it stays.
        let result = added
            .iter()
            .zip(&chosen)
            .try_for_each(|(id, account)| {
                write_jar(&store.account_data_dir(id), &account.cookies, now)
                    .map_err(|e| format!("Login akun {} tidak bisa disimpan: {e}", account.name))
            })
            .and_then(|()| store.save_state());
        if let Err(e) = result {
            for id in &added {
                let _ = std::fs::remove_dir_all(store.account_data_dir(id));
            }
            store.state = before;
            return Err(e);
        }
        added
    };
    for id in &added {
        record_activity(&app, "account-added", Some(id), "");
    }
    emit_state(&app);
    Ok(snapshot(&app))
}

/// Adds the accounts asleep, next to the ones already here. Returns
/// their new ids in the same order.
fn add(state: &mut State, chosen: &[SavedAccount]) -> Vec<String> {
    chosen
        .iter()
        .map(|saved| {
            let name = muse_core::names::imported_name(
                &saved.name,
                state.accounts.iter().map(|a| a.name.as_str()),
            );
            let id = state.push_new_account(name, None).id;
            if let Some(account) = state.accounts.last_mut() {
                account.sleeping = true;
                account.email = saved.email.clone();
                account.last_url = saved.last_url.clone();
                if let Some(color) = saved.color_index.filter(|c| *c < store::ACCOUNT_COLORS) {
                    account.color_index = Some(color);
                }
            }
            id
        })
        .collect()
}

/// WebKit rewrites this file while an account runs, so it counts only
/// when two reads agree. No file means never signed in.
fn read_jar(path: &Path) -> std::io::Result<Vec<Cookie>> {
    let read = || match read_text_capped(&path.to_string_lossy(), JAR_MAX) {
        Ok(Some(text)) => Ok(text),
        Ok(None) => Err(std::io::Error::other("berkasnya terlalu besar")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e),
    };
    let mut text = read()?;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(60));
        let again = read()?;
        if again == text {
            return Ok(parse_jar(&text));
        }
        text = again;
    }
    Err(std::io::Error::other("sedang dipakai, coba lagi sebentar"))
}

/// One cookie per line: domain, whole-domain, path, secure, expiry,
/// name, value, same-site, with tabs in between.
fn parse_jar(text: &str) -> Vec<Cookie> {
    text.lines()
        .filter_map(|line| {
            let (http_only, line) = match line.strip_prefix("#HttpOnly_") {
                Some(rest) => (true, rest),
                None if line.starts_with('#') => return None,
                None => (false, line),
            };
            let parts: Vec<&str> = line.split('\t').collect();
            let [domain, _, path, secure, expires, name, value, ref rest @ ..] = parts[..] else {
                return None;
            };
            Some(Cookie {
                name: name.to_string(),
                value: value.to_string(),
                domain: domain.to_string(),
                path: path.to_string(),
                expires: expires.parse().ok()?,
                secure: secure == "TRUE",
                http_only,
                same_site: match rest.first() {
                    Some(&"Strict") => Some(SameSite::Strict),
                    Some(&"Lax") => Some(SameSite::Lax),
                    Some(&"None") => Some(SameSite::None),
                    _ => None,
                },
            })
        })
        .collect()
}

fn write_jar(dir: &Path, cookies: &[Cookie], now: u64) -> std::io::Result<()> {
    let flag = |on: bool| if on { "TRUE" } else { "FALSE" };
    let text: String = cookies
        .iter()
        .filter(|cookie| cookie.is_wanted(now))
        .map(|c| {
            format!(
                "{}{}\t{}\t{}\t{}\t{}\t{}\t{}{}\n",
                if c.http_only { "#HttpOnly_" } else { "" },
                c.domain,
                flag(c.domain.starts_with('.')),
                c.path,
                flag(c.secure),
                c.expires,
                c.name,
                c.value,
                match c.same_site {
                    Some(SameSite::Strict) => "\tStrict",
                    Some(SameSite::Lax) => "\tLax",
                    Some(SameSite::None) => "\tNone",
                    None => "",
                },
            )
        })
        .collect();
    if text.is_empty() {
        return Ok(());
    }
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)?;
    store::atomic_write(&dir.join(JAR), &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;
    const TEXT: &str = "# HTTP Cookie File\n\n\
        #HttpOnly_.muse.ai\tTRUE\t/\tTRUE\t1800009000\thatch_sess\tabc=1\tLax\n\
        #HttpOnly_muse.ai\tFALSE\t/\tTRUE\t1800009000\t__Host-hatch_one_tap\tx\tStrict\n\
        .muse.ai\tTRUE\t/\tTRUE\t1800009000\ttheme\tdark\n\
        .google.com\tTRUE\t/\tTRUE\t1800009000\tSID\tg\tNone\n\
        .muse.ai\tTRUE\t/\tTRUE\t1700000000\told\tx\tLax\n\
        broken line\n";

    #[test]
    fn a_jar_comes_back_the_way_webkit_wrote_it() {
        let dir = std::env::temp_dir().join(format!("muse-aio-test-{}", uuid::Uuid::new_v4()));
        write_jar(&dir, &parse_jar(TEXT), NOW).unwrap();
        let written = std::fs::read_to_string(dir.join(JAR)).unwrap();
        // Same lines, minus the other site, the expired one, and the rest.
        let expected: String = TEXT
            .split_inclusive('\n')
            .filter(|l| l.contains("hatch_sess") || l.contains("one_tap") || l.contains("theme"))
            .collect();
        assert_eq!(written, expected);
        assert_eq!(read_jar(&dir.join(JAR)).unwrap().len(), 3);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!((mode(&dir), mode(&dir.join(JAR))), (0o700, 0o600));
        }
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(read_jar(&dir.join(JAR)).unwrap().is_empty());
    }

    #[test]
    fn imported_accounts_join_and_change_nothing_else() {
        let mut state = State::default();
        let old = state.push_new_account("Kerja".into(), Some(5));
        state.active_account_id = Some(old.id.clone());
        let saved = SavedAccount {
            name: "Kerja".into(),
            email: Some("a@contoh.id".into()),
            color_index: Some(7),
            last_url: Some("https://muse.ai/thread/1".into()),
            cookies: vec![],
        };
        let other = SavedAccount {
            color_index: Some(200),
            ..saved.clone()
        };
        let ids = add(&mut state, &[saved, other]);
        assert_eq!(ids.len(), 2);
        assert_eq!(state.active_account_id, Some(old.id.clone()));
        let of = |id: &str| state.accounts.iter().find(|a| a.id == id).unwrap();
        assert_eq!(of(&old.id).name, "Kerja");
        assert!(!of(&old.id).sleeping);
        let new = of(&ids[0]);
        assert_eq!(new.name, "Kerja (cadangan)");
        assert_eq!((new.sleeping, new.color_index), (true, Some(7)));
        assert!(!new.auto_approve.enabled);
        assert_eq!(of(&ids[1]).name, "Kerja (cadangan 2)");
        assert!(of(&ids[1]).color_index.unwrap() < store::ACCOUNT_COLORS);
    }
}
