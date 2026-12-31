//! Commands in messages, for the reader to paste (docs/use/cli.md, "Where the image comes from"). A path stands in them in a form that the shell passes on as it is: `sh` on macOS, and on
//! Windows both `cmd` and PowerShell. Where a path has no such form, the message names the command's
//! words and says that they are not one to paste.

use std::borrow::Cow;
use std::path::Path;

/// A word of a printed command.
#[derive(Clone, Copy, Debug)]
pub enum Word<'a> {
    /// An option: every shell passes it on as it is.
    Option(&'static str),
    /// A path, written as the shell needs it.
    Path(&'a Path),
}

/// The command `name` with `words`, for a message: between backquotes, to be pasted; or its words
/// alone, where one is a path without a form ([`form`]).
pub fn command_line(name: &str, words: &[Word]) -> String {
    let forms: Option<Vec<String>> = words
        .iter()
        .map(|word| match word {
            Word::Option(option) => Some((*option).to_string()),
            Word::Path(path) => form(path),
        })
        .collect();
    if let Some(forms) = forms {
        return format!("`{name} {}`", forms.join(" "));
    }
    let words: Vec<String> = words
        .iter()
        .map(|word| match word {
            Word::Option(option) => (*option).to_string(),
            Word::Path(path) => path.display().to_string(),
        })
        .collect();
    format!(
        "{name} with {} (not a command to paste: a shell may change a character of a path)",
        words.join(", ")
    )
}

/// The form of `path` that this system's shells pass on as `path`, `None` where there is none.
fn form(path: &Path) -> Option<String> {
    let path = path.to_str()?;
    if cfg!(windows) {
        for_windows(path)
    } else {
        for_sh(path)
    }
}

/// For `sh`: in single quotes, between which only the single quote itself has a meaning. A control
/// character has one for the terminal that it is pasted into.
fn for_sh(path: &str) -> Option<String> {
    if path.contains(char::is_control) {
        return None;
    }
    let path = no_option(path);
    Some(if is_plain(&path) {
        path.into_owned()
    } else {
        format!("'{}'", path.replace('\'', r"'\''"))
    })
}

/// For `cmd` and PowerShell at once: in double quotes, the only ones that `cmd` knows. Between them
/// `cmd` replaces what stands between two `%`, and PowerShell reads `$`, the backquote and the
/// typographic double quotes; neither has a way to write them that the other reads the same.
fn for_windows(path: &str) -> Option<String> {
    let changed = ['%', '$', '`', '"', '\u{201C}', '\u{201D}', '\u{201E}'];
    if path.contains(char::is_control) || path.contains(changed) {
        return None;
    }
    let mut path = Cow::Borrowed(without_verbatim_prefix(path));
    // A `\` before the closing quote takes the quote's meaning away.
    if path.ends_with(['\\', '/']) {
        if path.starts_with(VERBATIM) {
            return None;
        }
        let trimmed = path.trim_end_matches(['\\', '/']);
        path = Cow::Owned(if trimmed.is_empty() || trimmed.ends_with(':') {
            format!("{trimmed}/")
        } else {
            trimmed.to_string()
        });
    }
    let path = no_option(&path);
    Some(if is_plain(&path) {
        path.into_owned()
    } else {
        format!("\"{path}\"")
    })
}

/// What `canonicalize` puts before a path on Windows.
const VERBATIM: &str = r"\\?\";

/// `path` without [`VERBATIM`] where a drive letter follows: `cmd` and PowerShell pass the prefix on,
/// and the shell of Git for Windows doesn't. A name that ends with a dot or a space needs it.
fn without_verbatim_prefix(path: &str) -> &str {
    let drive = |rest: &str| {
        let head = rest.as_bytes();
        head.len() > 2 && head[0].is_ascii_alphabetic() && &head[1..3] == b":\\"
    };
    match path.strip_prefix(VERBATIM) {
        Some(rest) if drive(rest) && !rest.split('\\').any(|name| name.ends_with(['.', ' '])) => {
            rest
        }
        _ => path,
    }
}

/// `path`, which is no option even where its name begins like one.
fn no_option(path: &str) -> Cow<'_, str> {
    if path.starts_with('-') {
        Cow::Owned(format!("./{path}"))
    } else {
        Cow::Borrowed(path)
    }
}

