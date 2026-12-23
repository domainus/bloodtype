//! What the project's text calls the app. The docs, the plugin contract and Quick AI's skills are
//! shared with Blood Type (`blood/`), the app this repository is about, and say its name; this
//! app answers the same commands as `rycast`.

/// This app's own words, saying Blood Type's names: for the generated docs and types.
pub fn blood_type(text: &str) -> String {
    text.replace("Rycast.app", "Blood Type.app").replace("Rycast.Run", "BloodType.Run").replace("Rycast.Commands", "BloodType.Commands").replace("Rycast", "Blood Type").replace("rycast", "bloodtype")
}

/// What command `name` does in Blood Type, where that isn't what `about` says it does here.
pub fn about(name: &str, about: &str) -> String {
    match name {
        "diag.capture" => "save a file with the state the launcher is in, without any text from it, to send along when something looks wrong".into(),
        _ => blood_type(about),
    }
}

/// The shared text saying this app's names: for what it shows and gives Quick AI. Plugins written
/// as it then says run in both apps, which each take the other's spelling.
pub fn rycast(text: &str) -> String {
    text.replace("BloodType", "Rycast").replace("Blood Type", "Rycast").replace("bloodtype", "rycast")
}
