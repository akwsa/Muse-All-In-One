//! What each account page is doing, so the UI can draw a loading or
//! error screen instead of leaving a white rectangle. Memory only.

use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PageState {
    Loading,
    Ready,
    Failed,
    /// The page's own process ended. Other accounts keep running.
    Crashed,
}

#[derive(Debug, Clone)]
struct Page {
    state: PageState,
    error: Option<String>,
    /// Content arrived since the page was last opened. Until then the
    /// native page layer stays hidden: it would only cover the UI's
    /// loading or error screen with white.
    has_content: bool,
}

#[derive(Default)]
pub struct Tracker {
    pages: HashMap<String, Page>,
}

impl Tracker {
    /// The page is being opened from scratch (created or retried).
    pub fn opening(&mut self, account_id: &str) {
        self.pages.insert(
            account_id.to_string(),
            Page {
                state: PageState::Loading,
                error: None,
                has_content: false,
            },
        );
    }

    /// First bytes of a page arrived. True when the page just became
    /// showable.
    pub fn content_arrived(&mut self, account_id: &str) -> bool {
        let newly = !self.has_content(account_id);
        self.pages.insert(
            account_id.to_string(),
            Page {
                state: PageState::Loading,
                error: None,
                has_content: true,
            },
        );
        newly
    }

    /// The engine also reports "finished" right after a failure or a
    /// cancelled load, so only a page with content becomes ready.
    pub fn finished(&mut self, account_id: &str) {
        if let Some(page) = self.pages.get_mut(account_id) {
            if page.has_content && page.state == PageState::Loading {
                page.state = PageState::Ready;
            }
        }
    }

    pub fn broke(&mut self, account_id: &str, state: PageState, error: String) {
        self.pages.insert(
            account_id.to_string(),
            Page {
                state,
                error: Some(error),
                has_content: false,
            },
        );
    }

    pub fn forget(&mut self, account_id: &str) {
        self.pages.remove(account_id);
    }

    pub fn has_content(&self, account_id: &str) -> bool {
        self.pages.get(account_id).is_some_and(|p| p.has_content)
    }

    pub fn is_broken(&self, account_id: &str) -> bool {
        matches!(
            self.view(account_id).0,
            Some(PageState::Failed | PageState::Crashed)
        )
    }

    pub fn view(&self, account_id: &str) -> (Option<PageState>, Option<String>) {
        match self.pages.get(account_id) {
            Some(page) => (Some(page.state), page.error.clone()),
            None => (None, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_page_stays_failed_until_opened_again() {
        let mut t = Tracker::default();
        t.opening("a");
        assert_eq!(t.view("a"), (Some(PageState::Loading), None));
        assert!(!t.has_content("a"));
        t.broke("a", PageState::Failed, "refused".into());
        t.finished("a");
        assert_eq!(
            t.view("a"),
            (Some(PageState::Failed), Some("refused".into()))
        );
        assert!(t.is_broken("a") && !t.has_content("a"));
        t.opening("a");
        assert!(t.content_arrived("a"));
        t.finished("a");
        assert_eq!(t.view("a"), (Some(PageState::Ready), None));
    }

    #[test]
    fn reload_keeps_the_page_visible_and_a_cancelled_load_is_not_ready() {
        let mut t = Tracker::default();
        t.opening("a");
        t.finished("a"); // cancelled before anything arrived
        assert_eq!(t.view("a").0, Some(PageState::Loading));
        t.content_arrived("a");
        t.finished("a");
        assert!(!t.content_arrived("a"));
        assert!(t.has_content("a"));
        // One account breaking does not touch another.
        t.content_arrived("b");
        t.broke("a", PageState::Crashed, "crashed".into());
        assert!(t.has_content("b") && !t.is_broken("b"));
        t.forget("a");
        assert_eq!(t.view("a"), (None, None));
    }
}
