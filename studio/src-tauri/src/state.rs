//! Shared app state (cached decompile mod).

use std::sync::Mutex;

use tauri::State;

// ---------------------------------------------------------------------------
// Shared state
// ---------------------------------------------------------------------------

pub(crate) struct AppState {
    pub(crate) loaded: Mutex<Option<uw_studio::storage::LoadedMod>>,
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            loaded: Mutex::new(None),
        }
    }
}

pub(crate) fn lock_loaded<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, Option<uw_studio::storage::LoadedMod>>, String> {
    state
        .loaded
        .lock()
        .map_err(|e| format!("internal state lock poisoned: {e}"))
}

