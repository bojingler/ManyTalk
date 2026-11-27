//! A directory made its user's alone (ADR-035 J.8; slice WS-W2): what the change journal's
//! directory needs wherever a project lies. No foreign function (ADR-007):
//!
//! - POSIX: mode 0700 (`std::fs::set_permissions`).
//! - Windows: the directory's ACL protected from its parent's, with three entries, each full
//!   control inherited by every file and directory made inside it — the user, `SYSTEM` and the
//!   Administrators: what a directory under the user's profile inherits from it (as slice WS-MC4
//!   read it for the token files and slice WS-W2 for the journal). A directory elsewhere inherits
//!   its parent's ACL instead, which on a second drive's root lets every authenticated user modify
//!   and every member of `Users` read what is made there (read by WS-W2 on the administrator's
//!   Windows machine). The user is the SID `whoami /user` prints; the ACL is set by `icacls`
//!   (`/inheritance:r /grant:r`), both run as processes from the system's directory, without a
//!   console window; the system carries the new entries down to what the directory holds already.
//!   An entry added to the directory itself by hand stays, as an extended ACL entry stays under
//!   mode 0700 on macOS. A file system without ACLs (FAT, exFAT) fails the call.

use std::path::Path;

/// Makes the directory at `path` its user's alone (the module documentation): mode 0700 on POSIX;
/// on Windows a protected ACL of the user, `SYSTEM` and the Administrators, inherited by what it
/// holds. The message of an error names the directory.
pub fn make_owner_only_dir(path: &Path) -> Result<(), String> {
    imp::make_owner_only_dir(path)
}

/// The user's SID in what `whoami /user /fo csv /nh` printed (`"host\user","S-1-5-21-…"`): the
/// last field that reads as a SID, `S-1-` and digits and dashes; `None` if none does.
pub fn sid_of_whoami(text: &str) -> Option<&str> {
    text.split([',', '\r', '\n'])
        .map(|field| field.trim().trim_matches('"'))
        .rfind(|field| {
            field.strip_prefix("S-1-").is_some_and(|rest| {
                !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c == '-')
            })
        })
}

/// The arguments `icacls` takes for `dir` and the user's `sid`: the inherited entries removed,
/// the three entries granted, full control each, inherited by files (`OI`) and directories (`CI`).
pub fn icacls_arguments(dir: &str, sid: &str) -> Vec<String> {
    vec![
        dir.to_string(),
        "/inheritance:r".to_string(),
        "/grant:r".to_string(),
        format!("*{sid}:(OI)(CI)F"),
        "*S-1-5-18:(OI)(CI)F".to_string(),
        "*S-1-5-32-544:(OI)(CI)F".to_string(),
        "/q".to_string(),
    ]
}

#[cfg(unix)]
mod imp {
    use std::path::Path;

    pub(super) fn make_owner_only_dir(path: &Path) -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("cannot make {} owner-only: {error}", path.display()))
    }
}

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    /// `CREATE_NO_WINDOW`: a console program started by a process without a console would
    /// otherwise open a window of its own.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// `<SystemRoot>\System32\<name>`, never a program `PATH` finds first.
    fn system_program(name: &str) -> PathBuf {
        let root = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        root.join("System32").join(name)
    }

    fn run(name: &str, args: &[String]) -> Result<std::process::Output, String> {
        Command::new(system_program(name))
            .args(args)
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|error| format!("cannot run {name}: {error}"))
    }

    /// The user's SID, from `whoami /user`.
    pub(super) fn user_sid() -> Result<String, String> {
        let args = ["/user", "/fo", "csv", "/nh"].map(String::from);
        let output = run("whoami.exe", &args)?;
        let text = String::from_utf8_lossy(&output.stdout);
        match super::sid_of_whoami(&text) {
            Some(sid) if output.status.success() => Ok(sid.to_string()),
            _ => Err(format!("whoami named no user ({})", output.status)),
        }
    }

    /// `path` without the verbatim prefix `\\?\` a canonical path carries, as `icacls` reads paths.
    fn plain(path: &Path) -> String {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{rest}")
        } else if let Some(rest) = text.strip_prefix(r"\\?\") {
            rest.to_string()
        } else {
            text.into_owned()
        }
    }

    pub(super) fn make_owner_only_dir(path: &Path) -> Result<(), String> {
        let failed =
            |why: String| format!("cannot make {} its user's alone: {why}", path.display());
        let sid = user_sid().map_err(failed)?;
        let output =
            run("icacls.exe", &super::icacls_arguments(&plain(path), &sid)).map_err(failed)?;
        if output.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&output.stdout);
        let said = said
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("");
        Err(failed(format!("icacls answered {} {said}", output.status)))
    }

    /// The DACL of `path` in SDDL, as `icacls /save` writes it (UTF-16, the name's line first):
    /// what the tests read, the SIDs whatever the system's language.
    pub(super) fn dacl_of(path: &Path) -> Result<String, String> {
        let saved = std::env::temp_dir().join(format!(
            "mt-platform-dacl-{}-{:?}.txt",
            std::process::id(),
            std::thread::current().id()
        ));
        let output = run(
            "icacls.exe",
            &[
                plain(path),
                "/save".to_string(),
                plain(&saved),
                "/q".to_string(),
            ],
        )?;
        let bytes = std::fs::read(&saved).map_err(|error| error.to_string());
        let _ = std::fs::remove_file(&saved);
        if !output.status.success() {
            return Err(format!("icacls /save answered {}", output.status));
        }
        let units: Vec<u16> = bytes?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        let text = String::from_utf16_lossy(&units);
        text.lines()
            .map(str::trim)
            .find(|line| line.starts_with("D:"))
            .map(str::to_string)
            .ok_or_else(|| format!("no DACL in {text:?}"))
    }
}

