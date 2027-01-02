use oreslang_format::{format_source, format_source_with_mtd, format_source_with_named_colons, FormatError};
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdout, Command, ExitCode, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use std::time::{SystemTime, UNIX_EPOCH};

const HELP: &str = r#"oresfmt - the canonical Oreslang formatter

USAGE:
    oresfmt [--dry-run | --write | --check | --stdout | --analyze] [safety flags] <path>...
    oresfmt [--check] -

MODES:
    --dry-run   Preview changes without modifying files (default)
    --write     Rewrite files in place after Git safety checks
    --check     Do not write files; exit 1 if any input is not canonical
    --stdout    Print one formatted file to stdout instead of writing it
    --analyze   EXPERIMENTAL: delegate to ORESLANG_BIN --analyze (explicit executable required)
                Compiler effect-inference support is not established
                Limits each file to ORESFMT_ANALYZE_TIMEOUT_SECS (default: 300)

MIGRATION:
    --named-colons  Prefer colon labels on simple bare calls
    --insert-mtd  Insert optional 'mtd' before bare class/actor methods

WRITE SAFETY:
    --ok-to-mod-dirty-files
                Allow --write to modify tracked files with staged/unstaged changes
    --ok-to-mod-untracked-files
                Allow --write to modify untracked or ignored files
    --ok-to-mod-outside-git
                Allow --write outside a Git worktree

OTHER:
    -h, --help  Print help
    -V, --version
                Print version
    --          Stop option parsing; remaining arguments are filesystem paths

PATHS:
    Files are formatted directly. Directories are traversed recursively and
    *.atto and legacy *.ores files are selected. '-' reads stdin and writes stdout.

There are intentionally no general style flags or configuration files.
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    DryRun,
    Write,
    Check,
    Stdout,
    Analyze,
}

#[derive(Debug, Clone, Copy, Default)]
struct WritePolicy {
    allow_dirty_tracked: bool,
    allow_untracked: bool,
    allow_outside_git: bool,
}

#[derive(Debug)]
enum GitFileState {
    CleanTracked,
    DirtyTracked(String),
    UntrackedOrIgnored,
    OutsideGit,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("oresfmt: {err}");
            // Syntax/formatting rejection is an ordinary input failure.
            // Keep usage, Git-policy, filesystem and process failures distinct.
            let rejected = err.is::<FormatError>() || err.is::<FileFormatError>();
            ExitCode::from(if rejected { 1 } else { 2 })
        }
    }
}

/// A source rejection attributed to the file that caused it, so a multi-file
/// run names the offending path. Still exit status 1 (rejected source).
#[derive(Debug)]
struct FileFormatError {
    path: PathBuf,
    inner: FormatError,
}

impl std::fmt::Display for FileFormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.inner)
    }
}

impl std::error::Error for FileFormatError {}

#[derive(Clone, Copy, Default)]
struct Style {
    insert_mtd: bool,
    named_colons: bool,
}

impl Style {
    fn format(self, input: &str) -> Result<String, FormatError> {
        if self.named_colons {
            format_source_with_named_colons(input, self.insert_mtd)
        } else if self.insert_mtd {
            format_source_with_mtd(input)
        } else {
            format_source(input)
        }
    }
}

fn format_file(path: &Path, input: &str, style: Style) -> Result<String, FileFormatError> {
    let result = style.format(input);
    result.map_err(|inner| FileFormatError {
        path: path.to_path_buf(),
        inner,
    })
}

