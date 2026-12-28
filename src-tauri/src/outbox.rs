//! One outgoing line for every signal an account page sends.
//!
//! Signals are intercepted navigations. A second `location.assign`
//! replaces one that has not left yet, and a page that is not on
//! screen fires many timers at the same moment, so signals sent on a
//! timer can swallow each other. The page therefore keeps them in
//! order, sends one at a time, and moves on when Rust confirms the
//! number; an unconfirmed one is sent again. Receiving the same
//! signal twice is harmless: every handler already expects repeats.

use tauri::Url;

const NUMBER: &str = "n=";

/// Must run before the scripts that send signals.
pub fn init_script() -> &'static str {
    r#"(function () {
  if (window.__museDeckSignal) return;
  var box = [];
  var next = 1;
  var sentAt = 0;
  function pump() {
    if (!box.length) return;
    sentAt = Date.now();
    var first = box[0];
    try {
      location.assign(first.path + (first.path.indexOf('?') < 0 ? '?' : '&') +
        'n=' + first.number);
    } catch (e) {}
  }
  window.__museDeckSignal = function (path) {
    if (box.length && box[box.length - 1].path === path) return;
    // Never confirmed at all: keep the newest.
    if (box.length >= 60) box.splice(1, 1);
    box.push({ path: path, number: next++ });
    if (box.length === 1) pump();
  };
  window.__museDeckSignalSeen = function (number) {
    if (!box.length || box[0].number !== number) return;
    box.shift();
    pump();
  };
  setInterval(function () {
    if (box.length && Date.now() - sentAt >= 1500) pump();
  }, 1000);
})();
"#
}

/// The number the page waits for, if this signal carries one.
pub fn number(url: &Url) -> Option<u32> {
    url.query()?
        .split('&')
        .find_map(|pair| pair.strip_prefix(NUMBER))?
        .parse()
        .ok()
}

pub fn seen_script(number: u32) -> String {
    format!("window.__museDeckSignalSeen && window.__museDeckSignalSeen({number});")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_number_is_confirmed() {
        let number = |url: &str| number(&Url::parse(url).unwrap());
        assert_eq!(
            number("https://muse.ai/__muse-deck-agent/idle?n=7"),
            Some(7)
        );
        assert_eq!(
            number("https://muse.ai/__muse-deck-approve/gone?d=%7B%7D&n=12"),
            Some(12)
        );
        assert_eq!(number("https://muse.ai/__muse-deck-agent/idle"), None);
        assert_eq!(number("https://muse.ai/x?n=1);alert(1"), None);
        // Text inside the payload is encoded, so it cannot pose as one.
        assert_eq!(number("https://muse.ai/x?d=a%26n%3D3"), None);
    }
}
