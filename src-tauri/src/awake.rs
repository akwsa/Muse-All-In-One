//! Which accounts run and which sleep. A sleeping account has no page
//! and uses no memory; its browser profile, and so its login, stays on
//! disk. At most `max_awake_accounts` run at once.
//!
//! The app itself only puts an account to sleep when it is not pinned
//! and not busy, the one opened longest ago first.

use crate::store::State;
use std::collections::HashSet;

/// UI code: no room, and nothing the app may put to sleep on its own.
pub const LIMIT_REACHED: &str = "awake-limit";
pub const MAX_LIMIT: u32 = 50;

pub fn default_limit() -> u32 {
    5
}

pub fn clamp(limit: u32) -> u32 {
    limit.clamp(1, MAX_LIMIT)
}

/// Running accounts the app may put to sleep, best choice first.
fn candidates(state: &State, keep: Option<&str>, busy: &HashSet<String>) -> Vec<String> {
    let active = state.active_account_id.as_deref();
    let mut found: Vec<_> = state
        .accounts
        .iter()
        .filter(|a| {
            !a.sleeping && !a.pinned && !busy.contains(&a.id) && Some(a.id.as_str()) != keep
        })
        .collect();
    // The account on screen goes last, even when times are equal.
    found.sort_by_key(|a| (Some(a.id.as_str()) == active, a.last_active_at.unwrap_or(0)));
    found.iter().map(|a| a.id.clone()).collect()
}

fn running(state: &State) -> usize {
    state.accounts.iter().filter(|a| !a.sleeping).count()
}

fn put_to_sleep(state: &mut State, ids: &[String]) {
    for account in &mut state.accounts {
        if ids.contains(&account.id) {
            account.sleeping = true;
        }
    }
}

/// Make room for one more running account: `opening` (a sleeping one)
/// or a new one. Returns the accounts now marked as sleeping. When the
/// rules leave no room nothing changes.
pub fn make_room(
    state: &mut State,
    opening: Option<&str>,
    busy: &HashSet<String>,
) -> Result<Vec<String>, String> {
    let needed = (running(state) + 1).saturating_sub(state.max_awake_accounts as usize);
    let mut ids = candidates(state, opening, busy);
    if ids.len() < needed {
        return Err(LIMIT_REACHED.to_string());
    }
    ids.truncate(needed);
    put_to_sleep(state, &ids);
    Ok(ids)
}

/// Get back under the limit as far as the rules allow, keeping the
/// open account running. Returns the accounts now marked as sleeping.
pub fn trim(state: &mut State, busy: &HashSet<String>) -> Vec<String> {
    let excess = running(state).saturating_sub(state.max_awake_accounts as usize);
    let active = state.active_account_id.clone();
    let mut ids = candidates(state, active.as_deref(), busy);
    ids.truncate(excess);
    put_to_sleep(state, &ids);
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Accounts a, b, c… opened in that order; the last one is open.
    fn state(count: usize, limit: u32) -> State {
        let accounts: Vec<_> = (0..count)
            .map(|i| {
                serde_json::json!({
                    "id": ((b'a' + i as u8) as char).to_string(),
                    "name": "x",
                    "profileId": "p",
                    "lastUrl": null,
                    "lastActiveAt": 100 + i,
                })
            })
            .collect();
        State {
            accounts: serde_json::from_value(accounts.into()).unwrap(),
            active_account_id: (count > 0).then(|| ((b'a' + count as u8 - 1) as char).to_string()),
            max_awake_accounts: limit,
            ..State::default()
        }
    }

    fn busy(ids: &[&str]) -> HashSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn sixth_account_puts_the_longest_unopened_one_to_sleep() {
        let mut s = state(4, 5);
        assert!(make_room(&mut s, None, &busy(&[])).unwrap().is_empty());
        let mut s = state(5, 5);
        assert_eq!(make_room(&mut s, None, &busy(&[])).unwrap(), ["a"]);
        assert!(s.accounts[0].sleeping);
        assert_eq!(running(&s), 4);
    }

    #[test]
    fn pinned_and_busy_accounts_are_skipped() {
        let mut s = state(5, 5);
        s.accounts[0].pinned = true;
        assert_eq!(make_room(&mut s, None, &busy(&["b"])).unwrap(), ["c"]);
    }

    #[test]
    fn open_account_is_the_last_choice() {
        let mut s = state(3, 3);
        s.active_account_id = Some("a".into());
        assert_eq!(make_room(&mut s, None, &busy(&["b"])).unwrap(), ["c"]);
        let mut s = state(1, 1);
        assert_eq!(make_room(&mut s, None, &busy(&[])).unwrap(), ["a"]);
    }

    #[test]
    fn nothing_changes_when_no_account_may_sleep() {
        let mut s = state(3, 2);
        s.accounts[2].sleeping = true;
        s.accounts[0].pinned = true;
        assert_eq!(
            make_room(&mut s, Some("c"), &busy(&["b"])),
            Err(LIMIT_REACHED.to_string())
        );
        assert_eq!(running(&s), 2);
    }

    #[test]
    fn lowering_the_limit_keeps_the_open_account_running() {
        let mut s = state(5, 2);
        s.active_account_id = Some("a".into());
        s.accounts[1].pinned = true;
        assert_eq!(trim(&mut s, &busy(&[])), ["c", "d", "e"]);
        assert_eq!(running(&s), 2);
        // Pinned accounts may leave more running than the limit.
        s.accounts[2].sleeping = false;
        s.accounts[2].pinned = true;
        assert!(trim(&mut s, &busy(&[])).is_empty());
    }

    #[test]
    fn old_state_files_get_the_default_limit() {
        let mut value = serde_json::to_value(State::default()).unwrap();
        value.as_object_mut().unwrap().remove("maxAwakeAccounts");
        let s: State = serde_json::from_value(value).unwrap();
        assert_eq!(s.max_awake_accounts, 5);
        assert_eq!((clamp(0), clamp(900)), (1, MAX_LIMIT));
    }
}