fn run() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut mode = Mode::DryRun;
    let mut style = Style::default();
    let mut explicit_mode: Option<&'static str> = None;
    let mut policy = WritePolicy::default();
    let mut paths = Vec::new();
    let mut parse_options = true;

    for arg in env::args_os().skip(1) {
        if parse_options && arg == OsStr::new("--") {
            parse_options = false;
            continue;
        }

        if parse_options {
            if let Some(arg) = arg.to_str() {
                match arg {
                    "--dry-run" => {
                        select_mode(&mut mode, &mut explicit_mode, Mode::DryRun, "--dry-run")?
                    }
                    "--write" => {
                        select_mode(&mut mode, &mut explicit_mode, Mode::Write, "--write")?
                    }
                    "--check" => {
                        select_mode(&mut mode, &mut explicit_mode, Mode::Check, "--check")?
                    }
                    "--analyze" => {
                        select_mode(&mut mode, &mut explicit_mode, Mode::Analyze, "--analyze")?
                    }
                    "--stdout" => {
                        select_mode(&mut mode, &mut explicit_mode, Mode::Stdout, "--stdout")?
                    }
                    "--insert-mtd" => style.insert_mtd = true,
                    "--named-colons" => style.named_colons = true,
                    "--ok-to-mod-dirty-files" => policy.allow_dirty_tracked = true,
                    "--ok-to-mod-untracked-files" => policy.allow_untracked = true,
                    "--ok-to-mod-outside-git" => policy.allow_outside_git = true,
                    "-h" | "--help" => {
                        io::stdout().write_all(HELP.as_bytes())?;
                        return Ok(ExitCode::SUCCESS);
                    }
                    "-V" | "--version" => {
                        writeln!(io::stdout(), "oresfmt {}", env!("CARGO_PKG_VERSION"))?;
                        return Ok(ExitCode::SUCCESS);
                    }
                    _ if arg.starts_with('-') && arg != "-" => {
                        return Err(format!("unknown option: {arg}").into());
                    }
                    _ => {
                        paths.push(PathBuf::from(arg));
                        continue;
                    }
                }
                continue;
            }
        }

        // Non-UTF-8 arguments are valid filesystem paths. They cannot match
        // textual options, so preserve their raw OsString bytes.
        paths.push(PathBuf::from(arg));
    }

    if paths.is_empty() {
        return Err(
            "no input paths; pass one or more .atto/.ores files or directories, or '-' for stdin"
                .into(),
        );
    }

    if mode != Mode::Write
        && (policy.allow_dirty_tracked || policy.allow_untracked || policy.allow_outside_git)
    {
        return Err("write-safety override flags require --write".into());
    }

    if mode == Mode::Analyze && style.named_colons {
        return Err("--named-colons cannot be combined with --analyze".into());
    }
    if mode == Mode::Analyze && style.insert_mtd {
        return Err("--insert-mtd cannot be combined with --analyze".into());
    }

    let has_stdin = paths
        .iter()
        .any(|path| path.as_os_str() == std::ffi::OsStr::new("-"));
    if has_stdin && paths.len() != 1 {
        return Err("'-' cannot be combined with filesystem paths".into());
    }

    if has_stdin {
        if mode == Mode::Write || mode == Mode::Analyze {
            return Err("--write/--analyze cannot be used with stdin".into());
        }

        let mut input = String::new();
        io::stdin().read_to_string(&mut input)?;
        reject_oversized("stdin", &input)?;
        let formatted = style.format(&input)?;

        if mode == Mode::Check {
            return Ok(if formatted == input {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            });
        }

        io::stdout().write_all(formatted.as_bytes())?;
        return Ok(ExitCode::SUCCESS);
    }

    if mode == Mode::Stdout {
        if paths.len() != 1 || !paths[0].is_file() {
            return Err("--stdout requires exactly one filesystem file".into());
        }
        // Reuse the normal path verifier: --stdout must not bypass the
        // extension and symlink rules used by --check and --write.
        let verified = collect_files(&paths)?;
        let input = fs::read_to_string(&verified[0])?;
        reject_oversized(&verified[0].display().to_string(), &input)?;
        let formatted = format_file(&verified[0], &input, style)?;
        io::stdout().write_all(formatted.as_bytes())?;
        return Ok(ExitCode::SUCCESS);
    }

    // Exit 2 means "inconclusive" in analyze mode, so a run that analyzed nothing
    // must not be able to report it. Argument errors above remain usage errors.
    let files = match collect_files(&paths) {
        Ok(files) => files,
        Err(error) if mode == Mode::Analyze => return Ok(analysis_setup_failure(error)),
        Err(error) => return Err(error),
    };

    match mode {
        Mode::Analyze => Ok(run_analysis(files).unwrap_or_else(analysis_setup_failure)),
        Mode::DryRun => {
            for path in files {
                let input = fs::read_to_string(&path)?;
                reject_oversized(&path.display().to_string(), &input)?;
                reject_oversized(&path.display().to_string(), &input)?;
                let formatted = format_file(&path, &input, style)?;
                if formatted != input {
                    println!("would format {}", path.display());
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Mode::Check => {
            let mut dirty = false;
            for path in files {
                let input = fs::read_to_string(&path)?;
                reject_oversized(&path.display().to_string(), &input)?;
                // Report *every* formatter rejection, not just the first
                // one, while preserving syntax failure exit code 1.
                // I/O failures still stop immediately with exit code 2.
                match format_file(&path, &input, style) {
                    Ok(formatted) if formatted != input => {
                        eprintln!("needs formatting: {}", path.display());
                        dirty = true;
                    }
                    Ok(_) => {}
                    Err(error) => {
                        eprintln!("oresfmt: rejected {}: {error}", path.display());
                        dirty = true;
                    }
                }
            }
            Ok(if dirty {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            })
        }
        Mode::Write => write_files(files, policy, style),
        Mode::Stdout => unreachable!("handled above"),
    }
}

fn select_mode(
    mode: &mut Mode,
    explicit_mode: &mut Option<&'static str>,
    next: Mode,
    flag: &'static str,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(previous) = *explicit_mode {
        if previous != flag {
            return Err(format!("{previous} cannot be combined with {flag}").into());
        }
    }

    *mode = next;
    *explicit_mode = Some(flag);
    Ok(())
}

fn write_files(
    files: Vec<PathBuf>,
    policy: WritePolicy,
    style: Style,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut changes = Vec::new();

    for path in files {
        let input = fs::read_to_string(&path)?;
        reject_oversized(&path.display().to_string(), &input)?;
        let formatted = format_file(&path, &input, style)?;
        if formatted != input {
            changes.push((path, input, formatted));
        }
    }

    // Validate the entire write set first. A refusal on the last file must not
    // leave the workspace half-formatted.
    for (path, _, _) in &changes {
        enforce_write_policy(path, policy)?;
    }

    // Re-read the whole write set after Git preflight. This catches editors,
    // generators, hooks, or path substitutions that changed a target while
    // formatting was being prepared, before any write begins.
    for (path, original, _) in &changes {
        revalidate_write_target(path, original)?;
    }

    for (path, original, formatted) in changes {
        // Narrow the remaining TOCTOU window by validating each target again
        // immediately before its write. In particular, refuse if a path or one
        // of its parent directories was replaced by a symlink after preflight.
        revalidate_write_target(&path, &original)?;
        write_atomically(&path, &original, &formatted)?;
        println!("formatted {}", path.display());
    }

    Ok(ExitCode::SUCCESS)
}

/// Linux directory descriptors that cannot be redirected by a later path
/// change. Each component is opened relative to its parent without following
/// symlinks, and the replacement never resolves the full path again.
#[cfg(target_os = "linux")]
mod pinned_directory {
    use super::*;
    use std::ffi::{CString, OsStr, c_char, c_int};
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;

    const O_RDONLY: c_int = 0;
    const O_WRONLY: c_int = 1;
    const O_CREAT: c_int = 0o100;
    const O_EXCL: c_int = 0o200;
    const O_NONBLOCK: c_int = 0o4000;
    const O_CLOEXEC: c_int = 0o2000000;

    // These two flags have different values per architecture. A wrong value
    // would silently follow symlinks, so an unlisted architecture must not
    // build rather than guess.
    #[cfg(any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "riscv64",
        target_arch = "loongarch64",
        target_arch = "s390x"
    ))]
    const DIRECTORY_AND_NOFOLLOW: (c_int, c_int) = (0o200000, 0o400000);
    #[cfg(any(
        target_arch = "arm",
        target_arch = "aarch64",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    ))]
    const DIRECTORY_AND_NOFOLLOW: (c_int, c_int) = (0o40000, 0o100000);
    const O_DIRECTORY: c_int = DIRECTORY_AND_NOFOLLOW.0;
    const O_NOFOLLOW: c_int = DIRECTORY_AND_NOFOLLOW.1;

    unsafe extern "C" {
        fn openat(dirfd: c_int, pathname: *const c_char, flags: c_int, ...) -> c_int;
        fn renameat(
            olddirfd: c_int,
            oldpath: *const c_char,
            newdirfd: c_int,
            newpath: *const c_char,
        ) -> c_int;
        fn unlinkat(dirfd: c_int, pathname: *const c_char, flags: c_int) -> c_int;
        fn flistxattr(fd: c_int, list: *mut c_char, size: usize) -> isize;
    }

    fn checked_name(name: &OsStr) -> io::Result<CString> {
        CString::new(name.as_bytes())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "embedded NUL in name"))
    }

    fn check(result: c_int) -> io::Result<c_int> {
        if result < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(result)
        }
    }

    fn open_relative(dir: &fs::File, name: &OsStr, flags: c_int) -> io::Result<fs::File> {
        let name = checked_name(name)?;
        let mode: std::ffi::c_uint = 0o600;
        // SAFETY: name is NUL-terminated, dir is a live descriptor, and mode
        // is only read when flags contain O_CREAT.
        let fd = check(unsafe {
            openat(
                dir.as_raw_fd(),
                name.as_ptr(),
                flags | O_NOFOLLOW | O_CLOEXEC,
                mode,
            )
        })?;
        // SAFETY: a successful openat returned a new descriptor we now own.
        Ok(unsafe { fs::File::from_raw_fd(fd) })
    }

    pub(super) fn open_parent(path: &Path) -> io::Result<fs::File> {
        let parent = path.parent().unwrap_or(Path::new(""));
        let mut dir = fs::File::open(if parent.is_absolute() { "/" } else { "." })?;
        for component in parent.components() {
            match component {
                Component::RootDir | Component::CurDir => {}
                Component::Normal(name) => {
                    dir = open_relative(&dir, name, O_RDONLY | O_DIRECTORY)?;
                }
                Component::ParentDir | Component::Prefix(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!(
                            "unsafe parent directory component in write path: {}",
                            path.display()
                        ),
                    ));
                }
            }
        }
        Ok(dir)
    }

    /// Check the source through the pinned directory and return its mode.
    fn confirm_source(
        dir: &fs::File,
        name: &OsStr,
        original: &str,
    ) -> Result<fs::Permissions, Box<dyn std::error::Error>> {
        let mut source = open_relative(dir, name, O_RDONLY | O_NONBLOCK)?;
        let metadata = source.metadata()?;
        let mode = metadata.permissions().mode();
        if !metadata.is_file() || mode & 0o7000 != 0 {
            return Err("refusing source replaced by a special file".into());
        }
        // SAFETY: a null list with size zero only asks for the byte count.
        let attributes = unsafe { flistxattr(source.as_raw_fd(), std::ptr::null_mut(), 0) };
        if attributes < 0 {
            return Err(io::Error::last_os_error().into());
        }
        if attributes != 0 {
            return Err("refusing source with extended attributes or ACLs".into());
        }
        let mut current = Vec::new();
        source.read_to_end(&mut current)?;
        if current != original.as_bytes() {
            return Err("refusing source changed before replacement".into());
        }
        Ok(fs::Permissions::from_mode(mode & 0o777))
    }

    pub(super) fn replace(
        path: &Path,
        original: &str,
        formatted: &str,
        staging: &OsStr,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let name = path.file_name().ok_or("write target has no file name")?;
        let dir = open_parent(path)?;
        let mut staged = open_relative(&dir, staging, O_WRONLY | O_CREAT | O_EXCL)?;
        let staging = checked_name(staging)?;
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            staged.write_all(formatted.as_bytes())?;
            staged.set_permissions(confirm_source(&dir, name, original)?)?;
            let target = checked_name(name)?;
            // SAFETY: the descriptor is live and both names are
            // NUL-terminated and relative to it.
            check(unsafe {
                renameat(
                    dir.as_raw_fd(),
                    staging.as_ptr(),
                    dir.as_raw_fd(),
                    target.as_ptr(),
                )
            })?;
            Ok(())
        })();
        if result.is_err() {
            // SAFETY: as above. Failure leaves only our own staging file.
            let _ = unsafe { unlinkat(dir.as_raw_fd(), staging.as_ptr(), 0) };
        }
        result
    }
}

