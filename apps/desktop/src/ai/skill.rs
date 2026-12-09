//! The `rycast` skill Rycast gives OpenCode, after OpenCode's own built-in `opencode` skill
//! (anomalyco/opencode `packages/core/src/plugin/skill.ts`): a broad description so it loads for
//! anything about Rycast, a body that is an index, and reference files read on demand. The
//! references are this build's own docs, so they always match the running app (pi ships its docs
//! with its package for the same reason). Written into Quick AI's folder, where OpenCode finds
//! `.opencode/skills/<id>/SKILL.md` and reloads it live.

use std::path::Path;

/// The skill's files, by path in its folder.
const FILES: &[(&str, &str)] = &[
    ("SKILL.md", include_str!("skill/SKILL.md")),
    ("references/writing-a-plugin.md", include_str!("../../../../crates/rycast-plugin-spec/docs/writing-a-plugin.md")),
    ("references/api.md", include_str!("../../../../crates/rycast-plugin-spec/docs/api.md")),
    ("references/calculator.md", include_str!("../../../../docs/calculator.md")),
    ("references/rycast.d.ts", include_str!("../../../../plugins/rycast.d.ts")),
];

/// Writes the skill as `<dir>/.opencode/skills/rycast/`, replacing an older copy. Runs off the
/// UI thread.
pub fn install(workspace: &Path) -> std::io::Result<()> {
    let root = workspace.join(".opencode").join("skills").join("rycast");
    for (path, text) in FILES {
        // The docs link each other by repository path; in the skill they sit side by side.
        let text = text.replace("../../../docs/calculator.md", "calculator.md");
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
