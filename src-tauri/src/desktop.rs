//! Shows a file in the file window of the system.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::error::{Error, Result};
use crate::suite;

/// Opens the file window with `path` selected.
pub fn reveal(path: &Path) -> Result<()> {
    if !path.exists() {
        return Err(Error::new("The file is no longer there."));
    }
    if show(path) {
        return Ok(());
    }
    Err(Error::new("The file window could not be opened."))
}

#[cfg_attr(windows, allow(dead_code))]
fn run(command: &mut Command) -> bool {
    suite::own_libraries_out(command);
    command.stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

#[cfg(target_os = "macos")]
fn show(path: &Path) -> bool {
    run(Command::new("/usr/bin/open").arg("-R").arg(path))
}

#[cfg(windows)]
fn show(path: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    // Explorer wants exactly these quotes, and reports 1 even on success.
    Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn().is_ok()
}

#[cfg(target_os = "linux")]
fn show(path: &Path) -> bool {
    // Dolphin, Nautilus and others select the file; else its folder is opened.
    let select = [
        "--session",
        "--dest=org.freedesktop.FileManager1",
        "--type=method_call",
        "/org/freedesktop/FileManager1",
        "org.freedesktop.FileManager1.ShowItems",
        &format!("array:string:{}", uri(path)),
        "string:",
    ];
    run(Command::new("dbus-send").args(select)) || run(Command::new("xdg-open").arg(path.parent().unwrap_or(path)))
}

/// `file://` address with everything but plain characters encoded.
#[cfg(target_os = "linux")]
fn uri(path: &Path) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.~/".contains(&b);
    let encoded = path.as_os_str().as_encoded_bytes().iter().map(|&b| if plain(b) { (b as char).to_string() } else { format!("%{b:02X}") });
    format!("file://{}", encoded.collect::<String>())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn addresses_of_files() {
        assert_eq!(super::uri("/home/u/A b, [x].json".as_ref()), "file:///home/u/A%20b%2C%20%5Bx%5D.json");
    }
}