/// Replace `path` via a private same-directory temporary file and rename,
/// so hard-linked siblings are untouched and a short write cannot truncate
/// the source. Ordinary mode bits are copied to the replacement.
fn write_atomically(
    path: &Path,
    original: &str,
    formatted: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let staging = format!(".oresfmt-{}-{nonce}.tmp", std::process::id());
    #[cfg(target_os = "linux")]
    return pinned_directory::replace(path, original, formatted, staging.as_ref());
    #[cfg(not(target_os = "linux"))]
    {
        // `revalidate_write_target` has just compared the original bytes.
        let _ = original;
        replace_by_path(path, formatted, &staging)
    }
}

#[cfg(not(target_os = "linux"))]
fn replace_by_path(
    path: &Path,
    formatted: &str,
    staging: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let staging = parent.join(staging);
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        fs::write(&staging, formatted)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(path)?.permissions().mode() & 0o777;
            fs::set_permissions(&staging, fs::Permissions::from_mode(mode))?;
        }
        fs::rename(&staging, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&staging);
    }
    result
}

fn revalidate_write_target(path: &Path, original: &str) -> Result<(), Box<dyn std::error::Error>> {
    reject_symlinked_ancestors(path)?;
    // Refuse a path that cannot be pinned before anything is written.
    #[cfg(target_os = "linux")]
    pinned_directory::open_parent(path)?;

    let metadata = fs::symlink_metadata(path)
        .map_err(|err| format!("cannot re-inspect write target {}: {err}", path.display()))?;
    if metadata.file_type().is_symlink() {
        return Err(format!(
            "refusing to overwrite write target replaced by symlink: {}",
            path.display()
        )
        .into());
    }
    if !metadata.is_file() {
        return Err(format!(
            "refusing to overwrite write target that is no longer a regular file: {}",
            path.display()
        )
        .into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o7000 != 0 {
            return Err(format!(
                "refusing to overwrite file with special Unix permission bits: {}",
                path.display()
            )
            .into());
        }
    }

    // Atomic replacement copies mode bits only. Check metadata both during
    // whole-batch preflight and immediately before each individual write.
    #[cfg(target_os = "linux")]
    {
        use std::ffi::{c_char, CString};
        use std::os::unix::ffi::OsStrExt;
        unsafe extern "C" {
            fn llistxattr(path: *const c_char, list: *mut c_char, size: usize) -> isize;
        }
        let name = CString::new(path.as_os_str().as_bytes())?;
        // SAFETY: name lives through the call. A zero-size query writes no data.
        let size = unsafe { llistxattr(name.as_ptr(), std::ptr::null_mut(), 0) };
        if size < 0 {
            return Err(io::Error::last_os_error().into());
        }
        if size > 0 {
            return Err(format!(
                "refusing to replace file with extended attributes or ACLs: {}",
                path.display()
            )
            .into());
        }
    }

    let current = fs::read_to_string(path)?;
    if current.as_bytes() != original.as_bytes() {
        return Err(format!(
            "refusing to overwrite file changed during formatter preflight: {}",
            path.display()
        )
        .into());
    }

    Ok(())
}

fn reject_symlinked_ancestors(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };

    let mut current = if parent.is_absolute() {
        PathBuf::new()
    } else {
        env::current_dir()?
    };

    for component in parent.components() {
        match component {
            Component::Prefix(prefix) => current.push(prefix.as_os_str()),
            Component::RootDir => current.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                current.pop();
            }
            Component::Normal(part) => {
                current.push(part);
                let metadata = fs::symlink_metadata(&current).map_err(|err| {
                    format!(
                        "cannot inspect path component {} for {}: {err}",
                        current.display(),
                        path.display()
                    )
                })?;
                if metadata.file_type().is_symlink() {
                    return Err(format!(
                        "refusing path through symlinked directory: {} (input {})",
                        current.display(),
                        path.display()
                    )
                    .into());
                }
            }
        }
    }

    Ok(())
}

