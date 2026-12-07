// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Hält FiT offline: Dateizugriffe sind nur auf lokale Laufwerke erlaubt.

use std::path::{Component, Path, Prefix};

use fit_domain::error::DomainError;

fn rejected() -> DomainError {
    DomainError::ExportFailure(
        "Only folders and files on a local drive are allowed, no network paths or links.".into(),
    )
}

/// Rejects network, device and link paths before the first file access.
///
/// Opening a UNC path already sends the Windows login (NTLM) to the server, so the textual checks
/// run first and nothing on disk is touched until they pass.
pub fn ensure_local_path(path: &Path) -> Result<(), DomainError> {
    let mut components = path.components();
    let drive = match components.next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter,
            _ => return Err(rejected()),
        },
        _ => return Err(rejected()),
    };
    if components.next() != Some(Component::RootDir) {
        return Err(rejected());
    }
    for component in components {
        match component {
            // Ein Doppelpunkt im Namen wäre ein alternativer NTFS-Datenstrom.
            Component::Normal(name) if !name.to_string_lossy().contains(':') => {}
            _ => return Err(rejected()),
        }
    }
    if is_remote_drive(drive) {
        return Err(rejected());
    }

    // Vom Laufwerk abwärts prüfen, damit nie hinter einem Link weitergesucht wird.
    let mut ancestors: Vec<&Path> = path.ancestors().collect();
    ancestors.reverse();
    for ancestor in ancestors {
        match std::fs::symlink_metadata(ancestor) {
            Ok(meta) if meta.file_type().is_symlink() => return Err(rejected()),
            Ok(_) => {}
            Err(_) => break,
        }
    }
    Ok(())
}

#[cfg(windows)]
fn is_remote_drive(letter: u8) -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    const DRIVE_REMOTE: u32 = 4;
    let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    // SAFETY: `root` ist ein nullterminierter UTF-16-Puffer, der den Aufruf überlebt. Die Funktion
    // liest nur und behält den Zeiger nicht.
    unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_REMOTE }
}

#[cfg(not(windows))]
fn is_remote_drive(_letter: u8) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit005_network_device_relative_and_stream_paths_are_rejected() {
        for bad in [
            r"\\server\share\a.csv",
            r"\\?\UNC\server\share\a.csv",
            r"//server/share/a.csv",
            r"\\.\C:\a.csv",
            r"\\.\pipe\x",
            r"\\?\GLOBALROOT\Device\x",
            r"a.csv",
            r"\a.csv",
            r"C:a.csv",
            r"C:\a\..\b.csv",
            r"C:\a.csv:stream",
            "",
        ] {
            assert!(ensure_local_path(Path::new(bad)).is_err(), "{bad}");
        }
        assert!(ensure_local_path(&std::env::temp_dir().join("a.csv")).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn fit005_junctions_are_rejected() {
        let base = std::env::temp_dir().join(format!("fit_link_{}", uuid::Uuid::new_v4().simple()));
        let target = base.join("target");
        let link = base.join("link");
        std::fs::create_dir_all(&target).unwrap();
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()
            .unwrap();
        assert!(made.status.success());
        assert!(ensure_local_path(&link.join("a.csv")).is_err());
        assert!(ensure_local_path(&target.join("a.csv")).is_ok());
        std::fs::remove_dir(&link).unwrap();
        std::fs::remove_dir_all(&base).unwrap();
    }
}
