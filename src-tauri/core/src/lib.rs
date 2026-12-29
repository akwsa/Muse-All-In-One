//! What the desktop app and the Android app must do in exactly the
//! same way: the rules for auto-approve, the page scripts that read
//! agent status and usage, which addresses stay in the app, and the
//! accounts file. No window, network, or disk access in here.

pub mod accounts_file;
pub mod autoapprove;
pub mod autofill;
pub mod extlink;
pub mod filenames;
pub mod names;
pub mod outbox;
pub mod radar;
