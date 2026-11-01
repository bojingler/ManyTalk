//! The path rules of `fileWrite` under `manytalk serve --sources-dir` (ADR-021 D.6, D.8; slice
//! WS-E8.4): which files an image may write — and read back — inside the one directory the
//! command grants.
//!
//! The grant is a directory, `root`, which the host canonicalises once. Inside it the image may
//! name exactly the Tonel source files of a package directory, one level deep:
//!
//! | Path (relative to `root`) | File |
//! |---|---|
//! | `<Package>/<Class>.class.st` | a class's file |
//! | `<Package>/<Class>.extension.st` | a package's extension methods on a class of another package |
//! | `<Package>/package.st` | a package's manifest |
//!
//! `<Package>` is a package name — ASCII letters, digits, `-` and `_`, not starting with `-` —
//! and `<Class>` a class name — an ASCII letter, then letters, digits and `_`. The image passes
//! the path absolute (the canonical root it was given, then the two components) or relative to
//! the root; either way it must have exactly those two components after the root: no `.`, no
//! `..`, no further directory, no other file name. The package directory, when it exists, must be
//! a directory that canonicalises to `root/<Package>` — a symbolic link leading elsewhere is
//! refused —, and the file, when it exists, must be a regular file (a symbolic link or a
//! directory there is refused). A package directory that does not exist yet (a package the image
//! defined) may be created, one level under the root, by the write itself. On Windows, where the
//! granted root is a verbatim path (`\\?\C:\…`), a package or class named after a device (`CON`,
//! `NUL`, …; [`is_windows_device_name`]) is refused as well, and a junction inside the root is
//! refused as a symbolic link is, since it canonicalises elsewhere (ADR-024 B.5).
//!
//! Which packages are the image's — loaded or defined — is the image's knowledge, not the
//! host's: the image's writer (`SourcesWriter`, `corpus/Web-Tools`) names only the packages
//! `PackageManager` knows. These rules are the host's confinement: whatever the image names, a
//! write stays a Tonel file of a package directory inside the granted directory. Error messages
//! name no path (SECURITY.md: no data in error messages).

use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::error::{NetError, NetErrorKind};

/// The kind of Tonel file a path names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceFileKind {
    /// `<Package>/<Class>.class.st`.
    Class,
    /// `<Package>/<Class>.extension.st`.
    Extension,
    /// `<Package>/package.st`.
    Package,
}

/// A file `fileWrite` may write (or read back) under a granted directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    /// The file's path: the canonical root, the package directory, the file name.
    pub path: PathBuf,
    /// The package directory's name.
    pub package: String,
    /// The class a class or extension file belongs to; `None` for `package.st`.
    pub class: Option<String>,
    /// What the file is.
    pub kind: SourceFileKind,
    /// Whether the package directory exists (a write creates it otherwise).
    pub directory_exists: bool,
    /// Whether the file exists.
    pub file_exists: bool,
}

/// A refusal of the rules: an invalid argument that names no path.
fn refused(reason: &str) -> NetError {
    NetError::new(
        NetErrorKind::InvalidArgument,
        format!("the source file is refused: {reason}"),
    )
}

/// Whether `name` may name a package directory: ASCII letters, digits, `-` and `_`, at least one,
/// not starting with `-` (Tonel's package names: `Kernel-Objects`, `Web-Tools`, `SUnit`).
pub fn is_package_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Whether `name` may name a class: an ASCII letter, then ASCII letters, digits and `_`.
pub fn is_class_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= 255
        && bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Whether `name` — a package directory's name or a class file's stem — is one of the device names
/// Windows reserves in any case and before any extension: `AUX`, `CON`, `NUL`, `PRN`, `COM0` to
/// `COM9`, `LPT0` to `LPT9` (ADR-024 B.5). Such a name is a valid package or class name, and under
/// the verbatim root a write would make the file, which Git and the Win32 tools then cannot handle,
/// so on Windows [`source_file`] refuses it; elsewhere it is an ordinary name.
pub fn is_windows_device_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    match upper.as_str() {
        "AUX" | "CON" | "NUL" | "PRN" => true,
        _ => {
            let bytes = upper.as_bytes();
            bytes.len() == 4
                && (upper.starts_with("COM") || upper.starts_with("LPT"))
                && bytes[3].is_ascii_digit()
        }
    }
}

