//! The one shell-resolution kernel (`auto` mode): which shell a
//! machine runs commands under, decided by rules that hold on any
//! machine. The existence probe stays with each binary — the daemon
//! stats PATH with PATHEXT and falls back to `where.exe`, the
//! executor stats PATH the same way — but the decision itself
//! (candidate order, launcher flags, dialect) lives here once, so
//! the daemon's local runs and the executor's declared capability
//! cannot drift apart. They had: cmd flags and the `$SHELL`
//! existence check diverged between the two copies.

/// Launcher flags belong to the dialect, never to a machine:
/// PowerShell and CMD parse their own command line, POSIX shells
/// read one trailing string.
const POWERSHELL_FLAGS: [&str; 4] = ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"];
const CMD_FLAGS: [&str; 3] = ["/d", "/s", "/c"];
const POSIX_FLAGS: [&str; 1] = ["-c"];

/// The dialect key a flags/host decision routes on (`powershell` /
/// `cmd` / `posix`) — the same strings the hello frame declares.
pub fn flags_for(dialect: &str) -> Vec<String> {
    let flags: &[&str] = match dialect {
        "powershell" => &POWERSHELL_FLAGS,
        "cmd" => &CMD_FLAGS,
        _ => &POSIX_FLAGS,
    };
    flags.iter().map(|flag| (*flag).to_owned()).collect()
}

/// The executable's own filename picks the dialect, so an arbitrary
/// path maps exactly like its preset twin; anything else is POSIX.
pub fn dialect_of(executable: &str) -> &'static str {
    let last = executable.rsplit(['/', '\\']).next().unwrap_or(executable);
    let lower = last.to_ascii_lowercase();
    let base = lower.strip_suffix(".exe").unwrap_or(&lower);
    match base {
        "pwsh" | "powershell" => "powershell",
        "cmd" => "cmd",
        _ => "posix",
    }
}

/// One resolved shell for `auto` mode: executable, launcher flags
/// and the dialect key, ready for spawn and for the hello frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoShell {
    pub executable: String,
    pub launcher_args: Vec<String>,
    pub dialect: &'static str,
}

fn entry(executable: &str, dialect: &'static str) -> AutoShell {
    AutoShell {
        executable: executable.to_owned(),
        launcher_args: flags_for(dialect),
        dialect,
    }
}

/// The `auto` walk: newest first on Windows (`pwsh`, then the
/// inbox `powershell`, then `cmd` unconditionally); `$SHELL` when
/// it resolves, else `/bin/sh`, on unix. `has` is the caller's
/// existence probe over PATH names and paths alike.
pub fn resolve_auto(
    is_windows: bool,
    shell_env: Option<&str>,
    has: &dyn Fn(&str) -> bool,
) -> AutoShell {
    if is_windows {
        if has("pwsh") {
            return entry("pwsh", "powershell");
        }
        if has("powershell") {
            return entry("powershell", "powershell");
        }
        return entry("cmd", "cmd");
    }
    if let Some(shell) = shell_env.filter(|shell| !shell.is_empty())
        && has(shell)
    {
        return entry(shell, dialect_of(shell));
    }
    entry("/bin/sh", "posix")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn any(_: &str) -> bool {
        true
    }

    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn windows_prefers_pwsh_then_powershell_then_cmd() {
        let shell = resolve_auto(true, None, &any);
        assert_eq!(shell.executable, "pwsh");
        assert_eq!(shell.dialect, "powershell");
        assert_eq!(shell.launcher_args, flags_for("powershell"));

        let only_ps = |name: &str| name == "powershell";
        let shell = resolve_auto(true, None, &only_ps);
        assert_eq!(shell.executable, "powershell");

        let shell = resolve_auto(true, None, &none);
        assert_eq!(shell.executable, "cmd");
        assert_eq!(shell.dialect, "cmd");
        assert_eq!(shell.launcher_args, vec!["/d", "/s", "/c"]);
    }

    #[test]
    fn unix_honours_a_resolving_shell_env_else_bin_sh() {
        let shell = resolve_auto(false, Some("/usr/bin/zsh"), &any);
        assert_eq!(shell.executable, "/usr/bin/zsh");
        assert_eq!(shell.dialect, "posix");
        assert_eq!(shell.launcher_args, vec!["-c"]);

        let shell = resolve_auto(false, Some("/usr/bin/zsh"), &none);
        assert_eq!(shell.executable, "/bin/sh");

        let shell = resolve_auto(false, None, &any);
        assert_eq!(shell.executable, "/bin/sh");
    }

    #[test]
    fn dialect_comes_from_the_file_name() {
        assert_eq!(dialect_of("pwsh"), "powershell");
        assert_eq!(dialect_of("C:\\Tools\\PowerShell\\pwsh.exe"), "powershell");
        assert_eq!(dialect_of("/usr/bin/powershell"), "powershell");
        assert_eq!(dialect_of("cmd"), "cmd");
        assert_eq!(dialect_of("bash"), "posix");
        assert_eq!(dialect_of("/bin/sh"), "posix");
    }
}