/// The DACL of `path` in SDDL (`icacls /save`; Windows alone): the SIDs as the system stores them,
/// whatever its language — for the tests of what [`make_owner_only_dir`] made.
#[cfg(windows)]
pub fn dacl_of(path: &Path) -> Result<String, String> {
    imp::dacl_of(path)
}

/// The user's SID (`whoami /user`; Windows alone).
#[cfg(windows)]
pub fn user_sid() -> Result<String, String> {
    imp::user_sid()
}

#[cfg(not(any(unix, windows)))]
mod imp {
    pub(super) fn make_owner_only_dir(_path: &std::path::Path) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sid_is_read_from_whoamis_line() {
        let line = "\"host\\user\",\"S-1-5-21-1111111111-2222222222-3333333333-1001\"\r\n";
        assert_eq!(
            sid_of_whoami(line),
            Some("S-1-5-21-1111111111-2222222222-3333333333-1001")
        );
        assert_eq!(
            sid_of_whoami("\"nt authority\\system\",\"S-1-5-18\""),
            Some("S-1-5-18")
        );
        assert_eq!(sid_of_whoami("\"host\\S-1-5-x\",\"no sid\""), None);
        assert_eq!(sid_of_whoami(""), None);
        assert_eq!(sid_of_whoami("S-1-"), None);
    }

    #[test]
    fn icacls_is_told_to_drop_the_inherited_entries_and_grant_three() {
        assert_eq!(
            icacls_arguments(r"D:\p\build\journal", "S-1-5-21-1-2-3-1001"),
            [
                r"D:\p\build\journal",
                "/inheritance:r",
                "/grant:r",
                "*S-1-5-21-1-2-3-1001:(OI)(CI)F",
                "*S-1-5-18:(OI)(CI)F",
                "*S-1-5-32-544:(OI)(CI)F",
                "/q",
            ]
        );
    }

    /// A scratch directory under the system's temporary directory, removed when dropped.
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!(
                "mt-platform-owner-only-{name}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_is_made_mode_0700() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = Scratch::new("mode");
        let dir = scratch.0.join("d");
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        make_owner_only_dir(&dir).unwrap();
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        assert!(make_owner_only_dir(&scratch.0.join("missing")).is_err());
    }

    /// Slice WS-W2: a directory whose parent lets `Users` (`BU`) read and `Everyone` (`WD`)
    /// change it, as a second drive's root does for every authenticated user, keeps neither entry,
    /// nor do the file and the directory it held already; a new file inherits the three entries.
    #[cfg(windows)]
    #[test]
    fn on_windows_a_directory_outside_the_profile_is_made_its_users_alone() {
        use std::process::Command;
        let scratch = Scratch::new("acl");
        let icacls = |args: &[&str]| {
            let status = Command::new("icacls.exe")
                .args(args)
                .output()
                .unwrap()
                .status;
            assert!(status.success(), "icacls {args:?}: {status}");
        };
        let parent = scratch.0.to_string_lossy().into_owned();
        icacls(&[
            &parent,
            "/grant",
            "*S-1-5-32-545:(OI)(CI)RX",
            "*S-1-1-0:(OI)(CI)M",
            "/q",
        ]);
        let dir = scratch.0.join("journal");
        std::fs::create_dir_all(dir.join("units")).unwrap();
        std::fs::write(dir.join("units").join("1.json"), "{}").unwrap();
        let before = dacl_of(&dir).unwrap();
        assert!(
            before.contains(";;;BU)") && before.contains(";;;WD)"),
            "{before}"
        );

        make_owner_only_dir(&dir).unwrap();
        std::fs::write(dir.join("journal.jsonl"), "").unwrap();
        let sid = user_sid().unwrap();
        let top = dacl_of(&dir).unwrap();
        assert!(top.starts_with("D:P"), "not protected: {top}");
        for path in [
            dir.clone(),
            dir.join("units"),
            dir.join("units").join("1.json"),
            dir.join("journal.jsonl"),
        ] {
            let dacl = dacl_of(&path).unwrap();
            for foreign in [";;;BU)", ";;;WD)", ";;;AU)"] {
                assert!(
                    !dacl.contains(foreign),
                    "{} lets {foreign} in: {dacl}",
                    path.display()
                );
            }
            for own in [
                format!(";;;{sid})"),
                ";;;SY)".to_string(),
                ";;;BA)".to_string(),
            ] {
                assert!(
                    dacl.contains(&own),
                    "{} lacks {own}: {dacl}",
                    path.display()
                );
            }
        }
        // Made again, it stays so; a missing directory is an error naming it.
        make_owner_only_dir(&dir).unwrap();
        assert_eq!(dacl_of(&dir).unwrap(), top);
        let error = make_owner_only_dir(&scratch.0.join("missing")).unwrap_err();
        assert!(error.contains("missing"), "{error}");
    }
}