/// The kind and the class of a file name inside a package directory, or `None` for any other
/// name.
pub fn source_file_name(name: &str) -> Option<(SourceFileKind, Option<String>)> {
    if name == "package.st" {
        return Some((SourceFileKind::Package, None));
    }
    for (suffix, kind) in [
        (".class.st", SourceFileKind::Class),
        (".extension.st", SourceFileKind::Extension),
    ] {
        if let Some(class) = name.strip_suffix(suffix)
            && is_class_name(class)
        {
            return Some((kind, Some(class.to_string())));
        }
    }
    None
}

/// Resolves `path` — absolute, under `root`, or relative to it — to a Tonel source file inside
/// the granted directory `root` under the rules of this module. `root` must exist and be a
/// directory; it is canonicalised here. Nothing is created or written.
pub fn source_file(root: &Path, path: &Path) -> Result<SourceFile, NetError> {
    let root = root
        .canonicalize()
        .map_err(|_| refused("the granted directory is not available"))?;
    if !root.is_dir() {
        return Err(refused("the granted directory is not a directory"));
    }
    let relative = if path.is_absolute() {
        path.strip_prefix(&root)
            .map_err(|_| refused("it is outside the granted directory"))?
    } else {
        path
    };
    let mut names = Vec::with_capacity(2);
    for component in relative.components() {
        match component {
            Component::Normal(name) => match name.to_str() {
                Some(name) => names.push(name),
                None => return Err(refused("its name is not UTF-8")),
            },
            _ => {
                return Err(refused(
                    "only <Package>/<Class>.class.st, <Package>/<Class>.extension.st and <Package>/package.st are written",
                ));
            }
        }
    }
    let [package, file_name] = names.as_slice() else {
        return Err(refused(
            "only <Package>/<Class>.class.st, <Package>/<Class>.extension.st and <Package>/package.st are written",
        ));
    };
    if !is_package_name(package) {
        return Err(refused(
            "the package directory's name is not a package name",
        ));
    }
    let Some((kind, class)) = source_file_name(file_name) else {
        return Err(refused(
            "only <Class>.class.st, <Class>.extension.st and package.st files are written",
        ));
    };
    if cfg!(windows)
        && (is_windows_device_name(package) || class.as_deref().is_some_and(is_windows_device_name))
    {
        return Err(refused("the name is one of Windows' device names"));
    }
    let directory = root.join(package);
    let directory_exists = match fs::symlink_metadata(&directory) {
        Ok(_) => {
            let canonical = directory
                .canonicalize()
                .map_err(|_| refused("the package directory is not available"))?;
            if canonical != directory || !canonical.is_dir() {
                return Err(refused(
                    "the package directory is not a directory inside the granted directory",
                ));
            }
            true
        }
        Err(_) => false,
    };
    let file = directory.join(file_name);
    let file_exists = match fs::symlink_metadata(&file) {
        Ok(meta) if meta.file_type().is_file() => true,
        Ok(_) => return Err(refused("an entry that is not a regular file has its name")),
        Err(_) => false,
    };
    Ok(SourceFile {
        path: file,
        package: (*package).to_string(),
        class,
        kind,
        directory_exists,
        file_exists,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory under the system's temporary directory, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!(
                "mt-net-sources-{name}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir.canonicalize().unwrap())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn names_follow_tonel() {
        for good in ["Kernel-Objects", "Web-Tools", "SUnit", "A", "x_1"] {
            assert!(is_package_name(good), "{good}");
        }
        for bad in [
            "",
            "-Leading",
            "..",
            ".",
            "a/b",
            "a b",
            "Kernel.Objects",
            "é",
        ] {
            assert!(!is_package_name(bad), "{bad:?}");
        }
        for good in ["Object", "ToolSession", "A1", "x_y"] {
            assert!(is_class_name(good), "{good}");
        }
        for bad in ["", "1A", "_A", "A-B", "A.B", "A b"] {
            assert!(!is_class_name(bad), "{bad:?}");
        }
        assert_eq!(
            source_file_name("Foo.class.st"),
            Some((SourceFileKind::Class, Some("Foo".to_string())))
        );
        assert_eq!(
            source_file_name("Foo.extension.st"),
            Some((SourceFileKind::Extension, Some("Foo".to_string())))
        );
        assert_eq!(
            source_file_name("package.st"),
            Some((SourceFileKind::Package, None))
        );
        for bad in [
            "Foo.st",
            ".class.st",
            "Foo.class.st.bak",
            "foo.txt",
            "Foo-Bar.class.st",
            "package.st~",
        ] {
            assert_eq!(source_file_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn class_extension_and_package_files_inside_the_root_are_admitted() {
        let scratch = Scratch::new("admitted");
        let root = &scratch.0;
        fs::create_dir(root.join("Kernel-Objects")).unwrap();
        fs::write(root.join("Kernel-Objects/Object.class.st"), b"x").unwrap();
        // Absolute under the root, relative, existing and new files, a new package directory.
        let existing = source_file(root, &root.join("Kernel-Objects/Object.class.st")).unwrap();
        assert_eq!(existing.path, root.join("Kernel-Objects/Object.class.st"));
        assert_eq!(existing.kind, SourceFileKind::Class);
        assert_eq!(existing.class.as_deref(), Some("Object"));
        assert_eq!(existing.package, "Kernel-Objects");
        assert!(existing.directory_exists && existing.file_exists);
        let fresh = source_file(root, Path::new("Kernel-Objects/Fresh.class.st")).unwrap();
        assert!(fresh.directory_exists && !fresh.file_exists);
        let extension =
            source_file(root, Path::new("Kernel-Objects/Integer.extension.st")).unwrap();
        assert_eq!(extension.kind, SourceFileKind::Extension);
        let manifest = source_file(root, &root.join("New-Package/package.st")).unwrap();
        assert_eq!(manifest.kind, SourceFileKind::Package);
        assert_eq!(manifest.class, None);
        assert!(!manifest.directory_exists && !manifest.file_exists);
        // The root may be named through a non-canonical spelling, and a `.` inside the path names
        // the same file (`Path::components` drops it).
        let dotted = root.join(".").join("Kernel-Objects");
        assert_eq!(
            source_file(&root.join("."), &dotted.join("Object.class.st")).unwrap(),
            existing
        );
    }

    #[test]
    fn everything_else_is_refused() {
        let scratch = Scratch::new("refused");
        let root = &scratch.0;
        fs::create_dir(root.join("Pkg")).unwrap();
        let outside = root.parent().unwrap().join("Outside.class.st");
        // The `..` spelled out with the platform's separator: under Windows' verbatim root `join`
        // would resolve it before the rules see it (ADR-024 C.1).
        let up_and_back = PathBuf::from(format!(
            "{}{sep}Pkg{sep}..{sep}Pkg{sep}Object.class.st",
            root.display(),
            sep = std::path::MAIN_SEPARATOR
        ));
        for path in [
            outside.clone(),
            root.join("Object.class.st"),
            root.join("Pkg/Sub/Object.class.st"),
            up_and_back,
            root.join("Pkg/notes.txt"),
            root.join("Pkg/Object.st"),
            root.join("Pkg/1Bad.class.st"),
            root.join(".git/config"),
            root.join("-Pkg/Object.class.st"),
            PathBuf::from("../Pkg/Object.class.st"),
            PathBuf::from("/etc/passwd"),
            PathBuf::from(""),
            PathBuf::from("Pkg"),
        ] {
            let error = source_file(root, &path).unwrap_err();
            assert_eq!(error.kind, NetErrorKind::InvalidArgument, "{path:?}");
            assert!(
                !error.message.contains(root.to_str().unwrap()),
                "a refusal names no path: {}",
                error.message
            );
        }
        // No granted directory, or one that is a file.
        assert!(source_file(&root.join("absent"), Path::new("Pkg/A.class.st")).is_err());
        fs::write(root.join("file"), b"x").unwrap();
        assert!(source_file(&root.join("file"), Path::new("Pkg/A.class.st")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn symbolic_links_do_not_lead_out_of_the_root() {
        let scratch = Scratch::new("links");
        let root = &scratch.0.join("root");
        let elsewhere = &scratch.0.join("elsewhere");
        fs::create_dir_all(root.join("Pkg")).unwrap();
        fs::create_dir_all(elsewhere).unwrap();
        fs::write(elsewhere.join("Secret.class.st"), b"secret").unwrap();
        // A package directory that is a link to another directory.
        std::os::unix::fs::symlink(elsewhere, root.join("Linked")).unwrap();
        assert!(source_file(root, Path::new("Linked/Secret.class.st")).is_err());
        // A file that is a link, inside a real package directory.
        std::os::unix::fs::symlink(
            elsewhere.join("Secret.class.st"),
            root.join("Pkg/Secret.class.st"),
        )
        .unwrap();
        assert!(source_file(root, Path::new("Pkg/Secret.class.st")).is_err());
        // A directory where a file is expected.
        fs::create_dir(root.join("Pkg/Dir.class.st")).unwrap();
        assert!(source_file(root, Path::new("Pkg/Dir.class.st")).is_err());
    }

    /// ADR-024 B.5: Windows' way out of a directory that needs no privilege is a junction, which
    /// canonicalises elsewhere and is refused as a symbolic link is on Unix.
    #[cfg(windows)]
    #[test]
    fn junctions_do_not_lead_out_of_the_root() {
        let scratch = Scratch::new("junctions");
        let root = &scratch.0.join("root");
        let elsewhere = &scratch.0.join("elsewhere");
        fs::create_dir_all(root.join("Pkg")).unwrap();
        fs::create_dir_all(elsewhere).unwrap();
        fs::write(elsewhere.join("Secret.class.st"), b"secret").unwrap();
        // `mklink` takes the paths without the verbatim prefix that `canonicalize` gave them.
        let plain = |path: &Path| {
            let text = path.to_str().unwrap();
            PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text))
        };
        let made = std::process::Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(plain(&root.join("Linked")))
            .arg(plain(elsewhere))
            .output()
            .unwrap();
        assert!(
            made.status.success(),
            "{}",
            String::from_utf8_lossy(&made.stderr)
        );
        assert!(source_file(root, Path::new("Linked/Secret.class.st")).is_err());
        fs::create_dir(root.join("Pkg/Dir.class.st")).unwrap();
        assert!(source_file(root, Path::new("Pkg/Dir.class.st")).is_err());
    }

    #[test]
    fn windows_device_names_are_named() {
        for device in ["CON", "con", "Nul", "AUX", "prn", "Com1", "LPT9", "com0"] {
            assert!(is_windows_device_name(device), "{device}");
        }
        for name in [
            "Console", "Null", "COM", "COM10", "LPT", "Aux1", "Prn_", "Object",
        ] {
            assert!(!is_windows_device_name(name), "{name}");
        }
    }

    /// ADR-024 B.5: a device name is a valid package or class name, refused on Windows only.
    #[test]
    fn device_names_are_refused_on_windows_alone() {
        let scratch = Scratch::new("devices");
        let root = &scratch.0;
        fs::create_dir(root.join("Pkg")).unwrap();
        for path in [
            "Pkg/Con.class.st",
            "Nul/package.st",
            "Pkg/LPT1.extension.st",
        ] {
            let answer = source_file(root, Path::new(path));
            assert_eq!(answer.is_err(), cfg!(windows), "{path}: {answer:?}");
        }
    }
}