fn enforce_write_policy(
    path: &Path,
    policy: WritePolicy,
) -> Result<(), Box<dyn std::error::Error>> {
    match git_file_state(path)? {
        GitFileState::CleanTracked => Ok(()),
        GitFileState::DirtyTracked(status) if policy.allow_dirty_tracked => {
            eprintln!(
                "warning: modifying dirty tracked file: {} ({status})",
                path.display()
            );
            Ok(())
        }
        GitFileState::DirtyTracked(status) => Err(format!(
            "refusing to modify dirty tracked file: {} ({status}); commit/stash/revert it, or pass --ok-to-mod-dirty-files",
            path.display()
        )
        .into()),
        GitFileState::UntrackedOrIgnored if policy.allow_untracked => {
            eprintln!(
                "warning: modifying untracked/ignored file: {}",
                path.display()
            );
            Ok(())
        }
        GitFileState::UntrackedOrIgnored => Err(format!(
            "refusing to modify untracked or ignored file: {}; add+commit it, or pass --ok-to-mod-untracked-files",
            path.display()
        )
        .into()),
        GitFileState::OutsideGit if policy.allow_outside_git => {
            eprintln!(
                "warning: modifying file outside a Git worktree: {}",
                path.display()
            );
            Ok(())
        }
        GitFileState::OutsideGit => Err(format!(
            "refusing to modify file outside a Git worktree: {}; pass --ok-to-mod-outside-git to override",
            path.display()
        )
        .into()),
    }
}

