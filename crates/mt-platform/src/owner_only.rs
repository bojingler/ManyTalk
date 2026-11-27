//! A directory made its user's alone (ADR-035 J.8; slice WS-W2): what the change journal's
//! directory needs wherever a project lies. No foreign function (ADR-007):
//!
//! - POSIX: mode 0700 (`std::fs::set_permissions`), which fails for a directory another user owns.
//! - Windows: a directory elsewhere than under the user's profile inherits its parent's ACL, which
//!   on a second drive's root lets every authenticated user modify and every member of `Users` read
//!   what is made there (read by slice WS-W2 on the administrator's Windows machine). So the
//!   directory is given the ACL a directory under the profile inherits from it (as slice WS-MC4
//!   read it for the token files), **exactly**: protected from its parent's, three entries and no
//!   other — the user, `SYSTEM` and the Administrators, full control each, inherited by every file
//!   and directory inside —; its owner and the owner of everything inside it is the user; and
//!   everything inside it holds the inherited entries alone. Each start checks and repairs:
//!   1. the directory is a real one, no symbolic link or junction (again at the end);
//!   2. the user is the SID `whoami /user` prints;
//!   3. the directory's DACL is read (`icacls /save`, its SDDL whatever the system's language);
//!      when it is not exactly the three entries, protected, `icacls /inheritance:r /grant:r`
//!      drops the inherited entries and grants the three, and `/remove` takes away every other
//!      SID's entry, named as `/save` wrote it, and a deny entry of the three — each step only
//!      narrows what others may do —; if it is still not exact (a SID no account maps to any more,
//!      which `/remove` refuses), `icacls /restore` sets the three entries whole and at once; it is
//!      read again;
//!   4. nothing inside is a link or a junction, which `/T` would follow out of the directory;
//!      `icacls /setowner /T`, without `/C` so that one entry it cannot change fails it, makes the
//!      user the owner of the directory and of all it holds (a planted directory's owner keeps the
//!      right to change its ACL) — after a failure everything inside is reset to inherit alone and
//!      it is tried once more;
//!   5. every entry inside is read (`icacls /save /T`): one that holds an entry of its own, or
//!      another SID's, is reset to inherit alone (`icacls /reset /T`) and read again.
//!
//!   Every program runs from `%SystemRoot%\System32`, without a console window and under a time
//!   limit, every path in its verbatim form (`\\?\`, past 260 characters), and links are worked on
//!   as links (`/L`). Any step that fails, and any entry still not as it should be, fails the call
//!   with the programs' messages (decoded from code page 850, a German or Western European
//!   system's console code page; under another the messages' accented letters come out wrong) —
//!   except on a file system that holds no ACL at all (FAT, FAT32, exFAT; asked of
//!   `System.IO.DriveInfo` through PowerShell only then), which answers [`Access::Unprotected`]
//!   naming it.
//!
//! What it does not do: a process that opened the directory before the change keeps what it opened,
//! and whoever may rename the directory's parent may put another directory in its place after the
//! check — the guarantee is the directory's own access, not its parent's.

use std::path::Path;

/// What [`make_owner_only_dir`] made of a directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    /// The user's alone: mode 0700, or on Windows the exact ACL and owner of the module
    /// documentation.
    OwnerOnly,
    /// A Windows file system that holds no ACL, named (`FAT32`, `exFAT`, …): every user of the
    /// machine may read and change what is there, as before.
    Unprotected(String),
}

/// Makes the directory at `path` its user's alone (the module documentation): mode 0700 on POSIX;
/// on Windows the exact ACL, the user the owner of it and of all it holds. The message of an error
/// names the directory.
pub fn make_owner_only_dir(path: &Path) -> Result<Access, String> {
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

/// `SYSTEM`'s and the Administrators' SIDs, as SDDL abbreviates them.
const SYSTEM: &str = "SY";
const ADMINISTRATORS: &str = "BA";

/// A DACL read from SDDL (`D:` followed by its flags and its entries).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dacl {
    /// The flags before the first entry: `P` protected, `AI`, `AR`; `NO_ACCESS_CONTROL` a null
    /// DACL (everyone may do everything).
    pub flags: String,
    /// The entries, each as SDDL writes it without its parentheses:
    /// `type;flags;rights;object;inherited object;SID`.
    pub aces: Vec<String>,
}

impl Dacl {
    /// The DACL of an SDDL string: the part from `D:` to `S:` or its end; `None` without one or
    /// with an entry left open.
    pub fn parse(sddl: &str) -> Option<Dacl> {
        let start = sddl.find("D:")? + 2;
        let rest = &sddl[start..];
        let end = rest.find("S:").unwrap_or(rest.len());
        let rest = &rest[..end];
        let open = rest.find('(').unwrap_or(rest.len());
        let flags = rest[..open].to_string();
        let mut aces = Vec::new();
        let mut body = &rest[open..];
        while let Some(stripped) = body.strip_prefix('(') {
            let close = stripped.find(')')?;
            aces.push(stripped[..close].to_string());
            body = &stripped[close + 1..];
        }
        body.is_empty().then_some(Dacl { flags, aces })
    }

    /// Whether the DACL is protected from its parent's.
    pub fn protected(&self) -> bool {
        self.flags != "NO_ACCESS_CONTROL" && self.flags.contains('P')
    }

    /// Each entry's parts: type, flags, rights, object, inherited object, SID.
    fn parts(ace: &str) -> Vec<&str> {
        ace.split(';').collect()
    }

    /// The SIDs that hold an entry and are none of the three (`user`, `SYSTEM`, the
    /// Administrators).
    pub fn foreign_sids(&self, user: &str) -> Vec<String> {
        let mut sids: Vec<String> = self
            .aces
            .iter()
            .filter_map(|ace| Dacl::parts(ace).get(5).map(|sid| sid.to_string()))
            .filter(|sid| !is_one_of_three(sid, user))
            .collect();
        sids.sort();
        sids.dedup();
        sids
    }

