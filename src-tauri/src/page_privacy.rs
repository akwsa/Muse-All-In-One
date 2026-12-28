//! Engine-level privacy for every web page, set before its first load.
//!
//! The isolation script only covers what a page reads in JavaScript.
//! Two signals never reach it:
//!
//! - WebKitGTK looks up `dns-prefetch` names (and link targets) with
//!   the system's DNS, around the proxy. That tells the real internet
//!   provider which sites a page mentions, so it is switched off.
//! - The `Accept-Language` header comes from the engine, not from
//!   `navigator.language`, so the language is set there as well.
//!
//! wry gives no hook between "webview created" and "first load", and
//! the engine opens login windows by itself. GTK does tell us when any
//! webview is put in a window, which always happens before the load.

use gtk::glib::{self, gobject_ffi, prelude::*, translate::*};
use std::ffi::{c_uint, CStr};
use std::sync::Mutex;
use webkit2gtk::{ffi, WebContextExt, WebViewExt};

/// Engine features that reach the network around the proxy.
const OFF: &[&str] = &["LinkDNSPrefetch", "SpeculationRulesPrefetch"];

/// Language the pages present. None = the computer's own.
static LANGUAGE: Mutex<Option<String>> = Mutex::new(None);

/// Call once on the main thread, before the first webview exists.
pub fn install() {
    unsafe {
        let widget = gtk::Widget::static_type().into_glib();
        // The signal only exists once the class does. Kept for good.
        gobject_ffi::g_type_class_ref(widget);
        let signal = gobject_ffi::g_signal_lookup(c"parent-set".as_ptr(), widget);
        gobject_ffi::g_signal_add_emission_hook(
            signal,
            0,
            Some(on_parent_set),
            std::ptr::null_mut(),
            None,
        );
    }
}

unsafe extern "C" fn on_parent_set(
    _hint: *mut gobject_ffi::GSignalInvocationHint,
    count: c_uint,
    values: *const gobject_ffi::GValue,
    _data: glib::ffi::gpointer,
) -> glib::ffi::gboolean {
    if count > 0 {
        let object: Option<glib::Object> = from_glib_none(gobject_ffi::g_value_get_object(values));
        if let Some(view) = object.and_then(|o| o.downcast::<webkit2gtk::WebView>().ok()) {
            harden(&view);
            apply_language(&view);
            if let Some(context) = view.context() {
                crate::download::watch(&context);
            }
        }
    }
    glib::ffi::GTRUE // keep the hook
}

fn harden(view: &webkit2gtk::WebView) {
    let Some(settings) = WebViewExt::settings(view) else {
        return;
    };
    unsafe {
        let list = ffi::webkit_settings_get_all_features();
        for i in 0..ffi::webkit_feature_list_get_length(list) {
            let feature = ffi::webkit_feature_list_get(list, i);
            let id = CStr::from_ptr(ffi::webkit_feature_get_identifier(feature));
            if id.to_str().is_ok_and(|id| OFF.contains(&id)) {
                ffi::webkit_settings_set_feature_enabled(
                    settings.to_glib_none().0,
                    feature,
                    glib::ffi::GFALSE,
                );
            }
        }
        ffi::webkit_feature_list_unref(list);
    }
}

/// Remember the language for pages opened from now on.
pub fn set_language(language: Option<String>) {
    *LANGUAGE.lock().unwrap() = language;
}

/// Give one page the current language. Main thread only.
pub fn apply_language(view: &webkit2gtk::WebView) {
    let languages = match LANGUAGE.lock().unwrap().clone() {
        Some(language) => with_base(language),
        None => system_languages(),
    };
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    if let Some(context) = view.context() {
        context.set_preferred_languages(&languages);
    }
}

/// "en-SG" also accepts "en", the same pair the page script reports.
fn with_base(language: String) -> Vec<String> {
    match language.split_once('-') {
        Some((base, _)) => vec![language.clone(), base.to_string()],
        None => vec![language],
    }
}

/// The engine ignores an empty list, so going back to the computer's
/// language needs its real names.
fn system_languages() -> Vec<String> {
    let names: Vec<String> = glib::language_names()
        .iter()
        .filter(|name| !name.contains(['.', '@']) && name.as_str() != "C")
        .map(|name| name.replace('_', "-"))
        .collect();
    if names.is_empty() {
        vec!["en-US".to_string()]
    } else {
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_header_matches_what_the_page_reports() {
        assert_eq!(with_base("en-SG".into()), ["en-SG", "en"]);
        assert_eq!(with_base("id".into()), ["id"]);
        let system = system_languages();
        assert!(!system.is_empty());
        assert!(system.iter().all(|l| !l.contains(['_', '.'])));
    }
}