fn git_file_state(path: &Path) -> Result<GitFileState, Box<dyn std::error::Error>> {
    let absolute = fs::canonicalize(path)?;
    let parent = absolute
        .parent()
        .ok_or_else(|| format!("cannot determine parent directory for {}", path.display()))?;

    let root_output = Command::new("git")
        .arg("-C")
        .arg(parent)
        .args(["rev-parse", "--show-toplevel"])
        .output()?;

    if !root_output.status.success() {
        return Ok(GitFileState::OutsideGit);
    }

    let root_text = String::from_utf8(root_output.stdout)?;
    let root = fs::canonicalize(root_text.trim())?;
    let relative = absolute.strip_prefix(&root).map_err(|_| {
        format!(
            "Git reported worktree root {} but file {} is outside it",
            root.display(),
            absolute.display()
        )
    })?;

    let tracked = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["ls-files", "--error-unmatch", "--"])
        .arg(relative)
        .output()?;

    if !tracked.status.success() {
        return Ok(GitFileState::UntrackedOrIgnored);
    }

    let status = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["status", "--porcelain=v1", "--untracked-files=no", "--"])
        .arg(relative)
        .output()?;

    if !status.status.success() {
        return Err(format!("git status failed for {}", path.display()).into());
    }

    let status_text = String::from_utf8(status.stdout)?;
    let status_text = status_text.trim();
    if status_text.is_empty() {
        Ok(GitFileState::CleanTracked)
    } else {
        Ok(GitFileState::DirtyTracked(status_text.to_string()))
    }
}

