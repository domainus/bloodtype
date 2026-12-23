//! The skills Rycast gives OpenCode: `rycast` (changing Rycast) and `rycast-ui` (```` ```ui ````
//! outlines, which Rycast draws as UI in an answer; `rycast_ui::outline`). The `rycast` skill is
//! after OpenCode's own built-in `opencode` skill (anomalyco/opencode
//! `packages/core/src/plugin/skill.ts`): a broad description so it loads for
//! anything about Rycast, a body that is an index, and reference files read on demand. The
//! references are this build's own docs, so they always match the running app (pi ships its docs
//! with its package for the same reason). Written into Quick AI's folder, where OpenCode finds
//! `.opencode/skills/<id>/SKILL.md` and reloads it live.

use std::path::Path;

/// The skills' files, by path under `.opencode/skills/`.
const FILES: &[(&str, &str)] = &[
    ("rycast-ui/SKILL.md", include_str!("skill/ui/SKILL.md")),
    ("rycast/SKILL.md", include_str!("skill/SKILL.md")),
    ("rycast/references/writing-a-plugin.md", include_str!("../../../crates/rycast-plugin-spec/docs/writing-a-plugin.md")),
    ("rycast/references/api.md", include_str!("../../../crates/rycast-plugin-spec/docs/api.md")),
    ("rycast/references/calculator.md", include_str!("../../../docs/calculator.md")),
    ("rycast/references/rycast.d.ts", include_str!("../../../plugins/bloodtype.d.ts")),
];

/// Writes the skills as `<dir>/.opencode/skills/<id>/`, replacing older copies. Runs off the UI
/// thread.
pub fn install(workspace: &Path) -> std::io::Result<()> {
    let root = workspace.join(".opencode").join("skills");
    for (path, text) in FILES {
        // The docs link each other by repository path; in the skill they sit side by side.
        let text = rycast_control::names::rycast(&text.replace("../../../docs/calculator.md", "calculator.md"));
        let file = root.join(path);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(&file, text)?;
        }
    }
    Ok(())
}