    /// Whether one of the three holds a deny entry.
    pub fn denies_one_of_three(&self, user: &str) -> bool {
        self.aces.iter().any(|ace| {
            let parts = Dacl::parts(ace);
            parts.first() == Some(&"D")
                && parts.get(5).is_some_and(|sid| is_one_of_three(sid, user))
        })
    }

    /// Whether this is exactly the directory's own ACL: protected, and the three entries
    /// `A;OICI;FA;;;<SID>` alone.
    pub fn is_owner_only_top(&self, user: &str) -> bool {
        self.protected() && self.is_the_three(user, |flags| flags == "OICI")
    }

    /// Whether this is exactly what an entry inside inherits: not protected, and the three entries
    /// alone, each inherited — `OICIID` for a directory, `ID` for a file.
    pub fn is_inherited_owner_only(&self, user: &str) -> bool {
        self.flags != "NO_ACCESS_CONTROL"
            && !self.flags.contains('P')
            && self.is_the_three(user, |flags| flags == "OICIID" || flags == "ID")
    }

    fn is_the_three(&self, user: &str, flags_fit: impl Fn(&str) -> bool) -> bool {
        let mut seen = [false; 3];
        for ace in &self.aces {
            let parts = Dacl::parts(ace);
            let [kind, flags, rights, object, inherited, sid] = parts[..] else {
                return false;
            };
            if kind != "A" || !flags_fit(flags) || rights != "FA" || !object.is_empty() {
                return false;
            }
            if !inherited.is_empty() {
                return false;
            }
            match three(sid, user) {
                Some(n) => seen[n] = true,
                None => return false,
            }
        }
        // The user may be SYSTEM itself (a service), in which case two SIDs are the three.
        seen[0] && seen[1] && seen[2] || (user == "S-1-5-18" && seen[1] && seen[2])
    }
}

/// Which of the three a SID in SDDL is: 0 the user — written in full, or `LA` and `LG` for the
/// machine's built-in Administrator and Guest accounts —, 1 `SYSTEM`, 2 the Administrators.
fn three(sid: &str, user: &str) -> Option<usize> {
    let user_is = |abbreviation: &str, rid: &str| sid == abbreviation && user.ends_with(rid);
    if sid == user || user_is("LA", "-500") || user_is("LG", "-501") {
        Some(0)
    } else if sid == SYSTEM || sid == "S-1-5-18" {
        Some(1)
    } else if sid == ADMINISTRATORS || sid == "S-1-5-32-544" {
        Some(2)
    } else {
        None
    }
}

fn is_one_of_three(sid: &str, user: &str) -> bool {
    three(sid, user).is_some()
}

/// The owner's SID in an SDDL string: what follows `O:` up to the next part's mark (`G:`, `D:`
/// or `S:`; a SID holds no colon).
pub fn owner_of_sddl(sddl: &str) -> Option<&str> {
    let rest = &sddl[sddl.find("O:")? + 2..];
    let end = rest.find(':').map_or(rest.len(), |colon| colon - 1);
    Some(&rest[..end]).filter(|owner| !owner.is_empty())
}

/// The pairs `icacls /save` wrote (UTF-16, decoded): each entry's name, then its SDDL.
pub fn saved_entries(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text
        .lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.is_empty())
        .collect();
    lines
        .chunks(2)
        .filter(|pair| pair.len() == 2)
        .map(|pair| (pair[0].to_string(), pair[1].to_string()))
        .collect()
}

/// The arguments `icacls` takes for the directory `dir` and the user's `sid` to drop the inherited
/// entries and grant the three, full control each, inherited by files (`OI`) and directories
/// (`CI`), links worked on as links (`/L`).
pub fn icacls_arguments(dir: &str, sid: &str) -> Vec<String> {
    vec![
        dir.to_string(),
        "/inheritance:r".to_string(),
        "/grant:r".to_string(),
        format!("*{sid}:(OI)(CI)F"),
        "*S-1-5-18:(OI)(CI)F".to_string(),
        "*S-1-5-32-544:(OI)(CI)F".to_string(),
        "/L".to_string(),
        "/Q".to_string(),
    ]
}

/// The characters of code page 850 from byte 0x80 on, the console code page of a German or
/// Western European Windows, which its programs write their messages in.
const CP850: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐\
                     └┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{AD}±‗¾¶§÷¸°¨·¹³²■\u{A0}";

/// A console program's output: UTF-8 when it reads as UTF-8, else code page 850.
pub fn decode_console(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => {
            let high: Vec<char> = CP850.chars().collect();
            bytes
                .iter()
                .map(|&b| {
                    if b < 0x80 {
                        char::from(b)
                    } else {
                        high[usize::from(b - 0x80)]
                    }
                })
                .collect()
        }
    }
}

/// Whether a file system's name (`System.IO.DriveInfo.DriveFormat`) is one that holds no ACL.
pub fn holds_no_acl(file_system: &str) -> bool {
    matches!(
        file_system.trim().to_ascii_uppercase().as_str(),
        "FAT" | "FAT12" | "FAT16" | "FAT32" | "EXFAT"
    )
}

#[cfg(unix)]
mod imp {
    use std::path::Path;

    pub(super) fn make_owner_only_dir(path: &Path) -> Result<super::Access, String> {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("cannot make {} owner-only: {error}", path.display()))?;
        Ok(super::Access::OwnerOnly)
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsString;
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::path::{Component, Path, PathBuf, Prefix};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use super::{Access, Dacl};

