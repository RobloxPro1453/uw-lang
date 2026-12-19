//! Zed extension for UW: starts `uw lsp` over stdio.
//!
//! The `uw` executable is taken from Zed's settings when one is given
//! (`"lsp": { "uw-lsp": { "binary": { "path": "C:/.../uw.exe" } } }`), else from
//! the worktree's PATH.

use zed_extension_api::{self as zed, settings::LspSettings, Result};

struct UwExtension;

impl zed::Extension for UwExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<zed::Command> {
        let binary = LspSettings::for_worktree(language_server_id.as_ref(), worktree)
            .ok()
            .and_then(|settings| settings.binary);
        let configured = binary
            .as_ref()
            .and_then(|b| b.path.clone())
            .filter(|path| !path.trim().is_empty());
        let command = match configured {
            Some(path) => path,
            None => worktree.which("uw").ok_or_else(|| {
                "uw not found: add the `uw` executable to PATH and restart Zed, or set \
                 lsp.uw-lsp.binary.path in Zed's settings"
                    .to_string()
            })?,
        };
        let args = binary
            .as_ref()
            .and_then(|b| b.arguments.clone())
            .unwrap_or_else(|| vec!["lsp".to_string()]);
        let mut env = worktree.shell_env();
        if let Some(extra) = binary.and_then(|b| b.env) {
            env.extend(extra);
        }
        Ok(zed::Command { command, args, env })
    }
}

zed::register_extension!(UwExtension);