/// Set on every compiler process so a wrapper, copy or hard link that leads back
/// to the formatter stops at one level instead of spawning without bound.
const ANALYZE_GUARD_ENV: &str = "ORESFMT_ANALYZE_ACTIVE";
const ANALYZE_TIMEOUT_ENV: &str = "ORESFMT_ANALYZE_TIMEOUT_SECS";
const DEFAULT_ANALYZE_TIMEOUT_SECS: u64 = 300;
const MAX_ANALYZE_TIMEOUT_SECS: u64 = 86_400;

/// Source inputs are bounded so a growing file or unbounded stream cannot
/// exhaust memory; formatted output is checked against the same limit.
const MAX_SOURCE_BYTES: usize = 16 * 1024 * 1024;

fn reject_oversized(label: &str, input: &str) -> Result<(), Box<dyn std::error::Error>> {
    if input.len() > MAX_SOURCE_BYTES {
        return Err(
            format!("refusing source exceeding {MAX_SOURCE_BYTES} byte limit: {label}").into(),
        );
    }
    Ok(())
}

fn analysis_setup_failure(error: Box<dyn std::error::Error>) -> ExitCode {
    eprintln!("oresfmt: {error}");
    ExitCode::from(1)
}

fn run_analysis(files: Vec<PathBuf>) -> Result<ExitCode, Box<dyn std::error::Error>> {
    if env::var_os(ANALYZE_GUARD_ENV).is_some() {
        return Err("compiler re-entered the formatter; recursive analysis refused".into());
    }
    let timeout = analysis_timeout()?;
    // No production compiler has been shown to implement the effect-analysis
    // contract yet. Never silently select an arbitrary executable from PATH.
    let requested = env::var_os("ORESLANG_BIN")
        .ok_or("--analyze is experimental; set ORESLANG_BIN to a verified compiler")?;
    let compiler = resolve_compiler(Path::new(&requested))?;
    if fs::canonicalize(&compiler)? == fs::canonicalize(env::current_exe()?)? {
        return Err("ORESLANG_BIN resolves to the formatter; recursive analysis refused".into());
    }

    if files.len() > 512 {
        return Err("--analyze supports at most 512 source files".into());
    }
    if files.iter().any(|path| {
        !matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("atto" | "ores")
        )
    }) {
        return Err("--analyze accepts only .atto or legacy .ores files".into());
    }
    // Preserve the compiler-owned analysis outcomes across multiple files:
    // 0 = all verified in the backend's explicitly supported subset,
    // 1 = any source/compilation/process failure,
    // 2 = at least one inconclusive result, with no failures.
    // Never coerce "inconclusive" to either success or a syntax failure.
    let mut outcome: u8 = 0;
    for path in files {
        let mut command = Command::new(&compiler);
        command
            .arg("--analyze")
            .arg(compiler_path_argument(&path))
            .env(ANALYZE_GUARD_ENV, "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped());
        let mut child = match spawn_retrying_busy(&mut command) {
            Ok(child) => child,
            Err(error) => {
                eprintln!(
                    "oresfmt: cannot run compiler {} for {}: {error}",
                    compiler.display(),
                    path.display()
                );
                outcome = 1;
                continue;
            }
        };
        let result = child.stdout.take().map(forward_and_scan_stdout);
        match wait_with_timeout(&mut child, timeout)? {
            // Only a versioned record proves the compiler ran an analysis. An
            // incompatible compiler usually exits 2 for an unknown flag, and
            // anything can exit 0, so neither status means anything alone.
            Some(status)
                if (status.success() || status.code() == Some(2))
                    && !result.is_some_and(|result| result.reported()) =>
            {
                eprintln!(
                    "oresfmt: compiler reported no {} result for {}; it may not support --analyze",
                    ANALYZE_RESULT_NAME,
                    path.display()
                );
                outcome = 1;
            }
            Some(status) if status.success() => {}
            Some(status) if status.code() == Some(2) => {
                eprintln!("oresfmt: analysis inconclusive: {}", path.display());
                if outcome == 0 {
                    outcome = 2;
                }
            }
            Some(_) => outcome = 1,
            None => {
                eprintln!(
                    "oresfmt: analysis timed out after {}s: {}",
                    timeout.as_secs(),
                    path.display()
                );
                outcome = 1;
            }
        }
    }
    Ok(ExitCode::from(outcome))
}

