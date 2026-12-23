//! Where the time of a command goes: with `UW_PACE` set, [`mark`] says on stderr how long it is since the last mark.

use std::sync::Mutex;
use std::time::Instant;

static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// `what` has just been done.
pub fn mark(what: &str) {
    if std::env::var_os("UW_PACE").is_none() {
        return;
    }
    let mut last = LAST.lock().unwrap_or_else(|last| last.into_inner());
    let now = Instant::now();
    eprintln!("pace {:>6} ms  {what}", last.map_or(0, |last| now.duration_since(last).as_millis()));
    *last = Some(now);
}