    /// `CREATE_NO_WINDOW`: a console program started by a process without a console would
    /// otherwise open a window of its own.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// How long one of the system's programs may take: a journal's tree of some thousands of
    /// entries takes about a second (read by slice WS-W2).
    const LIMIT: Duration = Duration::from_secs(120);

    /// `<SystemRoot>\System32\<name>`, never a program `PATH` finds first.
    fn system_program(name: &str) -> PathBuf {
        let root = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        root.join("System32").join(name)
    }

    /// What a program answered: its status, and its output and its error output decoded.
    struct Answer {
        success: bool,
        status: String,
        said: String,
    }

    impl Answer {
        fn why(&self, what: &str) -> String {
            let said = self.said.split_whitespace().collect::<Vec<_>>().join(" ");
            if said.is_empty() {
                format!("{what} answered {}", self.status)
            } else {
                format!("{what} answered {}: {said}", self.status)
            }
        }
    }

    /// Runs the system's program `name` under [`LIMIT`], its two outputs read beside it; at the
    /// limit it is killed.
    fn run(name: &str, args: &[OsString]) -> Result<(Answer, Vec<u8>), String> {
        // PowerShell 7 sets `PSModulePath` for what it starts, and Windows PowerShell then fails
        // to load its own modules (`Get-Acl`'s, read by slice WS-W2): its default is taken.
        let mut child = Command::new(system_program(name))
            .args(args)
            .env_remove("PSModulePath")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|error| format!("cannot run {name}: {error}"))?;
        let reader = |stream: Option<Box<dyn Read + Send>>| {
            std::thread::spawn(move || {
                let mut bytes = Vec::new();
                if let Some(mut stream) = stream {
                    let _ = stream.read_to_end(&mut bytes);
                }
                bytes
            })
        };
        let out = reader(
            child
                .stdout
                .take()
                .map(|s| Box::new(s) as Box<dyn Read + Send>),
        );
        let err = reader(
            child
                .stderr
                .take()
                .map(|s| Box::new(s) as Box<dyn Read + Send>),
        );
        let started = Instant::now();
        let mut pause = Duration::from_millis(1);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if started.elapsed() < LIMIT => {
                    std::thread::sleep(pause);
                    pause = (pause * 2).min(Duration::from_millis(50));
                }
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("{name} did not end within {} s", LIMIT.as_secs()));
                }
                Err(error) => return Err(format!("cannot wait for {name}: {error}")),
            }
        };
        let out = out.join().unwrap_or_default();
        let err = err.join().unwrap_or_default();
        let said = format!(
            "{} {}",
            super::decode_console(&out),
            super::decode_console(&err)
        );
        let answer = Answer {
            success: status.success(),
            status: status.to_string(),
            said,
        };
        Ok((answer, out))
    }

    /// Runs `icacls` with `args`, an error unless it succeeded.
    fn icacls(args: Vec<OsString>, what: &str) -> Result<(), String> {
        let (answer, _) = run("icacls.exe", &args)?;
        if answer.success {
            Ok(())
        } else {
            Err(answer.why(&format!("icacls ({what})")))
        }
    }

    /// The user's SID, from `whoami /user`.
    pub(super) fn user_sid() -> Result<String, String> {
        let args: Vec<OsString> = ["/user", "/fo", "csv", "/nh"].map(OsString::from).into();
        let (answer, out) = run("whoami.exe", &args)?;
        let text = super::decode_console(&out);
        match super::sid_of_whoami(&text) {
            Some(sid) if answer.success => Ok(sid.to_string()),
            _ => Err(answer.why("whoami")),
        }
    }

    /// `path` absolute, in the verbatim form `\\?\` that the system's calls take past 260
    /// characters (`\\?\UNC\` for a share).
    pub(super) fn verbatim(path: &Path) -> Result<PathBuf, String> {
        let absolute = std::path::absolute(path)
            .map_err(|error| format!("cannot resolve {}: {error}", path.display()))?;
        let text = absolute.as_os_str().to_string_lossy().into_owned();
        Ok(match absolute.components().next() {
            Some(Component::Prefix(prefix)) => match prefix.kind() {
                Prefix::Disk(_) => PathBuf::from(format!(r"\\?\{text}")),
                Prefix::UNC(..) => {
                    PathBuf::from(format!(r"\\?\UNC\{}", text.trim_start_matches('\\')))
                }
                _ => absolute,
            },
            _ => absolute,
        })
    }

    /// A real directory: no symbolic link, no junction (std counts a junction a link).
    fn real_directory(path: &Path) -> Result<(), String> {
        match std::fs::symlink_metadata(path) {
            Ok(meta) if meta.file_type().is_dir() => Ok(()),
            Ok(_) => Err(format!(
                "{} is no real directory (a link, a junction or a file is there)",
                path.display()
            )),
            Err(error) => Err(format!("cannot use {}: {error}", path.display())),
        }
    }

    /// The SDDL of every entry `icacls /save` writes for `path` — the directory alone, or with
    /// `deep` everything below it too —, the directory's first.
    fn saved(path: &Path, deep: bool) -> Result<Vec<(String, String)>, String> {
        let file = std::env::temp_dir().join(format!(
            "mt-platform-dacl-{}-{:?}.txt",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut args: Vec<OsString> = vec![
            path.as_os_str().to_owned(),
            "/save".into(),
            verbatim(&file)?.into_os_string(),
        ];
        if deep {
            args.push("/T".into());
        }
        args.extend(["/L".into(), "/Q".into()]);
        let ran = run("icacls.exe", &args);
        let bytes = std::fs::read(&file);
        let _ = std::fs::remove_file(&file);
        let (answer, _) = ran?;
        if !answer.success {
            return Err(answer.why("icacls (/save)"));
        }
        let bytes = bytes.map_err(|error| format!("cannot read icacls' /save: {error}"))?;
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        let entries = super::saved_entries(&String::from_utf16_lossy(&units));
        if entries.is_empty() {
            return Err("icacls' /save named no entry".to_string());
        }
        Ok(entries)
    }

    /// Every entry under `dir` a real directory or file: no symbolic link and no junction (std
    /// counts a junction a link), which the journal never makes.
    fn no_link_inside(dir: &Path) -> Result<(), String> {
        let mut pending = vec![dir.to_path_buf()];
        while let Some(next) = pending.pop() {
            let entries = std::fs::read_dir(&next)
                .map_err(|error| format!("cannot read {}: {error}", next.display()))?;
            for entry in entries {
                let entry =
                    entry.map_err(|error| format!("cannot read {}: {error}", next.display()))?;
                let kind = entry
                    .file_type()
                    .map_err(|error| format!("cannot read {}: {error}", entry.path().display()))?;
                if kind.is_symlink() {
                    return Err(format!(
                        "{} is a link or a junction, which nothing here makes",
                        entry.path().display()
                    ));
                }
                if kind.is_dir() {
                    pending.push(entry.path());
                }
            }
        }
        Ok(())
    }

    /// Sets the DACL of the directory `target` to exactly the three entries, protected, at once:
    /// `icacls <parent> /restore <file>`, the file in `/save`'s form (UTF-16, the name's line
    /// then the SDDL), so that no other SID needs naming.
    fn restore_exact(target: &Path, user: &str) -> Result<(), String> {
        let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else {
            return Err(format!("{} has no parent", target.display()));
        };
        let sddl = format!("D:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;{user})");
        let text = format!("{}\r\n{sddl}\r\n", name.to_string_lossy());
        let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let file = std::env::temp_dir().join(format!(
            "mt-platform-restore-{}-{:?}.txt",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::write(&file, bytes)
            .map_err(|error| format!("cannot write {}: {error}", file.display()))?;
        let args: Vec<OsString> = vec![
            parent.as_os_str().to_owned(),
            "/restore".into(),
            verbatim(&file)?.into_os_string(),
            "/L".into(),
            "/Q".into(),
        ];
        let result = icacls(args, "/restore");
        let _ = std::fs::remove_file(&file);
        result
    }

    fn dacl(sddl: &str) -> Result<Dacl, String> {
        Dacl::parse(sddl).ok_or_else(|| format!("unreadable DACL {sddl:?}"))
    }

    /// The DACL of `path` in SDDL (`icacls /save`).
    pub(super) fn dacl_of(path: &Path) -> Result<String, String> {
        let target = verbatim(path)?;
        Ok(saved(&target, false)?.remove(0).1)
    }

    /// The whole security descriptor of `path` in SDDL, its owner first: PowerShell's `Get-Acl`,
    /// for the tests (the owner is no part of what `icacls /save` writes).
    pub(super) fn security_of(path: &Path) -> Result<String, String> {
        // Windows PowerShell's `Get-Acl` takes no verbatim path: the plain form (under 260
        // characters, as the tests' paths are).
        let text = path.to_string_lossy();
        let text = match text.strip_prefix(r"\\?\UNC\") {
            Some(share) => format!(r"\\{share}"),
            None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
        };
        let text = text.replace('\'', "''");
        let command = format!("(Get-Acl -LiteralPath '{text}').Sddl");
        let args: Vec<OsString> = ["-NoProfile", "-NonInteractive", "-Command", &command]
            .map(OsString::from)
            .into();
        let (answer, out) = run(r"WindowsPowerShell\v1.0\powershell.exe", &args)?;
        let sddl = super::decode_console(&out).trim().to_string();
        if answer.success && sddl.contains("D:") {
            Ok(sddl)
        } else {
            Err(answer.why("Get-Acl"))
        }
    }

    /// The file system that holds `path`, as `System.IO.DriveInfo` names it (`NTFS`, `FAT32`, …);
    /// `None` for a share or an answer that names none.
    fn file_system_of(path: &Path) -> Option<String> {
        let absolute = std::path::absolute(path).ok()?;
        let Some(Component::Prefix(prefix)) = absolute.components().next() else {
            return None;
        };
        let letter = match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => char::from(letter),
            _ => return None,
        };
        let command = format!("[System.IO.DriveInfo]::new('{letter}').DriveFormat");
        let args: Vec<OsString> = ["-NoProfile", "-NonInteractive", "-Command", &command]
            .map(OsString::from)
            .into();
        let (answer, out) = run(r"WindowsPowerShell\v1.0\powershell.exe", &args).ok()?;
        let name = super::decode_console(&out).trim().to_string();
        (answer.success && !name.is_empty()).then_some(name)
    }

    pub(super) fn make_owner_only_dir(path: &Path) -> Result<Access, String> {
        let failed =
            |why: String| format!("cannot make {} its user's alone: {why}", path.display());
        real_directory(path)?;
        let target = verbatim(path).map_err(failed)?;
        let unprotected = |why: String| match file_system_of(&target) {
            Some(name) if super::holds_no_acl(&name) => Ok(Access::Unprotected(name)),
            _ => Err(failed(why)),
        };
        let user = user_sid().map_err(failed)?;
        // 3. The directory's own DACL, exactly the three entries, protected.
        let top = match saved(&target, false) {
            Ok(mut entries) => entries.remove(0).1,
            Err(why) => return unprotected(why),
        };
        if !dacl(&top).map_err(failed)?.is_owner_only_top(&user) {
            let text = target.to_string_lossy().into_owned();
            let granted = super::icacls_arguments(&text, &user)
                .into_iter()
                .map(OsString::from);
            if let Err(why) = icacls(granted.collect(), "/grant:r") {
                return unprotected(why);
            }
            let now = dacl(&saved(&target, false).map_err(failed)?.remove(0).1).map_err(failed)?;
            // Another SID's entry removed by the SID as `/save` wrote it (`icacls` takes SDDL's
            // abbreviations after `*`), a deny entry of the three too. A SID no account maps to
            // any more is refused by `/remove` (1332): the step below sets the DACL whole.
            let foreign = now.foreign_sids(&user);
            if !foreign.is_empty() {
                let mut args: Vec<OsString> = vec![target.as_os_str().to_owned(), "/remove".into()];
                args.extend(foreign.iter().map(|sid| OsString::from(format!("*{sid}"))));
                args.extend(["/L".into(), "/Q".into()]);
                let _ = icacls(args, "/remove");
            }
            if now.denies_one_of_three(&user) {
                let mut args: Vec<OsString> =
                    vec![target.as_os_str().to_owned(), "/remove:d".into()];
                for sid in [user.as_str(), "S-1-5-18", "S-1-5-32-544"] {
                    args.push(format!("*{sid}").into());
                }
                args.extend(["/L".into(), "/Q".into()]);
                let _ = icacls(args, "/remove:d");
            }
            let mut after = saved(&target, false).map_err(failed)?.remove(0).1;
            if !dacl(&after).map_err(failed)?.is_owner_only_top(&user) {
                // The DACL set whole and at once from its SDDL (`/restore`), naming no other SID.
                if let Err(why) = restore_exact(&target, &user) {
                    return unprotected(why);
                }
                after = saved(&target, false).map_err(failed)?.remove(0).1;
            }
            if !dacl(&after).map_err(failed)?.is_owner_only_top(&user) {
                return unprotected(format!("its ACL is {after} after the change"));
            }
        }
        // 4. The user the owner of the directory and of everything inside it, without `/C`, so
        // that one entry it cannot change stops it and fails it (with `/C` `icacls` answers 0
        // whatever failed, read by slice WS-W2). An entry inside whose own entries keep the user
        // from it (a deny of `WRITE_OWNER`, say) is reset to inherit alone first and tried once
        // more; one it still cannot change refuses the journal.
        let owner = || -> Vec<OsString> {
            vec![
                target.as_os_str().to_owned(),
                "/setowner".into(),
                format!("*{user}").into(),
                "/T".into(),
                "/L".into(),
                "/Q".into(),
            ]
        };
        // Nothing inside a link or a junction, which `/T` would follow out of the directory (read
        // by slice WS-W2: `icacls` walks into a junction under `/T` even with `/L`).
        no_link_inside(&target).map_err(failed)?;
        let mut inside = target.clone().into_os_string();
        inside.push(r"\*");
        let reset = || -> Vec<OsString> {
            vec![
                inside.clone(),
                "/reset".into(),
                "/T".into(),
                "/L".into(),
                "/Q".into(),
            ]
        };
        if icacls(owner(), "/setowner").is_err() {
            icacls(reset(), "/reset").map_err(failed)?;
            icacls(owner(), "/setowner").map_err(failed)?;
        }
        // 5. Everything inside it inheriting the three entries alone; the directory's own entry is
        // the one under its own name.
        let name = target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let misfit = |entries: &[(String, String)]| {
            entries
                .iter()
                .filter(|(entry, _)| *entry != name)
                .find(|(_, sddl)| {
                    !Dacl::parse(sddl).is_some_and(|dacl| dacl.is_inherited_owner_only(&user))
                })
                .cloned()
        };
        let mut entries = saved(&target, true).map_err(failed)?;
        if misfit(&entries).is_some() {
            icacls(reset(), "/reset").map_err(failed)?;
            entries = saved(&target, true).map_err(failed)?;
            if let Some((entry, sddl)) = misfit(&entries) {
                return Err(failed(format!("{entry} keeps the ACL {sddl}")));
            }
        }
        match entries.iter().find(|(entry, _)| *entry == name) {
            Some((_, sddl)) if dacl(sddl).map_err(failed)?.is_owner_only_top(&user) => {}
            other => return Err(failed(format!("its ACL became {other:?}"))),
        }
        // 1. Still a real directory: not swapped for a link meanwhile.
        real_directory(path)?;
        Ok(Access::OwnerOnly)
    }
}

/// The DACL of `path` in SDDL (`icacls /save`; Windows alone): the SIDs as the system stores them,
/// whatever its language — for the tests of what [`make_owner_only_dir`] made.
#[cfg(windows)]
pub fn dacl_of(path: &Path) -> Result<String, String> {
    imp::dacl_of(path)
}

/// The whole security descriptor of `path` in SDDL, its owner first (PowerShell's `Get-Acl`;
/// Windows alone), for the tests.
#[cfg(windows)]
pub fn security_of(path: &Path) -> Result<String, String> {
    imp::security_of(path)
}

/// The user's SID (`whoami /user`; Windows alone).
#[cfg(windows)]
pub fn user_sid() -> Result<String, String> {
    imp::user_sid()
}

/// `path` absolute in the verbatim form `\\?\` (Windows alone).
#[cfg(windows)]
pub fn verbatim(path: &Path) -> Result<std::path::PathBuf, String> {
    imp::verbatim(path)
}

#[cfg(not(any(unix, windows)))]
mod imp {
    pub(super) fn make_owner_only_dir(_path: &std::path::Path) -> Result<super::Access, String> {
        Ok(super::Access::OwnerOnly)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER: &str = "S-1-5-21-1111111111-2222222222-3333333333-1001";

    #[test]
    fn the_sid_is_read_from_whoamis_line() {
        let line = "\"host\\user\",\"S-1-5-21-1111111111-2222222222-3333333333-1001\"\r\n";
        assert_eq!(sid_of_whoami(line), Some(USER));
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
            icacls_arguments(r"\\?\D:\p\build\journal", "S-1-5-21-1-2-3-1001"),
            [
                r"\\?\D:\p\build\journal",
                "/inheritance:r",
                "/grant:r",
                "*S-1-5-21-1-2-3-1001:(OI)(CI)F",
                "*S-1-5-18:(OI)(CI)F",
                "*S-1-5-32-544:(OI)(CI)F",
                "/L",
                "/Q",
            ]
        );
    }

    /// The SDDL forms read on the administrator's Windows machine (slice WS-W2), the user's SID
    /// replaced.
    #[test]
    fn a_dacl_is_the_directorys_own_or_inherited_exactly_or_not() {
        let top = format!("D:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;{USER})");
        let top = Dacl::parse(&top).unwrap();
        assert!(top.protected() && top.is_owner_only_top(USER));
        assert!(!top.is_inherited_owner_only(USER));
        assert!(top.foreign_sids(USER).is_empty() && !top.denies_one_of_three(USER));
        // Another user's SID in the place of the user's.
        assert!(!top.is_owner_only_top("S-1-5-21-1-2-3-1002"));

        let file = format!("D:AI(A;ID;FA;;;BA)(A;ID;FA;;;SY)(A;ID;FA;;;{USER})");
        let dir = format!("D:AI(A;OICIID;FA;;;BA)(A;OICIID;FA;;;SY)(A;OICIID;FA;;;{USER})");
        for inside in [&file, &dir] {
            let dacl = Dacl::parse(inside).unwrap();
            assert!(dacl.is_inherited_owner_only(USER) && !dacl.is_owner_only_top(USER));
        }

        // The drive root's ACL a project elsewhere inherited.
        let drive = "D:(A;ID;FA;;;BA)(A;OICIIOID;GA;;;BA)(A;ID;FA;;;SY)(A;OICIIOID;GA;;;SY)\
                     (A;ID;0x1301bf;;;AU)(A;OICIIOID;SDGXGWGR;;;AU)(A;ID;0x1200a9;;;BU)\
                     (A;OICIIOID;GXGR;;;BU)";
        let drive = Dacl::parse(drive).unwrap();
        assert!(!drive.protected());
        assert!(!drive.is_owner_only_top(USER) && !drive.is_inherited_owner_only(USER));
        assert_eq!(drive.foreign_sids(USER), ["AU", "BU"]);

        // An entry of another SID beside the three, a deny entry of the user's, an entry of the
        // user's own on an inherited one, rights short of full control, a null DACL.
        let three = format!("(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;{USER})");
        let extra = format!("D:PAI{three}(A;OICI;FR;;;WD)");
        let extra = Dacl::parse(&extra).unwrap();
        assert!(!extra.is_owner_only_top(USER));
        assert_eq!(extra.foreign_sids(USER), ["WD"]);
        let deny = format!("D:P(D;OICI;FA;;;{USER}){three}");
        let deny = Dacl::parse(&deny).unwrap();
        assert!(!deny.is_owner_only_top(USER) && deny.denies_one_of_three(USER));
        let own = format!("D:AI(A;;FA;;;{USER})(A;ID;FA;;;BA)(A;ID;FA;;;SY)(A;ID;FA;;;{USER})");
        assert!(!Dacl::parse(&own).unwrap().is_inherited_owner_only(USER));
        let short = format!("D:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;{USER})");
        assert!(!Dacl::parse(&short).unwrap().is_owner_only_top(USER));
        let null = Dacl::parse("D:NO_ACCESS_CONTROL").unwrap();
        assert!(!null.protected() && !null.is_owner_only_top(USER));
        assert!(!null.is_inherited_owner_only(USER));
        // Missing one of the three; the built-in Administrator account written LA.
        let two = Dacl::parse("D:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)").unwrap();
        assert!(!two.is_owner_only_top(USER));
        let la = Dacl::parse("D:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;LA)").unwrap();
        assert!(la.is_owner_only_top("S-1-5-21-1-2-3-500"));
        assert!(!la.is_owner_only_top(USER));
        // A SACL after the DACL is left out; an entry left open is no DACL.
        let with_sacl = format!("D:PAI{three}S:(ML;;NW;;;LW)");
        assert!(Dacl::parse(&with_sacl).unwrap().is_owner_only_top(USER));
        assert_eq!(Dacl::parse("D:P(A;OICI;FA;;;SY"), None);
        assert_eq!(Dacl::parse("O:BA"), None);
    }

    #[test]
    fn the_owner_is_read_from_sddl() {
        let sddl = format!("O:{USER}G:S-1-5-21-1-2-3-513D:PAI(A;OICI;FA;;;SY)");
        assert_eq!(owner_of_sddl(&sddl), Some(USER));
        assert_eq!(owner_of_sddl("O:BAG:SYD:(A;;FA;;;SY)"), Some("BA"));
        assert_eq!(owner_of_sddl("O:DAD:(A;;FA;;;SY)"), Some("DA"));
        assert_eq!(owner_of_sddl("O:LS"), Some("LS"));
        assert_eq!(owner_of_sddl("D:(A;;FA;;;SY)"), None);
    }

    #[test]
    fn icacls_save_is_read_as_pairs_of_a_name_and_its_sddl() {
        let text = "journal\r\nD:PAI(A;OICI;FA;;;SY)\r\n\
                    journal\\units\r\nD:AI(A;OICIID;FA;;;SY)\r\n";
        assert_eq!(
            saved_entries(text),
            [
                ("journal".to_string(), "D:PAI(A;OICI;FA;;;SY)".to_string()),
                (
                    "journal\\units".to_string(),
                    "D:AI(A;OICIID;FA;;;SY)".to_string()
                ),
            ]
        );
    }

    /// `icacls`' message for a bad argument on a German system, as it wrote it to a pipe (read by
    /// slice WS-W2): `ü` is 0x81 in code page 850.
    #[test]
    fn a_console_programs_message_is_decoded_from_code_page_850() {
        assert_eq!(CP850.chars().count(), 128);
        let bytes = b"Ung\x81ltiger Parameter: \x8e\x99\x9a \xe1";
        assert_eq!(decode_console(bytes), "Ungültiger Parameter: ÄÖÜ ß");
        assert_eq!(
            decode_console("schon UTF-8: ä".as_bytes()),
            "schon UTF-8: ä"
        );
        assert!(holds_no_acl("FAT32") && holds_no_acl("exFAT") && holds_no_acl("FAT"));
        assert!(!holds_no_acl("NTFS") && !holds_no_acl("ReFS"));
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
            #[cfg(windows)]
            windows_tests::give_back(&self.0);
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
        assert_eq!(make_owner_only_dir(&dir).unwrap(), Access::OwnerOnly);
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        assert!(make_owner_only_dir(&scratch.0.join("missing")).is_err());
    }

    #[cfg(windows)]
    pub(crate) mod windows_tests {
        use super::super::*;
        use super::Scratch;
        use std::path::{Path, PathBuf};
        use std::process::Command;

        /// `icacls` with `args`, which must succeed.
        pub(crate) fn icacls(args: &[&str]) {
            let output = Command::new("icacls.exe").args(args).output().unwrap();
            assert!(
                output.status.success(),
                "icacls {args:?}: {} {}",
                output.status,
                decode_console(&output.stderr)
            );
        }

        /// Whether `icacls` with `args` succeeded.
        fn icacls_ok(args: &[&str]) -> bool {
            Command::new("icacls.exe")
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        }

        fn security(path: &Path) -> String {
            security_of(path).unwrap()
        }

        fn owner_in(sddl: &str) -> &str {
            owner_of_sddl(sddl).unwrap()
        }

        /// Gives `dir` and all it holds back to this user, so that the scratch can be removed.
        pub(crate) fn give_back(dir: &Path) {
            if let Ok(user) = user_sid() {
                let text = dir.to_string_lossy().into_owned();
                let _ = icacls_ok(&[&text, "/setowner", &format!("*{user}"), "/T", "/C", "/Q"]);
                let _ = icacls_ok(&[
                    &text,
                    "/grant",
                    &format!("*{user}:(OI)(CI)F"),
                    "/T",
                    "/C",
                    "/Q",
                ]);
            }
        }

        /// What every entry under `dir` must be: owned by the user, `SYSTEM` or the Administrators,
        /// `dir` itself by the user, protected with the three entries alone, every other entry
        /// inheriting them alone.
        pub(crate) fn assert_owner_only(dir: &Path, also: &[PathBuf]) {
            let user = user_sid().unwrap();
            let top = security(dir);
            assert_eq!(owner_in(&top), user, "{}: {top}", dir.display());
            let dacl = Dacl::parse(&top).unwrap();
            assert!(dacl.is_owner_only_top(&user), "{}: {top}", dir.display());
            assert_eq!(dacl.aces.len(), 3, "{top}");
            for path in also {
                let sddl = security(path);
                let owner = owner_in(&sddl);
                assert!(
                    [user.as_str(), "SY", "BA"].contains(&owner),
                    "{}: {sddl}",
                    path.display()
                );
                let dacl = Dacl::parse(&sddl).unwrap();
                assert!(
                    dacl.is_inherited_owner_only(&user),
                    "{}: {sddl}",
                    path.display()
                );
                assert_eq!(dacl.aces.len(), 3, "{sddl}");
            }
        }

        /// Slice WS-W2: a directory whose parent lets `Users` (`BU`) read and `Everyone` (`WD`)
        /// change what is made in it, as a second drive's root lets every authenticated user, with
        /// a directory and a file inside made before, and an entry of `Everyone`'s of its own and
        /// one on the file inside: afterwards exactly the three entries, protected, the user its
        /// owner, everything inside inheriting the three alone.
        #[test]
        fn on_windows_a_directory_outside_the_profile_is_made_its_users_alone() {
            let scratch = Scratch::new("acl");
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
            let text = dir.to_string_lossy().into_owned();
            icacls(&[&text, "/grant", "*S-1-1-0:(OI)(CI)R", "/q"]);
            let file = dir
                .join("units")
                .join("1.json")
                .to_string_lossy()
                .into_owned();
            icacls(&[&file, "/grant", "*S-1-5-32-545:R", "/q"]);
            let before = dacl_of(&dir).unwrap();
            assert!(
                before.contains(";;;BU)") && before.contains(";;;WD)"),
                "{before}"
            );

            assert_eq!(make_owner_only_dir(&dir).unwrap(), Access::OwnerOnly);
            std::fs::write(dir.join("journal.jsonl"), "").unwrap();
            let inside = [
                dir.join("units"),
                dir.join("units").join("1.json"),
                dir.join("journal.jsonl"),
            ];
            assert_owner_only(&dir, &inside);
            // Made again, it stays so; a missing directory is an error naming it.
            let top = dacl_of(&dir).unwrap();
            assert_eq!(make_owner_only_dir(&dir).unwrap(), Access::OwnerOnly);
            assert_eq!(dacl_of(&dir).unwrap(), top);
            assert_owner_only(&dir, &inside);
            let error = make_owner_only_dir(&scratch.0.join("missing")).unwrap_err();
            assert!(error.contains("missing"), "{error}");
        }

        /// An entry of a SID no account maps to any more, which `icacls /remove` refuses (1332),
        /// is taken away all the same: the DACL is set whole from its SDDL.
        #[test]
        fn on_windows_an_entry_of_a_sid_no_account_maps_to_is_taken_away() {
            let scratch = Scratch::new("orphan");
            let dir = scratch.0.join("journal");
            std::fs::create_dir_all(&dir).unwrap();
            let text = dir.to_string_lossy().replace('\'', "''");
            let script = format!(
                "$a = Get-Acl -LiteralPath '{text}'; \
                 $s = New-Object System.Security.Principal.SecurityIdentifier('S-1-5-21-1-2-3-1234'); \
                 $a.AddAccessRule((New-Object System.Security.AccessControl.FileSystemAccessRule(\
                 $s, 'Read', 'ContainerInherit,ObjectInherit', 'None', 'Allow'))); \
                 Set-Acl -LiteralPath '{text}' $a"
            );
            let output = Command::new("powershell.exe")
                .env_remove("PSModulePath")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                decode_console(&output.stderr)
            );
            let before = dacl_of(&dir).unwrap();
            assert!(before.contains(";;;S-1-5-21-1-2-3-1234)"), "{before}");
            assert_eq!(make_owner_only_dir(&dir).unwrap(), Access::OwnerOnly);
            assert_owner_only(&dir, &[]);
        }

        /// A junction inside the directory is refused before any recursive step, which would
        /// follow it out (`icacls /T` walks into a junction even with `/L`): what it points to
        /// keeps its owner and its ACL.
        #[test]
        fn on_windows_a_junction_inside_is_refused_and_its_target_left_alone() {
            let scratch = Scratch::new("inside");
            let dir = scratch.0.join("journal");
            let elsewhere = scratch.0.join("elsewhere");
            std::fs::create_dir_all(dir.join("units")).unwrap();
            std::fs::create_dir_all(&elsewhere).unwrap();
            std::fs::write(elsewhere.join("mine.txt"), "x").unwrap();
            let file = elsewhere.join("mine.txt").to_string_lossy().into_owned();
            icacls(&[&file, "/grant", "*S-1-5-32-545:R", "/q"]);
            let before = security(&elsewhere.join("mine.txt"));
            let status = Command::new("cmd.exe")
                .args(["/c", "mklink", "/J"])
                .arg(dir.join("units").join("store"))
                .arg(&elsewhere)
                .output()
                .unwrap()
                .status;
            assert!(status.success(), "mklink /J: {status}");
            let error = make_owner_only_dir(&dir).unwrap_err();
            assert!(error.contains("junction"), "{error}");
            assert_eq!(security(&elsewhere.join("mine.txt")), before);
            std::fs::remove_dir(dir.join("units").join("store")).unwrap();
        }

        /// A junction where the directory should be is refused, and what it points to is left as
        /// it was; a path past 260 characters is worked on all the same.
        #[test]
        fn on_windows_a_junction_is_refused_and_a_long_path_is_made_its_users_alone() {
            let scratch = Scratch::new("junction");
            let target = scratch.0.join("elsewhere");
            std::fs::create_dir(&target).unwrap();
            let before = dacl_of(&target).unwrap();
            let link = scratch.0.join("journal");
            let status = Command::new("cmd.exe")
                .args(["/c", "mklink", "/J"])
                .arg(&link)
                .arg(&target)
                .output()
                .unwrap()
                .status;
            assert!(status.success(), "mklink /J: {status}");
            let error = make_owner_only_dir(&link).unwrap_err();
            assert!(error.contains("junction"), "{error}");
            assert_eq!(dacl_of(&target).unwrap(), before);
            std::fs::remove_dir(&link).unwrap();

            let mut long = scratch.0.clone();
            for n in 0..8 {
                long.push(format!("a-directory-name-of-forty-characters-{n:03}"));
            }
            assert!(long.as_os_str().len() > 260);
            std::fs::create_dir_all(verbatim(&long).unwrap()).unwrap();
            std::fs::write(verbatim(&long.join("f")).unwrap(), "x").unwrap();
            assert_eq!(
                make_owner_only_dir(&verbatim(&long).unwrap()).unwrap(),
                Access::OwnerOnly
            );
            let dacl = Dacl::parse(&dacl_of(&long).unwrap()).unwrap();
            assert!(dacl.is_owner_only_top(&user_sid().unwrap()));
        }

        /// A directory planted by another account — owned by `LOCAL SERVICE` and letting
        /// `Everyone` do everything, a directory inside owned by it too — is taken over: the user
        /// its owner and the owner of what it holds, the ACL exact. Only a token that may give a
        /// file another owner can plant one, an administrator's elevated one (slice WS-W2 ran it
        /// with an ssh logon's): `cargo test -p mt-platform -- --ignored` there.
        #[test]
        #[ignore = "needs a token that may give a file another owner (an elevated administrator's)"]
        fn on_windows_a_directory_another_account_planted_is_taken_over() {
            let scratch = Scratch::new("planted");
            let dir = scratch.0.join("journal");
            std::fs::create_dir_all(dir.join("units")).unwrap();
            let text = dir.to_string_lossy().into_owned();
            let units = dir.join("units").to_string_lossy().into_owned();
            icacls(&[
                &text,
                "/inheritance:r",
                "/grant:r",
                "*S-1-1-0:(OI)(CI)F",
                "/q",
            ]);
            assert!(
                icacls_ok(&[&text, "/setowner", "*S-1-5-19", "/T", "/q"]),
                "this token cannot give a directory another owner: run it with an elevated one"
            );
            icacls(&[&units, "/grant", "*S-1-5-19:(OI)(CI)F", "/q"]);
            let planted = security(&dir);
            assert_eq!(owner_in(&planted), "LS", "{planted}");
            assert_eq!(make_owner_only_dir(&dir).unwrap(), Access::OwnerOnly);
            assert_owner_only(&dir, &[dir.join("units")]);
        }
    }
}