const ANALYZE_RESULT_NAME: &str = "ORES-ANALYZE-V0";
const ANALYZE_RESULT_PREFIX: &[u8] = b"ORES-ANALYZE-V0\t";
/// How long to wait for buffered output after the compiler exits. A descendant
/// that keeps the pipe open must not stall the run, and missing the record in
/// that window fails closed.
const ANALYZE_OUTPUT_DRAIN: Duration = Duration::from_secs(5);

struct AnalysisResultScan {
    seen: Arc<AtomicBool>,
    drained: mpsc::Receiver<()>,
}

impl AnalysisResultScan {
    fn reported(&self) -> bool {
        let _ = self.drained.recv_timeout(ANALYZE_OUTPUT_DRAIN);
        self.seen.load(Ordering::Acquire)
    }
}

/// Streams compiler stdout to our stdout while looking for a line that starts
/// with the versioned result prefix. Uses no line buffer, so output size is not
/// limited and a record split across reads still matches.
fn forward_and_scan_stdout(mut source: ChildStdout) -> AnalysisResultScan {
    let seen = Arc::new(AtomicBool::new(false));
    let (done, drained) = mpsc::channel();
    let flag = Arc::clone(&seen);
    std::thread::spawn(move || {
        let mut buffer = [0_u8; 8192];
        let mut matched = Some(0_usize);
        let mut stdout = io::stdout();
        while let Ok(count) = source.read(&mut buffer) {
            if count == 0 {
                break;
            }
            for &byte in &buffer[..count] {
                matched = match matched {
                    _ if byte == b'\n' => Some(0),
                    Some(index)
                        if index < ANALYZE_RESULT_PREFIX.len()
                            && byte == ANALYZE_RESULT_PREFIX[index] =>
                    {
                        Some(index + 1)
                    }
                    Some(index) if index == ANALYZE_RESULT_PREFIX.len() => Some(index),
                    _ => None,
                };
                if matched == Some(ANALYZE_RESULT_PREFIX.len()) {
                    flag.store(true, Ordering::Release);
                }
            }
            // A closed stdout must not stop the scan or block the compiler.
            let _ = stdout.write_all(&buffer[..count]);
            let _ = stdout.flush();
        }
        let _ = done.send(());
    });
    AnalysisResultScan { seen, drained }
}

/// Retries briefly when the kernel reports the executable as open for writing.
/// A just-written wrapper script can hit this while any concurrently forked
/// process still holds the writer's descriptor.
fn spawn_retrying_busy(command: &mut Command) -> std::io::Result<Child> {
    // Make every Unix compiler and its ordinary descendants a separate signal
    // group, so a timeout cannot leave the compiler's direct children behind.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match command.spawn() {
            Err(error)
                if error.kind() == std::io::ErrorKind::ExecutableFileBusy
                    && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            result => return result,
        }
    }
}

fn analysis_timeout() -> Result<Duration, Box<dyn std::error::Error>> {
    let Some(value) = env::var_os(ANALYZE_TIMEOUT_ENV) else {
        return Ok(Duration::from_secs(DEFAULT_ANALYZE_TIMEOUT_SECS));
    };
    match value.to_str().and_then(|text| text.parse::<u64>().ok()) {
        Some(seconds @ 1..=MAX_ANALYZE_TIMEOUT_SECS) => Ok(Duration::from_secs(seconds)),
        _ => Err(format!(
            "{ANALYZE_TIMEOUT_ENV} must be a whole number of seconds from 1 to {MAX_ANALYZE_TIMEOUT_SECS}"
        )
        .into()),
    }
}

/// Resolves the compiler once, so the program checked is the program executed.
/// A bare name only searches absolute PATH entries: an empty or `.` entry must
/// not let a checked-out repository supply the compiler.
fn resolve_compiler(requested: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if requested.as_os_str().is_empty() {
        return Err("ORESLANG_BIN is empty".into());
    }
    if requested.is_absolute() || requested.components().count() > 1 {
        return if is_executable_file(requested) {
            Ok(requested.to_path_buf())
        } else {
            Err(format!(
                "compiler is not an executable file: {}",
                requested.display()
            )
            .into())
        };
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join(requested))
        .find(|candidate| is_executable_file(candidate))
        .ok_or_else(|| {
            format!(
                "compiler not found on PATH: {}; set ORESLANG_BIN",
                requested.display()
            )
            .into()
        })
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}

