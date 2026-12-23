//! Quick AI's standing instructions to OpenCode: who it is (Rycast's chat, for quick answers and
//! for changing Rycast) and how to answer (short and plain, not a coding agent's report). Written
//! as `AGENTS.md` in Quick AI's folder, which OpenCode reads as project instructions
//! (anomalyco/opencode `packages/core/src/config/plugin/instruction.ts`) and reloads live.
//!
//! Not a custom agent: a config agent's markdown body replaces OpenCode's own base prompt (its
//! Code Mode batching rule and the model's notes, `config/plugin/agent.ts`, `plugin/optimize.ts`),
//! and only OpenCode plugins can set an agent's appended `instructions`. `AGENTS.md` keeps the
//! user's default agent, its tools, skills and permissions exactly as they are, and adds to them.
//! The user's own global `AGENTS.md` still loads too.

use std::path::Path;

const TEXT: &str = include_str!("instructions/AGENTS.md");

/// Writes `<dir>/AGENTS.md`, replacing an older copy. Runs off the UI thread.
pub fn install(workspace: &Path) -> std::io::Result<()> {
    let file = workspace.join("AGENTS.md");
    let text = rycast_control::names::rycast(TEXT);
    if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
        std::fs::create_dir_all(workspace)?;
        std::fs::write(&file, text)?;
    }
    Ok(())
}
