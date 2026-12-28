//! The apps this one looks after.

pub const OWNER: &str = "JustSomeInu";

pub struct App {
    /// Name of the repository, and the key everywhere in this app.
    pub repo: &'static str,
    pub name: &'static str,
    /// The program itself, which kept its name from before the apps were
    /// renamed, if it is that old. Linux desktops match windows to their icon by it.
    pub program: &'static str,
    /// Name of its note in the shared folder (suite.rs).
    pub note: &'static str,
    pub category: &'static str,
    pub icon: &'static [u8],
}

macro_rules! app {
    ($repo:literal, $name:literal, $program:literal, $note:literal, $category:literal) => {
        App { repo: $repo, name: $name, program: $program, note: $note, category: $category, icon: include_bytes!(concat!("../app-icons/", $repo, ".png")) }
    };
}

pub static APPS: [App; 9] = [
    app!("pdf-smithy", "PDF Smithy", "pdf-anvil", "pdf-anvil", "Office"),
    app!("image-smithy", "Image Smithy", "img-forge", "img-forge", "Graphics"),
    app!("shrink-smithy", "Shrink Smithy", "handbrake-gui", "handbrake-gui", "AudioVideo"),
    app!("download-smithy", "Download Smithy", "ytdlp-gui", "ytdlp-gui", "Network"),
    app!("cut-smithy", "Cut Smithy", "cut-forge", "cut-forge", "AudioVideo"),
    app!("record-smithy", "Record Smithy", "clip-forge", "clip-forge", "AudioVideo"),
    app!("audio-smithy", "Audio Smithy", "minimalist-audio-editor", "audio-editor", "AudioVideo"),
    app!("rename-smithy", "Rename Smithy", "rename-smithy", "rename-smithy", "Utility"),
    app!("smithy-hub", "Smithy Hub", "smithy-hub", "smithy-hub", "Utility"),
];

pub const HUB: &str = "smithy-hub";

pub fn find(repo: &str) -> Option<&'static App> {
    APPS.iter().find(|a| a.repo == repo)
}