/// Keeps a source named like `-x.ores` from being parsed as a compiler option.
fn compiler_path_argument(path: &Path) -> PathBuf {
    if path.as_os_str().as_encoded_bytes().first() == Some(&b'-') {
        Path::new(".").join(path)
    } else {
        path.to_path_buf()
    }
}

/// Returns `None` after terminating an analyzer that exceeds its timeout.
/// Unix children are launched in a distinct process group, and the whole group
/// is signaled on timeout. This is not a sandbox: a hostile subprocess can
/// intentionally escape the group (for example, by creating a new session).
/// On non-Unix targets, only the direct process can currently be terminated.
fn wait_with_timeout(child: &mut Child, timeout: Duration) -> std::io::Result<Option<ExitStatus>> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if Instant::now() >= deadline {
            // Kill background children still in our isolated Unix process
            // group before reaping the leader. Child::kill alone misses them.
            #[cfg(unix)]
            {
                unsafe extern "C" {
                    fn kill(pid: std::ffi::c_int, sig: std::ffi::c_int) -> std::ffi::c_int;
                }
                if let Ok(pid) = i32::try_from(child.id()) {
                    if pid > 1 {
                        // SAFETY: kill is the POSIX C ABI taking (pid_t, int).
                        // The negative PID addresses only our child's PGID,
                        // created by process_group(0) before the initial spawn.
                        let _ = unsafe { kill(-pid, 9) }; // SIGKILL
                    }
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn collect_files(inputs: &[PathBuf]) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut files = Vec::new();
    for path in inputs {
        collect_path(path, &mut files)?;
    }
    files.sort();
    // Equivalent spellings (e.g. `sample.ores` and `./sample.ores`) name the
    // same file; process each underlying file once.
    let mut seen = std::collections::HashSet::new();
    files.retain(|path| {
        let key = fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        seen.insert(key)
    });
    if files.is_empty() {
        return Err("no .atto or .ores files found".into());
    }
    Ok(files)
}

fn is_atto_source(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext == "atto" || ext == "ores")
}

fn collect_path(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), Box<dyn std::error::Error>> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|err| format!("cannot inspect {}: {err}", path.display()))?;

    if metadata.file_type().is_symlink() {
        return Err(format!(
            "refusing explicit symlink input: {}; pass the real path instead",
            path.display()
        )
        .into());
    }
    reject_symlinked_ancestors(path)?;
    if metadata.is_file() {
        if !is_atto_source(path) {
            return Err(format!(
                "unsupported source extension: {} (expected .atto or .ores)",
                path.display()
            )
            .into());
        }
        out.push(path.to_path_buf());
        return Ok(());
    }
    if !metadata.is_dir() {
        return Err(format!("unsupported input path: {}", path.display()).into());
    }

    let mut entries = fs::read_dir(path)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let child = entry.path();
        let name = entry.file_name();
        let file_type = entry.file_type()?;

        // Never follow symlinks discovered during a recursive walk. Besides
        // avoiding directory cycles, this prevents a repository-local path
        // from causing writes to a target outside the requested tree.
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() && matches!(name.to_str(), Some(".git" | "target" | ".cache")) {
            continue;
        }
        if file_type.is_dir() {
            collect_path(&child, out)?;
        } else if file_type.is_file() && is_atto_source(&child) {
            out.push(child);
        }
    }

    Ok(())
}

#[cfg(test)]
mod write_safety_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch(label: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!(
            "oresfmt-write-safety-{label}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        // macOS temp_dir traverses /var -> /private/var. Resolve only our
        // fixture root so the write guard reaches the mutation under test.
        fs::canonicalize(root).unwrap()
    }

    #[test]
    fn revalidation_rejects_changed_contents() {
        let root = scratch("changed");
        let path = root.join("sample.ores");
        fs::write(&path, "before").unwrap();
        fs::write(&path, "after").unwrap();

        let err = revalidate_write_target(&path, "before").unwrap_err();
        assert!(err
            .to_string()
            .contains("changed during formatter preflight"));

        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn revalidation_rejects_leaf_replaced_by_symlink() {
        use std::os::unix::fs::symlink;

        let root = scratch("leaf-symlink");
        let path = root.join("sample.ores");
        let target = root.join("target.ores");
        fs::write(&path, "before").unwrap();
        fs::write(&target, "external").unwrap();
        fs::remove_file(&path).unwrap();
        symlink(&target, &path).unwrap();

        let err = revalidate_write_target(&path, "before").unwrap_err();
        assert!(err.to_string().contains("replaced by symlink"));
        assert_eq!(fs::read_to_string(target).unwrap(), "external");

        let _ = fs::remove_dir_all(root);
    }
}