/// Whether every shell passes `path` on as it is, without quotes.
fn is_plain(path: &str) -> bool {
    !path.is_empty()
        && path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/._-+".contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each path beside the argument that arrives: the shells of this system get the words as they
    /// are printed, and `printf` answers them, a zero byte after each.
    #[cfg(unix)]
    #[test]
    fn a_shell_passes_every_path_on_as_it_is() {
        let paths = [
            "build/kernel.mtimage",
            "/opt/many talk/corpus",
            "price $5/a.mtimage",
            "$HOME",
            "${HOME}/$(HOME)",
            "back`quote`",
            "it's",
            "'",
            "''quoted''",
            "say \"x\"",
            r"back\slash",
            r"two\\slashes",
            r"at the end\",
            "a;b&c|d<e>f",
            "*?[a-z]{b,c}",
            "~",
            "#",
            "=ls",
            "!!",
            "a!b^c",
            "%PATH%",
            " ",
            "Größe/\u{1F600}",
            "",
        ];
        let mut line = String::from("printf '%s\\0'");
        let mut expected = Vec::new();
        for path in paths {
            line += &format!(" {}", for_sh(path).unwrap());
            expected.extend(path.bytes().chain([0]));
        }
        for shell in ["/bin/sh", "/bin/bash", "/bin/dash", "/bin/zsh"] {
            if !Path::new(shell).is_file() {
                continue;
            }
            let output = std::process::Command::new(shell)
                .args(["-c", &line])
                .output()
                .unwrap();
            assert!(output.status.success(), "{shell}: {line}");
            assert_eq!(
                output.stdout.escape_ascii().to_string(),
                expected.escape_ascii().to_string(),
                "{shell}: {line}"
            );
        }
    }

    #[test]
    fn a_path_for_sh_has_quotes_where_it_needs_them() {
        for (path, form) in [
            ("build/kernel.mtimage", Some("build/kernel.mtimage")),
            ("many talk", Some("'many talk'")),
            ("it's", Some(r"'it'\''s'")),
            ("-x.mtimage", Some("./-x.mtimage")),
            ("- x", Some("'./- x'")),
            ("", Some("''")),
            ("a\tb", None),
            ("a\nb", None),
            ("a\u{1b}b", None),
        ] {
            assert_eq!(for_sh(path).as_deref(), form, "{path:?}");
        }
    }

    #[test]
    fn a_path_for_windows_reads_the_same_in_cmd_and_in_powershell() {
        for (path, form) in [
            ("build/kernel.mtimage", Some("build/kernel.mtimage")),
            ("many talk", Some("\"many talk\"")),
            (r"C:\many talk\corpus", Some(r#""C:\many talk\corpus""#)),
            (r"\\?\C:\many\corpus", Some(r#""C:\many\corpus""#)),
            // A name that only the prefix keeps, no drive, and a share.
            (r"\\?\C:\many.\corpus", Some(r#""\\?\C:\many.\corpus""#)),
            (r"\\?\Volume{1}\corpus", Some(r#""\\?\Volume{1}\corpus""#)),
            (r"\\?\UNC\host\a\b", Some(r#""\\?\UNC\host\a\b""#)),
            (r"\\host\share\corpus", Some(r#""\\host\share\corpus""#)),
            // No separator before the closing quote.
            (r"C:\src\", Some(r#""C:\src""#)),
            (r"C:\src\\", Some(r#""C:\src""#)),
            ("src/", Some("src")),
            (r"C:\", Some("\"C:/\"")),
            (r"\\?\C:\", Some("\"C:/\"")),
            (r"\", Some("/")),
            (r"\\?\Volume{1}\", None),
            (r"it's & (more) ^ !", Some(r#""it's & (more) ^ !""#)),
            ("-x.mtimage", Some("./-x.mtimage")),
            ("100%", None),
            ("price $5", None),
            ("back`quote", None),
            ("\u{201E}quoted\u{201C}", None),
            ("a\tb", None),
        ] {
            assert_eq!(for_windows(path).as_deref(), form, "{path:?}");
        }
    }

    #[test]
    fn words_without_a_form_are_not_printed_as_a_command() {
        let words = |path| [Word::Path(path), Word::Option("-o"), Word::Path(path)];
        assert_eq!(
            command_line("manytalk build", &words(Path::new("a/b"))),
            "`manytalk build a/b -o a/b`"
        );
        assert_eq!(
            command_line("manytalk build", &words(Path::new("a\tb"))),
            "manytalk build with a\tb, -o, a\tb (not a command to paste: a shell may change a \
             character of a path)"
        );
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let no_text = Path::new(std::ffi::OsStr::from_bytes(b"a\xFFb"));
            assert_eq!(form(no_text), None);
        }
    }
}
