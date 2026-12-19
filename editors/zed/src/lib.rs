//! Zed extension for UW: starts `uw lsp` (the `uw` found on the worktree's PATH) over stdio.

use zed_extension_api::{self as zed, Result};

struct UwExtension;

impl zed::Extension for UwExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        _language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<zed::Command> {
        let uw = worktree.which("uw").ok_or_else(|| {
            "uw not found: add the `uw` executable to PATH and restart Zed".to_string()
        })?;
        Ok(zed::Command {
            command: uw,
            args: vec!["lsp".to_string()],
            env: worktree.shell_env(),
        })
    }
}

zed::register_extension!(UwExtension);
