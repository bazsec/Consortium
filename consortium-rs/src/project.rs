//! Code mode projects: the folder a chat works in.

use std::path::Path;

const SKIP_DIRS: &[&str] = &["node_modules", "target", "dist", "build", "__pycache__", "venv", ".venv"];
const MAX_FILES: usize = 500;
const MAX_DEPTH: usize = 8;

/// Every file in the project, as sorted relative paths ("src/main.js").
/// Hidden files and build/dependency folders are skipped.
/// Whether a file list holds the whole project (it stops at MAX_FILES).
pub fn complete_list(files: &[String]) -> bool {
    files.len() < MAX_FILES
}

/// Files that appeared since `before` was taken.
pub fn leftovers(before: &[String], after: &[String]) -> Vec<String> {
    after.iter().filter(|f| !before.contains(f)).cloned().collect()
}

/// Moves files a check left behind out of the way, into .consortium/leftovers/<stamp>/, keeping their
/// paths, so nothing is lost if one was wanted. Returns the ones moved.
pub fn set_aside(root: &Path, files: &[String]) -> Vec<String> {
    let dest = root.join(".consortium/leftovers").join(backup_stamp("left"));
    let mut moved = Vec::new();
    for rel in files {
        let Some(safe) = safe_rel(rel) else { continue };
        let from = root.join(&safe);
        if from.is_symlink() || !from.is_file() {
            continue;
        }
        let to = dest.join(&safe);
        if to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::rename(&from, &to).is_ok() {
            moved.push(rel.clone());
            // A folder the check made and left empty goes too.
            let mut dir = from.parent();
            while let Some(d) = dir.filter(|d| *d != root) {
                if std::fs::remove_dir(d).is_err() {
                    break;
                }
                dir = d.parent();
            }
        }
    }
    moved
}

pub fn list_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    walk(root, root, 0, &mut out);
    out.sort_by_key(|p| (p.matches('/').count() > 0, p.to_lowercase()));
    out
}

fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) {
                walk(root, &path, depth + 1, out);
            }
        } else if kind.is_file() {
            if out.len() >= MAX_FILES {
                return;
            }
            if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

/// The first part of a text file, for the preview panel.
pub fn preview(root: &Path, rel: &str) -> String {
    let path = root.join(rel);
    match std::fs::read(&path) {
        Ok(bytes) if bytes.iter().take(8000).any(|b| *b == 0) => "(binary file)".into(),
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            let lines: Vec<&str> = text.lines().take(600).collect();
            let more = text.lines().count().saturating_sub(lines.len());
            let mut s = lines.join("\n");
            if more > 0 {
                s.push_str(&format!("\n\n… {more} more lines"));
            }
            s
        }
        Err(e) => format!("Couldn't read the file: {e}"),
    }
}

/// The folder's name, for headers.
pub fn name(root: &Path) -> String {
    root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| root.display().to_string())
}

// ---------- Files the driver writes ----------

/// Largest file the driver may write.
const MAX_WRITE: usize = 2_000_000;
/// How much of the project's code goes into a build or review request.
const SNAPSHOT_BUDGET: usize = 90_000;
/// Most of the outline lines for files not shown in full.
const OUTLINE_BUDGET: usize = 12_000;
const CODE_EXTS: &[&str] = &[
    "rs", "js", "mjs", "ts", "tsx", "jsx", "py", "html", "css", "json", "toml", "md", "txt", "c", "h", "cpp",
    "hpp", "cs", "go", "java", "kt", "swift", "lua", "gd", "glsl", "wgsl", "shader", "yaml", "yml", "xml", "sh",
    "rb", "php", "svelte", "vue", "cfg", "ini", "csv", "tscn", "tres", "godot",
];

/// A file block in a driver's reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileBlock {
    pub path: String,
    /// The whole file, or for an edit the SEARCH/REPLACE pairs.
    pub contents: String,
    /// An EDIT block: change part of an existing file.
    pub edit: bool,
}

/// The path named on a "FILE: path" or "EDIT: path" line, and whether it's an edit.
fn file_header(line: &str) -> Option<(String, bool)> {
    let t = line.trim().trim_start_matches(['#', '*', '-', ' ', '>']).trim();
    let upper = t.to_uppercase();
    let (rest, edit) = if upper.starts_with("FILE:") || upper.starts_with("FILE ") {
        (&t[5..], false)
    } else if upper.starts_with("EDIT:") || upper.starts_with("EDIT ") {
        (&t[5..], true)
    } else {
        return None;
    };
    let path = rest.trim().trim_matches(['*', '`', '"', '\'', ' ']).trim();
    (!path.is_empty() && !path.contains(' ') || path.contains('/') || path.contains('.')).then(|| (path.to_string(), edit))
}

/// Splits a reply into its prose and its complete file blocks. A block whose
/// closing fence never came (the reply was cut off) is left out.
pub fn parse_files(raw: &str) -> (String, Vec<FileBlock>, Vec<String>) {
    parse_files_with(raw, false)
}

/// For a reply that's meant to write files (a build or fix): also takes code
/// blocks headed by a bare file name (`**src/main.rs**`, `### game.gd`,
/// `` `main.rs`: ``) or naming the file after the language (```rust src/main.rs).
pub fn parse_files_writing(raw: &str) -> (String, Vec<FileBlock>, Vec<String>) {
    parse_files_with(raw, true)
}

/// A line that is only a file path, as models often head code blocks.
fn loose_header(line: &str) -> Option<String> {
    let t = line.trim().trim_start_matches(['#', '*', '-', ' ', '>']).trim();
    let t = t.trim_end_matches(':').trim_matches(['*', '`', '"', ' ']).trim_end_matches(':');
    let t = t.strip_prefix("File ").or_else(|| t.strip_prefix("file ")).unwrap_or(t).trim_matches(['*', '`', ' ']);
    looks_like_path(t).then(|| t.to_string())
}

fn looks_like_path(t: &str) -> bool {
    let Some((stem, ext)) = t.rsplit_once('.') else { return false };
    !t.is_empty()
        && t.len() < 120
        && !t.contains(' ')
        && !t.contains("://")
        && !t.starts_with('.')
        && !stem.is_empty()
        && (1..=6).contains(&ext.len())
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
        // "3.0" or "v1.2" is a number, not a file: the extension needs a letter.
        && ext.chars().any(|c| c.is_ascii_alphabetic())
        && t.chars().all(|c| c.is_alphanumeric() || "/._-".contains(c))
}

fn parse_files_with(raw: &str, loose: bool) -> (String, Vec<FileBlock>, Vec<String>) {
    let lines: Vec<&str> = raw.lines().collect();
    let mut prose = Vec::new();
    let mut files = Vec::new();
    let mut cut = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        // ```rust src/main.rs: the path rides on the fence itself.
        if loose
            && lines[i].trim_start().starts_with("```")
            && let Some(path) = lines[i].trim().trim_start_matches('`').split_whitespace().find(|w| looks_like_path(w))
                .or_else(|| lines[i].trim().trim_start_matches('`').split_once(':').map(|(_, p)| p.trim()).filter(|p| looks_like_path(p)))
        {
            let path = path.to_string();
            let fence = lines[i].trim_start().chars().take_while(|c| *c == '`').count();
            match (i + 1..lines.len()).find(|&j| { let t = lines[j].trim(); t.len() >= fence && t.chars().all(|c| c == '`') }) {
                Some(close) => {
                    let mut contents = lines[i + 1..close].join("\n");
                    contents.push('\n');
                    files.push(FileBlock { path, contents, edit: false });
                    i = close + 1;
                }
                None => {
                    cut.push(path);
                    break;
                }
            }
            continue;
        }
        let header = file_header(lines[i]).or_else(|| if loose { loose_header(lines[i]).map(|p| (p, false)) } else { None });
        let Some((path, edit)) = header else {
            prose.push(lines[i]);
            i += 1;
            continue;
        };
        // The fence opens on one of the next couple of lines.
        let Some(open) = (i + 1..lines.len().min(i + 4)).find(|&j| lines[j].trim_start().starts_with("```")) else {
            prose.push(lines[i]);
            i += 1;
            continue;
        };
        let fence = lines[open].trim_start().chars().take_while(|c| *c == '`').count();
        let close = (open + 1..lines.len()).find(|&j| {
            let t = lines[j].trim();
            t.len() >= fence && t.chars().all(|c| c == '`')
        });
        match close {
            Some(close) => {
                let mut contents = lines[open + 1..close].join("\n");
                contents.push('\n');
                files.push(FileBlock { path, contents, edit });
                i = close + 1;
            }
            None => {
                cut.push(path);
                break;
            }
        }
    }
    let prose = prose.join("\n").trim().to_string();
    (prose, files, cut)
}

/// A reply that's still streaming, with its file blocks shown as one line each
/// ("Writing index.html… 40 lines so far") instead of raw code.
pub fn compact_stream(raw: &str) -> String {
    let lines: Vec<&str> = raw.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        // A fence that names its file (```rust src/main.rs) counts as a header on itself.
        let header = file_header(lines[i]).or_else(|| {
            let next_is_fence = lines.get(i + 1).is_some_and(|l| l.trim_start().starts_with("```"));
            if next_is_fence { loose_header(lines[i]).map(|p| (p, false)) } else { None }
        });
        let Some((path, edit)) = header else {
            out.push(lines[i].to_string());
            i += 1;
            continue;
        };
        let Some(open) = (i + 1..lines.len().min(i + 4)).find(|&j| lines[j].trim_start().starts_with("```")) else {
            if i + 3 >= lines.len() {
                // The header just arrived; its code block hasn't started yet.
                out.push(format!("*Writing `{path}`…*"));
                break;
            }
            out.push(lines[i].to_string());
            i += 1;
            continue;
        };
        let fence = lines[open].trim_start().chars().take_while(|c| *c == '`').count();
        let close = (open + 1..lines.len()).find(|&j| {
            let t = lines[j].trim();
            t.len() >= fence && t.chars().all(|c| c == '`')
        });
        match close {
            Some(close) => {
                let n = close - open - 1;
                out.push(if edit {
                    format!("*✓ Edited `{path}`*")
                } else {
                    format!("*✓ Wrote `{path}` ({n} line{})*", if n == 1 { "" } else { "s" })
                });
                i = close + 1;
            }
            None => {
                let n = lines.len() - open - 1;
                out.push(if edit {
                    format!("*Editing `{path}`…*")
                } else {
                    format!("*Writing `{path}`… {n} line{} so far*", if n == 1 { "" } else { "s" })
                });
                break;
            }
        }
    }
    out.join("\n")
}

/// Runs git in the project folder; stdout on success, stderr on failure.
fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("couldn't run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Whether the project folder is the top of a git repository.
pub fn is_git_repo(root: &Path) -> bool {
    root.join(".git").exists()
        && git(root, &["rev-parse", "--show-toplevel"]).is_ok_and(|top| {
            let top = std::path::PathBuf::from(top.trim());
            top.canonicalize().ok() == root.canonicalize().ok()
        })
}

/// Commits exactly these project files (nothing else that's staged or
/// changed), keeping the app's own .consortium folder out of git. Returns
/// the short commit id.
pub fn commit_paths(root: &Path, paths: &[String], message: &str) -> Result<String, String> {
    if !is_git_repo(root) {
        return Err("the project folder isn't a git repository".into());
    }
    // A local-only ignore for the app's folder, so it never shows up as a change.
    let exclude = root.join(".git/info/exclude");
    let current = std::fs::read_to_string(&exclude).unwrap_or_default();
    if !current.lines().any(|l| l.trim() == ".consortium/") {
        let _ = std::fs::create_dir_all(root.join(".git/info"));
        let _ = std::fs::write(&exclude, format!("{}{}.consortium/\n", current, if current.is_empty() || current.ends_with('\n') { "" } else { "\n" }));
    }
    let paths: Vec<&str> = paths.iter().map(String::as_str).filter(|p| safe_rel(p).is_some()).collect();
    if paths.is_empty() {
        return Err("no files to commit".into());
    }
    let mut add = vec!["add", "-A", "--"];
    add.extend(paths.iter());
    git(root, &add)?;
    let mut commit = vec!["commit", "-q", "-m", message, "--"];
    commit.extend(paths.iter());
    git(root, &commit)?;
    Ok(git(root, &["rev-parse", "--short", "HEAD"])?.trim().to_string())
}

/// Whether the folder sits anywhere inside a git work tree (its own or a parent's).
pub fn in_git_tree(root: &Path) -> bool {
    git(root, &["rev-parse", "--is-inside-work-tree"]).is_ok_and(|s| s.trim() == "true")
}

/// Starts a git repository in a folder that isn't in one yet.
pub fn git_init(root: &Path) -> Result<(), String> {
    if in_git_tree(root) {
        return Err("the folder is already inside a git repository".into());
    }
    git(root, &["init", "-q"]).map(|_| ())
}

/// Files changed since the last commit (relative paths), for a repo project.
pub fn changed_since_commit(root: &Path) -> Vec<String> {
    git(root, &["status", "--porcelain", "--untracked-files=all"])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let path = l.get(3..)?.trim();
            // "old -> new" for renames: the new name.
            let path = path.rsplit(" -> ").next()?.trim_matches('"');
            (!path.starts_with(".consortium/")).then(|| path.to_string())
        })
        .collect()
}

/// The latest commits: (short id, subject, how long ago).
pub fn git_log(root: &Path, n: usize) -> Vec<(String, String, String)> {
    let count = format!("-{n}");
    git(root, &["log", &count, "--format=%h%x1f%s%x1f%cr"])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut parts = l.split('\u{1f}');
            Some((parts.next()?.to_string(), parts.next()?.to_string(), parts.next()?.to_string()))
        })
        .collect()
}

/// A safe relative path inside the project, or None.
fn safe_rel(rel: &str) -> Option<std::path::PathBuf> {
    let rel = rel.trim().trim_start_matches("./");
    if rel.is_empty() || rel.starts_with('/') || rel.starts_with('~') || rel.contains('\\') || rel.contains(':') {
        return None;
    }
    let path = std::path::PathBuf::from(rel);
    let ok = path.components().all(|c| match c {
        std::path::Component::Normal(s) => s != ".git" && s != ".consortium",
        _ => false,
    });
    ok.then_some(path)
}

/// Writes the driver's files into the project. Any file it replaces is
/// copied to .consortium/history/<time>/ first. Returns the paths written
/// and the ones refused, with why.
#[cfg_attr(not(test), allow(dead_code))] // the live tests use it
pub fn write_files(root: &Path, files: &[FileBlock]) -> (Vec<String>, Vec<String>) {
    let (written, refused, _) = write_files_tracked(root, files);
    (written, refused)
}

/// A folder name for backups that no other write shares.
fn backup_stamp(tag: &str) -> String {
    format!("{}-{}{tag}", chrono::Local::now().format("%Y%m%d-%H%M%S"), &crate::data::new_id()[..8])
}

/// Like `write_files`, also returning how to undo each change.
pub fn write_files_tracked(root: &Path, files: &[FileBlock]) -> (Vec<String>, Vec<String>, Vec<crate::data::Change>) {
    let mut written = Vec::new();
    let mut refused = Vec::new();
    let mut changes: Vec<crate::data::Change> = Vec::new();
    let Ok(root_real) = root.canonicalize() else {
        return (written, vec![format!("the project folder {} is missing", root.display())], changes);
    };
    let stamp = backup_stamp("");
    for f in files {
        let Some(rel) = safe_rel(&f.path) else {
            refused.push(format!("{} (outside the project)", f.path));
            continue;
        };
        let target = root_real.join(&rel);
        let contents = if f.edit {
            let Ok(current) = std::fs::read_to_string(&target) else {
                refused.push(format!("{} (EDIT on a file that doesn't exist; write it whole with FILE)", f.path));
                continue;
            };
            match apply_edits(&current, &f.contents) {
                Ok(next) => next,
                Err(why) => {
                    refused.push(format!("{} ({why})", f.path));
                    continue;
                }
            }
        } else {
            f.contents.clone()
        };
        if contents.len() > MAX_WRITE {
            refused.push(format!("{} (too large)", f.path));
            continue;
        }
        let Some(parent) = target.parent() else { continue };
        if std::fs::create_dir_all(parent).is_err() {
            refused.push(format!("{} (couldn't create its folder)", f.path));
            continue;
        }
        // Symlinks must not lead out of the project.
        if !parent.canonicalize().is_ok_and(|p| p.starts_with(&root_real))
            || target.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink())
        {
            refused.push(format!("{} (outside the project)", f.path));
            continue;
        }
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let seen = changes.iter().any(|c| c.path == rel_str);
        let before = std::fs::read_to_string(&target).unwrap_or_default();
        let mut backup_rel = None;
        if target.is_file() {
            if std::fs::read(&target).is_ok_and(|old| old == contents.as_bytes()) {
                continue;
            }
            let rel_backup = format!(".consortium/history/{stamp}/{rel_str}");
            let backup = root_real.join(&rel_backup);
            if let Some(dir) = backup.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if !seen && std::fs::copy(&target, &backup).is_ok() {
                backup_rel = Some(rel_backup);
            }
        }
        match std::fs::write(&target, &contents) {
            Ok(()) => {
                // Keep the written version, for the diff.
                let after_rel = format!(".consortium/history/{stamp}/after/{rel_str}");
                let after = root_real.join(&after_rel);
                if let Some(dir) = after.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let after_rel = std::fs::write(&after, &contents).is_ok().then_some(after_rel);
                let change = crate::data::Change {
                    path: rel_str.clone(),
                    backup: backup_rel,
                    after: after_rel,
                    added: 0,
                    removed: 0,
                };
                // Only the first change per file matters for undo: it holds the original.
                match changes.iter_mut().find(|c| c.path == rel_str) {
                    Some(first) => merge_change(&root_real, first, change),
                    None => {
                        let (added, removed) =
                            crate::diff::diff(&before, &contents).map_or((0, 0), |rows| crate::diff::counts(&rows));
                        changes.push(crate::data::Change { added, removed, ..change });
                    }
                }
                if !written.contains(&rel_str) {
                    written.push(rel_str);
                }
            }
            Err(e) => refused.push(format!("{} ({e})", f.path)),
        }
    }
    (written, refused, changes)
}

/// Folds a later write of the same file into the first change: undo still
/// goes back to the original, and the diff shows original → latest.
pub fn merge_change(root: &Path, first: &mut crate::data::Change, later: crate::data::Change) {
    first.after = later.after;
    if let Some((rows, _)) = change_diff(root, first) {
        (first.added, first.removed) = crate::diff::counts(&rows);
    }
}

/// The diff a change made, and the file's name. None when its versions are
/// gone or it's too large.
pub fn change_diff(root: &Path, c: &crate::data::Change) -> Option<(Vec<crate::diff::Row>, String)> {
    let read = |rel: &Option<String>| match rel {
        Some(r) => std::fs::read_to_string(root.join(r)).ok(),
        None => Some(String::new()),
    };
    let before = read(&c.backup)?;
    let after = read(&c.after)?;
    Some((crate::diff::diff(&before, &after)?, c.path.clone()))
}

/// Rolls changes back, in the order given (newest first). The files as they
/// are now are backed up first. Returns problems, if any.
pub fn undo_changes(root: &Path, changes: &[crate::data::Change]) -> Vec<String> {
    let mut problems = Vec::new();
    let Ok(root_real) = root.canonicalize() else { return vec!["the project folder is missing".into()] };
    let stamp = backup_stamp("-before-undo");
    for c in changes {
        let Some(rel) = safe_rel(&c.path) else { continue };
        let target = root_real.join(&rel);
        if target.is_file() {
            let keep = root_real.join(".consortium/history").join(&stamp).join(&rel);
            if let Some(dir) = keep.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::copy(&target, &keep);
        }
        let result = match &c.backup {
            Some(b) => std::fs::copy(root_real.join(b), &target).map(|_| ()),
            None if target.is_file() => std::fs::remove_file(&target),
            None => Ok(()),
        };
        if let Err(e) = result {
            problems.push(format!("{} ({e})", c.path));
        }
    }
    problems
}

/// The SEARCH/REPLACE pairs of an EDIT block.
fn hunks(block: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let mut lines = block.lines().peekable();
    while let Some(line) = lines.next() {
        if !line.trim_start().starts_with("<<<<<<<") {
            continue;
        }
        let mut search = Vec::new();
        let mut replace = Vec::new();
        let mut in_replace = false;
        let mut closed = false;
        for l in lines.by_ref() {
            let t = l.trim();
            if !in_replace && t.starts_with("=======") && t.chars().all(|c| c == '=') {
                in_replace = true;
            } else if in_replace && t.starts_with(">>>>>>>") {
                closed = true;
                break;
            } else if in_replace {
                replace.push(l);
            } else {
                search.push(l);
            }
        }
        if !closed {
            return Err("an edit was missing its >>>>>>> REPLACE line".into());
        }
        out.push((search.join("\n"), replace.join("\n")));
    }
    if out.is_empty() {
        return Err("no <<<<<<< SEARCH / ======= / >>>>>>> REPLACE pairs found".into());
    }
    Ok(out)
}

/// Byte range of `search` in `text` if it occurs exactly once: first as
/// written, then line by line ignoring surrounding whitespace.
fn locate(text: &str, search: &str) -> Result<std::ops::Range<usize>, String> {
    let preview = |s: &str| crate::views::truncate(s.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim(), 60);
    if search.trim().is_empty() {
        return Err("an edit had an empty SEARCH".into());
    }
    let exact: Vec<usize> = text.match_indices(search).map(|(i, _)| i).collect();
    match exact.len() {
        1 => return Ok(exact[0]..exact[0] + search.len()),
        n if n > 1 => return Err(format!("the SEARCH starting \"{}\" appears {n} times; quote more lines", preview(search))),
        _ => {}
    }
    // Line-based, whitespace-tolerant match.
    let want: Vec<&str> = search.lines().map(str::trim).collect();
    let want: Vec<&str> = {
        let start = want.iter().position(|l| !l.is_empty()).unwrap_or(0);
        let end = want.iter().rposition(|l| !l.is_empty()).map_or(0, |e| e + 1);
        want[start..end].to_vec()
    };
    let mut starts = Vec::new();
    let mut offset = 0;
    let lines: Vec<(usize, &str)> = text
        .split_inclusive('\n')
        .map(|l| {
            let at = offset;
            offset += l.len();
            (at, l)
        })
        .collect();
    for i in 0..lines.len() {
        if i + want.len() <= lines.len() && (0..want.len()).all(|k| lines[i + k].1.trim() == want[k]) {
            starts.push(i);
        }
    }
    match starts.len() {
        1 => {
            let first = starts[0];
            let last = &lines[first + want.len() - 1];
            let end = last.0 + last.1.trim_end_matches(['\n', '\r']).len();
            Ok(lines[first].0..end)
        }
        0 => Err(format!("couldn't find the SEARCH starting \"{}\"", preview(search))),
        n => Err(format!("the SEARCH starting \"{}\" appears {n} times; quote more lines", preview(search))),
    }
}

/// Applies an EDIT block to a file's text. All or nothing.
pub fn apply_edits(current: &str, block: &str) -> Result<String, String> {
    let mut text = current.to_string();
    for (search, replace) in hunks(block)? {
        let range = locate(&text, &search)?;
        // Keep the file's own indentation when the match was whitespace-tolerant
        // and the replacement is the same shape.
        text.replace_range(range, &replace);
    }
    Ok(text)
}

/// The project's source files, for a build or review request: the most
/// recently changed first, up to a size budget.
#[cfg_attr(not(test), allow(dead_code))] // the live tests use it
pub fn snapshot(root: &Path) -> String {
    snapshot_focused(root, &[], "")
}

/// What a turn is about, to pick which files it sees in full.
fn focus_rank(rel: &str, changed: &[String], focus: &str) -> u8 {
    if changed.iter().any(|c| c == rel) {
        return 0;
    }
    let name = rel.rsplit('/').next().unwrap_or(rel);
    let stem = name.split('.').next().unwrap_or(name);
    let named = focus.contains(rel)
        || focus.contains(name)
        || (stem.len() >= 4 && focus.to_lowercase().contains(&stem.to_lowercase()));
    if named { 1 } else { 2 }
}

/// One line about a file not shown in full: its size and top-level names.
pub fn outline(rel: &str, text: &str) -> String {
    const STARTS: [&str; 12] =
        ["def ", "class ", "function ", "async function ", "fn ", "pub fn ", "pub struct ", "struct ", "export ", "func ", "interface ", "type "];
    let names: Vec<String> = text
        .lines()
        .filter(|l| !l.starts_with([' ', '\t']))
        .filter_map(|l| {
            let start = STARTS.iter().find(|s| l.starts_with(*s))?;
            let mut rest = &l[start.len()..];
            while let Some(r) = ["default ", "function ", "class ", "const ", "async "].iter().find_map(|w| rest.strip_prefix(w)) {
                rest = r;
            }
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            (!name.is_empty()).then_some(name)
        })
        .take(8)
        .collect();
    let lines = text.lines().count();
    if names.is_empty() {
        format!("- {rel} ({lines} lines)")
    } else {
        format!("- {rel} ({lines} lines): {}", names.join(", "))
    }
}

/// The project's source files for a turn. Small projects are sent whole.
/// Bigger ones get, in full and up to the budget: the files changed in this
/// request, then those named in `focus` (the request, plan and reviews),
/// then the most recently changed; the rest as one outline line each.
pub fn snapshot_focused(root: &Path, changed: &[String], focus: &str) -> String {
    let mut files: Vec<(std::time::SystemTime, String)> = list_files(root)
        .into_iter()
        .filter(|rel| {
            let ext = rel.rsplit('.').next().unwrap_or("").to_lowercase();
            CODE_EXTS.contains(&ext.as_str()) || !rel.contains('.')
        })
        // The notes are shown on their own, every turn.
        .filter(|rel| !rel.starts_with(&format!("{NOTES_DIR}/")))
        .filter_map(|rel| {
            let meta = std::fs::metadata(root.join(&rel)).ok()?;
            (meta.len() < 200_000).then(|| (meta.modified().unwrap_or(std::time::UNIX_EPOCH), rel))
        })
        .collect();
    files.sort_by(|a, b| {
        focus_rank(&a.1, changed, focus).cmp(&focus_rank(&b.1, changed, focus)).then(b.0.cmp(&a.0))
    });
    let mut out = String::new();
    let mut left_out = Vec::new();
    for (_, rel) in files {
        let Ok(text) = std::fs::read_to_string(root.join(&rel)) else { continue };
        let block = format!("FILE: {rel}\n````\n{}\n````\n\n", text.trim_end());
        if out.len() + block.len() > SNAPSHOT_BUDGET {
            left_out.push(outline(&rel, &text));
            continue;
        }
        out.push_str(&block);
    }
    if !left_out.is_empty() {
        let mut list = String::new();
        let shown = left_out.len();
        for line in &left_out {
            if list.len() + line.len() > OUTLINE_BUDGET {
                list.push_str(&format!("- …and {} more (LIST: . to see them all)\n", shown - list.lines().count()));
                break;
            }
            list.push_str(line);
            list.push('\n');
        }
        out.push_str(&format!(
            "Other files, not shown in full to save space (READ any you need):\n{list}"
        ));
    }
    out
}

// ---------- The team's notes ----------

/// Where the models keep their shared notes, inside the project.
pub const NOTES_DIR: &str = "notes";
/// Most of the notes shown to a model in one turn.
const NOTES_BUDGET: usize = 16_000;

/// The project's notes (notes/*.md), for the models to read each turn:
/// PROJECT, PLAN, PROGRESS first, then the rest. Long notes keep their end,
/// where the newest entries are. Empty when there are none.
pub fn read_notes(root: &Path) -> String {
    let dir = root.join(NOTES_DIR);
    if dir.is_symlink() {
        return String::new();
    }
    let Ok(entries) = std::fs::read_dir(&dir) else { return String::new() };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.to_lowercase().ends_with(".md"))
        .collect();
    let rank = |n: &str| match n {
        "PROJECT.md" => 0,
        "PLAN.md" => 1,
        "PROGRESS.md" => 2,
        "DECISIONS.md" => 3,
        "IDEAS.md" => 4,
        _ => 5,
    };
    names.sort_by_key(|n| (rank(n), n.clone()));
    let mut out = String::new();
    let share = NOTES_BUDGET / names.len().max(1);
    for name in names {
        let Ok(text) = std::fs::read_to_string(dir.join(&name)) else { continue };
        let mut text = text.trim().to_string();
        if text.len() > share.max(4000) {
            let mut cut = text.len() - share.max(4000);
            while !text.is_char_boundary(cut) {
                cut += 1;
            }
            text = format!("(… earlier part cut)\n{}", &text[cut..]);
        }
        let block = format!("FILE: {NOTES_DIR}/{name}\n````md\n{text}\n````\n\n");
        if out.len() + block.len() > NOTES_BUDGET + 2000 {
            break;
        }
        out.push_str(&block);
    }
    out
}

/// Writes the notes the app keeps (DECISIONS.md, IDEAS.md) from the chat's
/// decisions and ideas. Skips any with nothing to say, and anything that
/// would land outside the project.
pub fn write_kept_notes(root: &Path, decisions: &[crate::data::Decision], ideas: &[crate::data::Idea]) {
    if decisions.is_empty() && ideas.is_empty() {
        return;
    }
    let Ok(root_real) = root.canonicalize() else { return };
    let dir = root_real.join(NOTES_DIR);
    if dir.is_symlink() || std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if !dir.canonicalize().is_ok_and(|d| d.starts_with(&root_real)) {
        return;
    }
    let header = "<!-- Kept up to date by Consortium from the chat. Edits here are replaced. -->\n\n";
    let day = |at: i64| chrono::DateTime::from_timestamp_millis(at).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default();
    let mut files = Vec::new();
    if !decisions.is_empty() {
        let mut md = format!("{header}# Decisions\n\nWhat the team settled, newest last.\n\n");
        for d in decisions {
            md.push_str(&format!("- **{}**: {}", d.verdict.label(), d.text));
            if !d.by.is_empty() {
                md.push_str(&format!(" (from {})", d.by));
            }
            if !d.why.is_empty() {
                md.push_str(&format!(". Why: {}", d.why));
            }
            md.push_str(&format!(" _{}_\n", day(d.at)));
        }
        files.push(("DECISIONS.md", md));
    }
    if !ideas.is_empty() {
        let mut md = format!("{header}# Ideas\n\nSuggestions beyond the plan, and where each stands.\n\n");
        for (n, i) in ideas.iter().enumerate() {
            md.push_str(&format!("{}. **{}**: {} (from {})", n + 1, i.status.label(), i.text, i.by));
            if !i.why.is_empty() {
                md.push_str(&format!(". {}", i.why));
            }
            md.push('\n');
        }
        files.push(("IDEAS.md", md));
    }
    for (name, md) in files {
        let path = dir.join(name);
        if path.is_symlink() {
            continue;
        }
        if std::fs::read_to_string(&path).is_ok_and(|old| old == md) {
            continue;
        }
        let _ = std::fs::write(&path, md);
    }
}

// ---------- Lookups the models ask for ----------

/// A lookup a model asked for before answering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    Read(String),
    Search(String),
    List(String),
    /// A shell command; runs only once the human allows it.
    Run(String),
    /// A script that clicks through the project's web page in a hidden browser.
    Play(String),
    /// A reviewer's question for the driver.
    Ask(String),
}

const MAX_LOOKUPS: usize = 6;

/// READ: / SEARCH: / LIST: lines outside code blocks.
fn is_play_line(t: &str) -> bool {
    block_line(t).is_some()
}

/// A line that introduces a script in the next code block: `PLAY:` (a page
/// script, Some(true)) or a bare `RUN:` / `RUN: sh` (a shell script, Some(false)).
fn block_line(t: &str) -> Option<bool> {
    let t = t.trim_start_matches(['-', '*', '>', ' ', '`']).trim_end_matches(['`', '*', ' ']).replacen(":**", ":", 1);
    match t.as_str() {
        "PLAY:" => Some(true),
        "RUN:" | "RUN: sh" | "RUN: bash" | "RUN: zsh" | "RUN: shell" => Some(false),
        // Glued to the end of a sentence: "…a bad save file.RUN:"
        _ => block_tail(&t).map(|(_, page)| page),
    }
}

/// A sentence that ends with `RUN:` or `PLAY:`: the sentence, and whether it's PLAY.
fn block_tail(t: &str) -> Option<(&str, bool)> {
    for (word, page) in [("PLAY:", true), ("RUN:", false)] {
        if let Some(before) = t.strip_suffix(word)
            && !before.is_empty()
            && !before.ends_with(|c: char| c.is_alphanumeric() || c == '_')
        {
            return Some((before.trim_end(), page));
        }
    }
    None
}

/// A one-line command with a heredoc (`<< 'PY'`): its body can't come along
/// on one line, so running it would run something else.
pub fn lone_heredoc(cmd: &str) -> bool {
    if cmd.contains('\n') {
        return false;
    }
    let mut rest = cmd;
    while let Some(i) = rest.find("<<") {
        let after = &rest[i + 2..];
        if !after.starts_with('<') && after.trim_start_matches('-').trim_start().starts_with(|c: char| c.is_alphanumeric() || c == '\'' || c == '"' || c == '_') {
            return true;
        }
        rest = after.trim_start_matches('<');
    }
    false
}

/// What a model is told when it sends a heredoc on one RUN line.
pub const HEREDOC_HINT: &str = "Not run: a RUN line is one line, so a heredoc's body can't come with it. Send a \
multi-line script as a bare `RUN:` line followed by a ```sh code block holding the whole script.";

/// A reply's text without its lookup lines (READ:, SEARCH:, LIST:, RUN:
/// outside code fences, and PLAY: with its script), for showing what it said
/// before looking.
pub fn strip_lookups(text: &str) -> String {
    let mut kept = Vec::new();
    let mut fence = 0usize;
    let (mut want_play, mut in_play) = (false, false);
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            let n = t.chars().take_while(|c| *c == '`').count();
            if fence == 0 {
                fence = n;
                in_play = std::mem::take(&mut want_play);
            } else if n >= fence && t.chars().all(|c| c == '`') {
                fence = 0;
                if std::mem::take(&mut in_play) {
                    continue;
                }
            }
            if !in_play {
                kept.push(line);
            }
            continue;
        }
        if in_play {
            continue;
        }
        if fence == 0 && is_play_line(t) {
            want_play = true;
            // Keep a sentence the keyword was glued to.
            if let Some((before, _)) = block_tail(t.trim_end_matches(['`', '*', ' '])) {
                kept.push(before);
            }
            continue;
        }
        if !t.is_empty() {
            want_play = false;
        }
        if fence == 0 && !parse_lookups(line).is_empty() {
            continue;
        }
        kept.push(line);
    }
    kept.join("\n").trim().to_string()
}

pub fn parse_lookups(raw: &str) -> Vec<Lookup> {
    let mut out = Vec::new();
    let mut fence = 0usize;
    // After a PLAY: (or bare RUN:) line, the next code block is the script.
    let mut play: Option<Vec<&str>> = None;
    let mut want_play = false;
    let mut is_page = true;
    for line in raw.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            let n = t.chars().take_while(|c| *c == '`').count();
            if fence == 0 {
                fence = n;
                if want_play {
                    want_play = false;
                    play = Some(Vec::new());
                }
            } else if n >= fence && t.chars().all(|c| c == '`') {
                fence = 0;
                if let Some(lines) = play.take() {
                    let script = lines.join("\n").trim().to_string();
                    let lookup = if is_page { Lookup::Play(script.clone()) } else { Lookup::Run(script.clone()) };
                    if !script.is_empty() && !out.contains(&lookup) && out.len() < MAX_LOOKUPS {
                        out.push(lookup);
                    }
                }
            }
            continue;
        }
        if fence > 0 {
            if let Some(lines) = play.as_mut() {
                lines.push(line);
            }
            continue;
        }
        if !t.is_empty() && want_play {
            want_play = false; // a PLAY: line not followed by its block
        }
        if let Some(page) = block_line(t) {
            want_play = true;
            is_page = page;
            continue;
        }
        let t = t.trim_start_matches(['-', '*', '>', ' ', '`']).trim_end_matches(['`', '*']);
        // Only the capitalised keywords count: "Run: open index.html" is advice for the human.
        let t = t.replacen(":**", ":", 1);
        let t = t.as_str();
        let arg = |n: usize| t[n..].trim().trim_matches(['`', '"', '\'']).trim().to_string();
        let lookup = if t.starts_with("READ:") {
            Lookup::Read(arg(5))
        } else if t.starts_with("SEARCH:") {
            Lookup::Search(arg(7))
        } else if t.starts_with("LIST:") {
            Lookup::List(arg(5))
        } else if t.starts_with("ASK:") {
            let q = t[4..].trim().to_string();
            if q.is_empty() {
                continue;
            }
            Lookup::Ask(q)
        } else if t.starts_with("RUN:") {
            let cmd = t[4..].trim().trim_matches('`').trim().to_string();
            if cmd.is_empty() {
                continue;
            }
            Lookup::Run(cmd)
        } else {
            continue;
        };
        if !out.contains(&lookup) && out.len() < MAX_LOOKUPS {
            out.push(lookup);
        }
    }
    out
}

fn is_text_file(rel: &str) -> bool {
    let ext = rel.rsplit('.').next().unwrap_or("").to_lowercase();
    CODE_EXTS.contains(&ext.as_str()) || !rel.contains('.')
}

/// Runs a lookup: a short label for the chat, and the result for the model.
/// A path a model gave, relative to the project. Models often start it with
/// the project's own name ("mygame/src/main.rs") or give it in full; both mean
/// the project itself, unless a folder of that name really is inside it.
fn project_rel(root: &Path, given: &str) -> String {
    let mut p = given.trim().trim_matches(['`', '"', '\'']).to_string();
    for base in [Some(root.to_path_buf()), root.canonicalize().ok()].into_iter().flatten() {
        let base = base.to_string_lossy().trim_end_matches('/').to_string();
        if let Some(rest) = p.strip_prefix(&base) {
            p = rest.trim_start_matches('/').to_string();
            break;
        }
    }
    let p = p.trim_start_matches("./").trim_end_matches('/').to_string();
    let p = if p == "." || p == "~" || p == "/" { String::new() } else { p };
    let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if !name.is_empty() && !root.join(&name).exists() {
        if p == name {
            return String::new();
        }
        if let Some(rest) = p.strip_prefix(&format!("{name}/")) {
            return rest.to_string();
        }
    }
    p
}

pub fn run_lookup(root: &Path, lookup: &Lookup) -> (String, String) {
    match lookup {
        Lookup::Read(given) => {
            let rel = &project_rel(root, given);
            let label = format!("Read {rel}");
            let Some(path) = safe_rel(rel) else { return (label, format!("READ {rel}: not a path inside the project.")) };
            // A symlink must not lead out of the project.
            let inside = match (root.join(&path).canonicalize(), root.canonicalize()) {
                (Ok(target), Ok(root)) => target.starts_with(root),
                _ => true, // missing: reported below
            };
            if !inside {
                return (label, format!("READ {rel}: not a path inside the project."));
            }
            match std::fs::read(root.join(path)) {
                Ok(bytes) if bytes.iter().take(8000).any(|b| *b == 0) => (label, format!("READ {rel}: a binary file.")),
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes);
                    let mut shown = String::new();
                    let mut lines = 0;
                    for line in text.lines() {
                        if lines >= 2000 || shown.len() > 80_000 {
                            break;
                        }
                        shown.push_str(line);
                        shown.push('\n');
                        lines += 1;
                    }
                    let total = text.lines().count();
                    let more = if total > lines { format!("\n(… {} more lines not shown)", total - lines) } else { String::new() };
                    (label, format!("READ {rel}:\n````\n{shown}````{more}"))
                }
                Err(_) => (label, format!("READ {rel}: no such file.")),
            }
        }
        Lookup::Search(needle) => {
            let label = format!("Searched \"{needle}\"");
            if needle.is_empty() {
                return (label, "SEARCH: empty search.".into());
            }
            let lower = needle.to_lowercase();
            let mut hits = Vec::new();
            'files: for rel in list_files(root).into_iter().filter(|r| is_text_file(r)) {
                let Ok(text) = std::fs::read_to_string(root.join(&rel)) else { continue };
                for (i, line) in text.lines().enumerate() {
                    if line.to_lowercase().contains(&lower) {
                        hits.push(format!("{rel}:{}: {}", i + 1, crate::views::truncate(line.trim(), 160)));
                        if hits.len() >= 80 {
                            break 'files;
                        }
                    }
                }
            }
            let body = if hits.is_empty() { "no matches".to_string() } else { hits.join("\n") };
            (label, format!("SEARCH \"{needle}\":\n{body}"))
        }
        Lookup::List(dir) => {
            let dir = project_rel(root, dir);
            let label = if dir.is_empty() || dir == "." { "Listed the project".to_string() } else { format!("Listed {dir}/") };
            let files: Vec<String> = list_files(root)
                .into_iter()
                .filter(|f| dir.is_empty() || dir == "." || f.starts_with(&format!("{dir}/")))
                .collect();
            let body = match (files.is_empty(), dir.is_empty()) {
                (false, _) => files.join("\n"),
                (true, true) => "the project folder is empty".to_string(),
                // Don't let "nothing in that folder" read as "the project is empty".
                (true, false) => {
                    let top: Vec<String> = list_files(root).into_iter().take(40).collect();
                    if top.is_empty() {
                        "nothing there; the project folder is empty".to_string()
                    } else {
                        format!("no folder `{dir}/` in the project. The project's files (paths are relative to it):\n{}", top.join("\n"))
                    }
                }
            };
            (label, format!("LIST {}:\n{body}", if dir.is_empty() { "." } else { &dir }))
        }
        Lookup::Run(cmd) => (format!("Ran `{cmd}`"), String::new()),
        Lookup::Play(_) => ("played the page".into(), String::new()),
        Lookup::Ask(q) => (format!("asked: {q}"), String::new()),
    }
}

// ---------- Commands ----------

/// The command that checks this project works (tests, a build), if one is
/// obvious from its files.
/// Godot's command-line binary: on the PATH, or inside the newest Godot app.
/// Looked up once.
pub fn godot_binary() -> Option<String> {
    static FOUND: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    FOUND.get_or_init(find_godot).clone()
}

fn find_godot() -> Option<String> {
    for name in ["godot", "godot4"] {
        if let Ok(out) = std::process::Command::new("which").arg(name).output()
            && out.status.success()
        {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(path);
            }
        }
    }
    let mut apps: Vec<std::path::PathBuf> = std::fs::read_dir("/Applications")
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Godot") && n.to_string_lossy().ends_with(".app")))
        .map(|p| p.join("Contents/MacOS/Godot"))
        .filter(|p| p.exists())
        .collect();
    // The newest version first (plain "Godot.app" is usually the latest download).
    apps.sort_by_key(|p| std::cmp::Reverse(godot_version(p)));
    apps.first().map(|p| p.to_string_lossy().into_owned())
}

fn godot_version(bin: &Path) -> Vec<u32> {
    std::process::Command::new(bin)
        .arg("--version")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().last().unwrap_or("").split('.').map_while(|p| p.parse().ok()).collect())
        .unwrap_or_default()
}

/// Loads a Godot project once. Godot exits 0 even when scripts fail to
/// parse, so the command fails if it printed an error.
pub fn godot_check(bin: &str) -> String {
    format!(
        "out=$({} --headless --path . --quit 2>&1); echo \"$out\"; ! echo \"$out\" | grep -qE 'SCRIPT ERROR|Parse Error|^ERROR:'",
        shell_quote(bin)
    )
}

fn shell_quote(s: &str) -> String {
    if s.chars().all(|c| c.is_alphanumeric() || "/._-".contains(c)) { s.to_string() } else { format!("'{}'", s.replace('\'', "'\\''")) }
}

pub fn detect_check(root: &Path) -> Option<String> {
    let has = |name: &str| root.join(name).exists();
    if has("Cargo.toml") {
        return Some("cargo test".into());
    }
    if has("package.json") {
        let pkg = std::fs::read_to_string(root.join("package.json")).unwrap_or_default();
        let scripts: serde_json::Value = serde_json::from_str(&pkg).unwrap_or_default();
        let script = |n: &str| scripts["scripts"][n].as_str().is_some_and(|s| !s.contains("no test specified"));
        if script("test") {
            return Some("npm test".into());
        }
        if script("build") {
            return Some("npm run build".into());
        }
    }
    if has("go.mod") {
        return Some("go test ./...".into());
    }
    let files = list_files(root);
    let py_tests = files.iter().any(|f| {
        let name = f.rsplit('/').next().unwrap_or(f);
        name.ends_with(".py") && (name.starts_with("test_") || name.ends_with("_test.py"))
    });
    if py_tests {
        return Some("python3 -m unittest".into());
    }
    if let Some(dir) = godot_project_dir(root) {
        // Loads the project and its scripts once, failing on script errors.
        return godot_binary().map(|b| godot_check(&b).replace("--path .", &format!("--path {}", shell_quote(&dir))));
    }
    // Node's built-in test runner.
    let js_tests = files.iter().any(|f| {
        let name = f.rsplit('/').next().unwrap_or(f);
        [".test.js", ".test.mjs", ".spec.js", ".spec.mjs"].iter().any(|s| name.ends_with(s))
    });
    if js_tests {
        return Some("node --test".into());
    }
    // Plain JavaScript: at least make sure every file parses.
    let js: Vec<&String> = files.iter().filter(|f| f.ends_with(".js") || f.ends_with(".mjs")).take(20).collect();
    if !js.is_empty() {
        let list: Vec<String> = js.iter().map(|f| format!("node --check {f}")).collect();
        return Some(list.join(" && "));
    }
    None
}

/// How the human runs the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunTarget {
    /// Open this file (a web page) in the default app.
    Open(String),
    /// Start this command in the project folder, until it ends or is stopped.
    Command(String),
}

impl RunTarget {
    pub fn label(&self) -> String {
        match self {
            RunTarget::Open(rel) => format!("Open {rel}"),
            RunTarget::Command(cmd) => cmd.clone(),
        }
    }
}

/// How to run the project, if it's clear.
/// The folder holding the project's project.godot, relative to the project:
/// "." at the top, or a folder one level down.
pub fn godot_project_dir(root: &Path) -> Option<String> {
    if root.join("project.godot").is_file() {
        return Some(".".into());
    }
    list_files(root)
        .into_iter()
        .find(|f| f.matches('/').count() == 1 && f.ends_with("/project.godot"))
        .map(|f| f.trim_end_matches("/project.godot").to_string())
}

pub fn detect_run(root: &Path) -> Option<RunTarget> {
    let has = |name: &str| root.join(name).is_file();
    if has("package.json") {
        let pkg = std::fs::read_to_string(root.join("package.json")).unwrap_or_default();
        let json: serde_json::Value = serde_json::from_str(&pkg).unwrap_or_default();
        let script = |n: &str| json["scripts"][n].is_string();
        let install = if root.join("node_modules").is_dir() { "" } else { "npm install && " };
        if script("dev") {
            return Some(RunTarget::Command(format!("{install}npm run dev")));
        }
        if script("start") {
            return Some(RunTarget::Command(format!("{install}npm start")));
        }
    }
    if has("Cargo.toml") {
        return Some(RunTarget::Command("cargo run".into()));
    }
    // A Godot project, at the top or one folder down (drivers sometimes nest it).
    if let Some(dir) = godot_project_dir(root)
        && let Some(bin) = godot_binary()
    {
        return Some(RunTarget::Command(format!("{} --path {}", shell_quote(&bin), shell_quote(&dir))));
    }
    if has("go.mod") {
        return Some(RunTarget::Command("go run .".into()));
    }
    for main in ["main.py", "app.py", "game.py"] {
        if has(main) {
            return Some(RunTarget::Command(format!("python3 {main}")));
        }
    }
    for page in ["index.html", "public/index.html", "src/index.html", "web/index.html"] {
        if has(page) {
            return Some(RunTarget::Open(page.into()));
        }
    }
    list_files(root).into_iter().find(|f| f.ends_with(".html")).map(RunTarget::Open)
}

/// A Chromium-family browser that can take headless screenshots, if one is installed.
pub fn headless_browser() -> Option<std::path::PathBuf> {
    [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    ]
    .iter()
    .map(std::path::PathBuf::from)
    .find(|p| p.is_file())
}

/// The arguments for a headless screenshot of `page` into `out`. The browser
/// gets a profile of its own, so it never touches the human's.
pub fn screenshot_args(page: &Path, out: &Path, profile: &Path) -> Vec<String> {
    vec![
        "--headless=new".into(),
        "--disable-gpu".into(),
        "--hide-scrollbars".into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--allow-file-access-from-files".into(),
        "--window-size=1200,900".into(),
        format!("--user-data-dir={}", profile.display()),
        format!("--screenshot={}", out.display()),
        file_url(page),
    ]
}

/// A screenshot of the project's web page, saved under .consortium/shots/.
/// None for projects that aren't a page, or with no browser to take it.
pub async fn screenshot(root: std::path::PathBuf) -> Option<std::path::PathBuf> {
    if rust_shot_ready(&root) {
        return rust_screenshot(root).await;
    }
    if godot_project_dir(&root).is_some() {
        return godot_screenshot(root).await;
    }
    let Some(RunTarget::Open(rel)) = detect_run(&root) else { return None };
    let browser = headless_browser()?;
    let root_real = root.canonicalize().ok()?;
    let page = root_real.join(&rel).canonicalize().ok()?;
    if !page.starts_with(&root_real) {
        return None;
    }
    let dir = root_real.join(".consortium/shots");
    std::fs::create_dir_all(&dir).ok()?;
    let out = dir.join(format!("{}.png", backup_stamp("shot")));
    let profile = fresh_profile(&root_real);
    let run = tokio::process::Command::new(browser)
        .args(screenshot_args(&page, &out, &profile))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .status();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(30), run).await;
    let _ = std::fs::remove_dir_all(&profile);
    out.is_file().then_some(out)
}

/// Whether the app can take a picture of this project for reviewers: a web
/// page with a browser installed, or a Godot game with Godot installed.
/// A macroquad game that saves its own screen when CONSORTIUM_SHOT is set.
pub fn rust_shot_ready(root: &Path) -> bool {
    let cargo = std::fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    cargo.contains("macroquad")
        && list_files(root).iter().filter(|f| f.starts_with("src/") && f.ends_with(".rs")).any(|f| {
            std::fs::read_to_string(root.join(f)).is_ok_and(|t| t.contains("CONSORTIUM_SHOT"))
        })
}

/// Runs the game with CONSORTIUM_SHOT set, so it saves its first second and exits. Built first if
/// needed, so the time limit allows for a compile. The window shows briefly.
async fn rust_screenshot(root: std::path::PathBuf) -> Option<std::path::PathBuf> {
    let root_real = root.canonicalize().ok()?;
    let shots = root_real.join(".consortium/shots");
    std::fs::create_dir_all(&shots).ok()?;
    let out = shots.join(format!("{}.png", backup_stamp("shot")));
    let run = sandboxed(&root_real, "cargo run --quiet")
        .current_dir(&root_real)
        .env("CONSORTIUM_SHOT", &out)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .status();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(180), run).await;
    out.is_file().then_some(out)
}

pub fn can_screenshot(root: &Path) -> bool {
    if rust_shot_ready(root) {
        return true;
    }
    if godot_project_dir(root).is_some() {
        return godot_binary().is_some();
    }
    matches!(detect_run(root), Some(RunTarget::Open(_))) && headless_browser().is_some()
}

/// The arguments that run a Godot game for a moment and save its frames,
/// silently and off-screen.
fn godot_shot_args(dir: &str, frames: &Path) -> Vec<String> {
    [
        "--path", dir, "--audio-driver", "Dummy", "--position", "20000,20000", "--write-movie",
        &frames.join("f.png").to_string_lossy(), "--fixed-fps", "30", "--quit-after", "45",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// Runs a Godot game for 1.5 seconds of game time and keeps its last frame.
async fn godot_screenshot(root: std::path::PathBuf) -> Option<std::path::PathBuf> {
    let bin = godot_binary()?;
    let root_real = root.canonicalize().ok()?;
    let dir = godot_project_dir(&root_real)?;
    let shots = root_real.join(".consortium/shots");
    let frames = shots.join(backup_stamp("frames"));
    std::fs::create_dir_all(&frames).ok()?;
    let run = tokio::process::Command::new(bin)
        .args(godot_shot_args(&dir, &frames))
        .current_dir(&root_real)
        .env("HOME", godot_home(&root_real))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .status();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(40), run).await;
    let last = last_frame(&frames);
    let out = shots.join(format!("{}.png", backup_stamp("shot")));
    let kept = last.and_then(|f| std::fs::rename(f, &out).ok()).is_some();
    let _ = std::fs::remove_dir_all(&frames);
    kept.then_some(out)
}

/// The newest frame Godot wrote (f00000044.png sorts last).
fn last_frame(frames: &Path) -> Option<std::path::PathBuf> {
    let mut all: Vec<_> = std::fs::read_dir(frames).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    all.sort();
    all.pop()
}

/// A new, empty browser profile for one run, so every check starts like a
/// first visit (no saved data from earlier runs). The caller removes it.
fn fresh_profile(root_real: &Path) -> std::path::PathBuf {
    // The shared profile earlier versions used.
    let old = root_real.join(".consortium/browser");
    if old.is_dir() && !old.is_symlink() {
        let _ = std::fs::remove_dir_all(&old);
    }
    root_real.join(".consortium/browsers").join(backup_stamp("profile"))
}

/// Helpers a PLAY script can use, and the code that reports back.
const PLAY_HARNESS: &str = r#"
const __out = { log: [], errors: [] };
window.addEventListener('error', e => __out.errors.push(String(e.message || e)));
window.addEventListener('unhandledrejection', e => __out.errors.push('Unhandled: ' + String(e.reason)));
const __ce = console.error.bind(console);
console.error = (...a) => { __out.errors.push(a.map(String).join(' ')); __ce(...a); };
const log = (...a) => __out.log.push(a.map(x => typeof x === 'string' ? x : JSON.stringify(x)).join(' '));
const $ = s => typeof s === 'string' ? document.querySelector(s) : s;
const $$ = s => Array.from(document.querySelectorAll(s));
const __need = s => { const e = $(s); if (!e) throw new Error('No element matches ' + s); return e; };
const click = s => __need(s).click();
const type = (s, t) => { const e = __need(s); e.focus(); e.value = t;
  e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); };
const key = (k, s) => { const e = s ? __need(s) : (document.activeElement || document.body);
  for (const t of ['keydown', 'keyup']) e.dispatchEvent(new KeyboardEvent(t, { key: k, bubbles: true })); };
const wait = ms => new Promise(r => setTimeout(r, ms));
const text = s => { const e = $(s); return e ? e.textContent.trim() : null; };
let __done = false;
const __finish = cut => { if (__done) return; __done = true;
  if (cut) __out.errors.push('The script was stopped at the 60 s limit (page time) before it finished.');
  const p = document.createElement('pre'); p.id = '__consortium_play';
  p.textContent = encodeURIComponent(JSON.stringify({ ...__out, page: (document.body.innerText || '').slice(0, 1500) }));
  document.documentElement.append(p); };
window.addEventListener('load', () => {
  setTimeout(() => __finish(true), 60000);
  (async () => { __USER__
  })().catch(e => __out.errors.push('Script failed: ' + (e && e.message || e))).finally(() => setTimeout(() => __finish(false), 50));
});
"#;

/// The throwaway page a PLAY script runs in: the project's page with a <base>
/// pointing back at its folder and the script added at the end.
pub fn play_page(page_html: &str, page_dir: &Path, script: &str) -> String {
    let base = format!("<base href=\"{}/\">", file_url(page_dir));
    // Models often forget to await wait(); a pause that doesn't pause gives wrong evidence.
    let script = script.replace("await wait(", "wait(").replace("wait(", "await wait(");
    let harness = PLAY_HARNESS.replace("__USER__", &script.replace("</", "<\\/"));
    let tail = format!("<script>{harness}</script>");
    let lower = page_html.to_lowercase();
    let mut html = match lower.find("<head>") {
        Some(i) => format!("{}{base}{}", &page_html[..i + 6], &page_html[i + 6..]),
        None => format!("{base}{page_html}"),
    };
    match html.to_lowercase().rfind("</body>") {
        Some(i) => html.insert_str(i, &tail),
        None => html.push_str(&tail),
    }
    html
}

/// A file:// URL for a local path, with the characters URLs can't hold escaped.
pub fn file_url(path: &Path) -> String {
    let mut out = String::from("file://");
    for c in path.display().to_string().chars() {
        match c {
            ' ' => out.push_str("%20"),
            '#' => out.push_str("%23"),
            '?' => out.push_str("%3F"),
            '%' => out.push_str("%25"),
            c => out.push(c),
        }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What a PLAY run reported, read from the page Chrome dumped.
pub fn play_report(dom: &str) -> Option<String> {
    let start = dom.find("<pre id=\"__consortium_play\">")? + "<pre id=\"__consortium_play\">".len();
    let end = start + dom[start..].find("</pre>")?;
    let v: serde_json::Value = serde_json::from_str(&percent_decode(&dom[start..end])).ok()?;
    let list = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("\n")).unwrap_or_default();
    let (log, errors) = (list("log"), list("errors"));
    Some(format!(
        "Log:\n{}\n\nPage errors:\n{}\n\nPage text afterwards:\n{}",
        if log.is_empty() { "(nothing logged)" } else { &log },
        if errors.is_empty() { "none" } else { &errors },
        v["page"].as_str().unwrap_or("").trim()
    ))
}

/// Runs a PLAY script against the project's web page in a hidden browser.
/// Returns a label for the chat and the result for the model.
pub async fn play(root: std::path::PathBuf, script: String) -> (String, String) {
    let label = "played the page".to_string();
    let fail = |why: &str| (label.clone(), format!("PLAY -> couldn't run: {why}"));
    let Some(RunTarget::Open(rel)) = detect_run(&root) else { return fail("this project isn't a web page") };
    let Some(browser) = headless_browser() else { return fail("no Chrome, Chromium, Brave or Edge installed") };
    let Ok(root_real) = root.canonicalize() else { return fail("no project folder") };
    let Ok(page) = root_real.join(&rel).canonicalize() else { return fail("the page is missing") };
    if !page.starts_with(&root_real) {
        return fail("the page is outside the project");
    }
    let Ok(html) = std::fs::read_to_string(&page) else { return fail("couldn't read the page") };
    let dir = root_real.join(".consortium/play");
    if std::fs::create_dir_all(&dir).is_err() {
        return fail("couldn't make .consortium/play");
    }
    let harness = dir.join(format!("{}.html", backup_stamp("play")));
    let profile = fresh_profile(&root_real);
    let page_dir = page.parent().unwrap_or(&root_real).to_path_buf();
    if std::fs::write(&harness, play_page(&html, &page_dir, &script)).is_err() {
        return fail("couldn't write the test page");
    }
    let run = tokio::process::Command::new(browser)
        .args([
            "--headless=new".to_string(),
            "--disable-gpu".into(),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            "--allow-file-access-from-files".into(),
            "--virtual-time-budget=65000".into(),
            format!("--user-data-dir={}", profile.display()),
            "--dump-dom".into(),
            file_url(&harness),
        ])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(45), run).await;
    let _ = std::fs::remove_file(&harness);
    let _ = std::fs::remove_dir_all(&profile);
    let Ok(Ok(out)) = out else { return fail("the browser didn't finish in 45 s") };
    match play_report(&String::from_utf8_lossy(&out.stdout)) {
        Some(report) => (label, format!("PLAY {rel} ->\n{report}")),
        None => fail("the page never finished loading (a script error before load?)"),
    }
}

/// How long a command may run before it's stopped.
const RUN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(180);
/// Output kept from a command: the end, where errors usually are.
const RUN_OUTPUT: usize = 12_000;

/// Tools that are only safe to "always allow" together with their subcommand.
const MULTI_TOOLS: &[&str] = &[
    "cargo", "npm", "npx", "pnpm", "yarn", "bun", "deno", "git", "go", "make", "pip", "pip3", "python", "python3",
    "node", "swift", "dotnet", "godot", "uv", "poetry",
];
/// Never "always allowed": each use is asked about.
const RISKY: &[&str] = &["rm", "sudo", "mv", "dd", "chmod", "chown", "curl", "wget", "ssh", "scp", "kill", "killall"];

/// The rule "always allow" would save for this command ("cargo test",
/// "ls"), or None when it should be asked about every time.
pub fn allow_rule(cmd: &str) -> Option<String> {
    if cmd.contains([';', '&', '|', '>', '<', '`', '\n']) || cmd.contains("$(") {
        return None;
    }
    let mut words = cmd.split_whitespace();
    let first = words.next()?;
    if RISKY.contains(&first) {
        return None;
    }
    if MULTI_TOOLS.contains(&first) {
        let second = words.next()?;
        if first == "git" && ["push", "reset", "clean", "checkout", "rebase"].contains(&second) {
            return None;
        }
        return Some(format!("{first} {second}"));
    }
    Some(first.to_string())
}

/// Commands that only read files or check syntax: allowed without asking.
fn is_safe(cmd: &str) -> bool {
    if cmd.contains([';', '&', '|', '>', '<', '`', '\n']) || cmd.contains("$(") {
        return false;
    }
    let words: Vec<&str> = cmd.split_whitespace().collect();
    // Only inside the project: no absolute paths, home, parent folders or variables.
    let outside = |w: &&str| {
        let w = w.trim_matches(['"', '\'']);
        w.starts_with('/') || w.starts_with('~') || w.contains("..") || w.contains('$') || w.contains("=/")
    };
    if words.iter().skip(1).any(outside) {
        return false;
    }
    match words.as_slice() {
        ["ls" | "cat" | "head" | "tail" | "wc" | "pwd" | "grep" | "rg" | "file" | "stat", ..] => true,
        ["find", rest @ ..] => !rest.iter().any(|w| ["-exec", "-execdir", "-delete", "-ok", "-okdir", "-fprint"].contains(w)),
        ["node", "--check", ..] => true,
        ["python3" | "python", "-m", "py_compile", ..] => true,
        ["git", "status" | "diff" | "log" | "show", ..] => !words.iter().any(|w| w.starts_with("--output")),
        _ => false,
    }
}

/// Whether a command may run without asking: read-only and syntax checks,
/// or covered by a saved "always allow" rule.
pub fn is_allowed(rules: &[String], cmd: &str) -> bool {
    is_safe(cmd) || allow_rule(cmd).is_some_and(|rule| rules.contains(&rule))
}

#[derive(Debug, Clone)]
pub struct RunResult {
    pub code: Option<i32>,
    pub output: String,
    pub timed_out: bool,
}

/// Kills a process group when dropped (it's a no-op if it already exited).
struct KillGroup(u32);

/// Removes a command's scratch folder when the command is done.
struct ClearDir(std::path::PathBuf);

impl Drop for ClearDir {
    fn drop(&mut self) {
        if self.0.components().any(|c| c.as_os_str() == ".consortium") {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

impl Drop for KillGroup {
    fn drop(&mut self) {
        let _ = std::process::Command::new("/bin/kill")
            .args(["-9", &format!("-{}", self.0)])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

/// Runs a command in the project folder through the login shell.
#[cfg_attr(not(test), allow(dead_code))] // the live tests use it
pub async fn run_command(root: std::path::PathBuf, cmd: String) -> RunResult {
    run_command_live(root, cmd, |_| {}).await
}

/// Runs a command, handing each piece of output to `on_output` as it arrives.
pub async fn run_command_live(root: std::path::PathBuf, cmd: String, on_output: impl FnMut(String)) -> RunResult {
    run_command_for(root, cmd, Some(RUN_TIMEOUT), true, on_output).await
}

/// Like `run_command_live`, with a time limit of its own (None: until it ends
/// or is stopped, for the human's own runs such as a dev server).
/// Where Godot keeps `user://` (saves, settings) during the models' runs: inside the project, so a
/// test can't overwrite the player's real saves. The Run button keeps the real home.
pub fn godot_home(root: &Path) -> std::path::PathBuf {
    root.join(".consortium/home")
}

/// For a command that runs Godot: an `export HOME=…;` to put before it. Set after the login profile
/// has loaded, so PATH and the rest still come from the real home.
fn godot_home_prefix(root: &Path, cmd: &str) -> String {
    if !cmd.to_lowercase().contains("godot") {
        return String::new();
    }
    let home = godot_home(root);
    let _ = std::fs::create_dir_all(&home);
    format!("export HOME={}; ", shell_quote(&home.to_string_lossy()))
}

pub async fn run_command_for(
    root: std::path::PathBuf,
    cmd: String,
    limit: Option<std::time::Duration>,
    // A model's command: sandboxed, with Godot saves kept in the project. Brett's own Run is neither.
    model: bool,
    mut on_output: impl FnMut(String),
) -> RunResult {
    use tokio::io::AsyncReadExt;
    if lone_heredoc(&cmd) {
        on_output(HEREDOC_HINT.to_string());
        return RunResult { code: Some(2), output: HEREDOC_HINT.into(), timed_out: false };
    }
    // Scratch files go in a folder inside the project, cleared when the command ends.
    let scratch = root.join(".consortium/tmp").join(backup_stamp("run"));
    let _ = std::fs::create_dir_all(&scratch);
    let _clear = ClearDir(scratch.clone());
    let home = if model { godot_home_prefix(&root, &cmd) } else { String::new() };
    let script = format!("{{ {home}{cmd}\n}} 2>&1");
    let mut shell = if model { sandboxed(&root, &script) } else { plain_shell(&script) };
    if model {
        // zsh makes here-document files under TMPPREFIX (default /tmp/zsh), not TMPDIR.
        shell.env("TMPDIR", &scratch).env("TMPPREFIX", scratch.join("zsh"));
    }
    let child = shell
        .current_dir(&root)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .kill_on_drop(true)
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return RunResult { code: None, output: format!("couldn't start: {e}"), timed_out: false },
    };
    // Stop or a timeout ends everything the command started, not just the shell.
    let _group = child.id().map(KillGroup);
    let mut stdout = child.stdout.take().expect("piped stdout");
    // No limit: a deadline far enough away never comes.
    let deadline = tokio::time::Instant::now() + limit.unwrap_or(std::time::Duration::from_secs(60 * 60 * 24 * 365));
    let mut output: Vec<u8> = Vec::new();
    let mut buf = [0u8; 4096];
    let mut timed_out = false;
    loop {
        match tokio::time::timeout_at(deadline, stdout.read(&mut buf)).await {
            Ok(Ok(0)) => break,
            Ok(Ok(n)) => {
                on_output(String::from_utf8_lossy(&buf[..n]).to_string());
                output.extend_from_slice(&buf[..n]);
                // Keep memory bounded on chatty commands.
                if output.len() > RUN_OUTPUT * 4 {
                    output.drain(..output.len() - RUN_OUTPUT * 2);
                }
            }
            Ok(Err(_)) => break,
            Err(_) => {
                timed_out = true;
                let _ = child.kill().await;
                break;
            }
        }
    }
    let code = if timed_out { None } else { child.wait().await.ok().and_then(|s| s.code()) };
    let mut text = String::from_utf8_lossy(&output).to_string();
    if text.len() > RUN_OUTPUT {
        let mut cut = text.len() - RUN_OUTPUT;
        while !text.is_char_boundary(cut) {
            cut += 1;
        }
        text = format!("(… earlier output cut)\n{}", &text[cut..]);
    }
    if timed_out {
        text.push_str(&format!("\n(stopped after {} seconds)", RUN_TIMEOUT.as_secs()));
    }
    RunResult { code, output: text, timed_out }
}

/// What a model is told about a command it ran.
pub fn run_report(cmd: &str, r: &RunResult) -> String {
    let status = match (r.code, r.timed_out) {
        (_, true) => "timed out".to_string(),
        (Some(c), _) => format!("exit code {c}"),
        (None, _) => "didn't finish".to_string(),
    };
    let output = if r.output.trim().is_empty() { "(no output)" } else { r.output.trim_end() };
    let hint = if r.code != Some(0) && output.to_lowercase().contains("operation not permitted") {
        "\n(App: commands can only write inside the project folder, plus the toolchains' own caches. Put scratch \
         files in $TMPDIR, which is inside the project.)"
    } else {
        ""
    };
    format!("RUN `{cmd}` ({status}):\n````\n{output}\n````{hint}")
}

/// Models' commands may write only inside the project, the system's per-user temp folders and the
/// toolchains' caches; they can read anything. Paths come in as parameters, never spliced in.
const SANDBOX: &str = r#"(version 1)
(allow default)
(deny file-write*)
(allow file-write*
  (subpath (param "PROJECT"))
  (subpath "/dev")
  (subpath "/private/var/folders")
  (subpath (string-append (param "HOME") "/.cargo"))
  (subpath (string-append (param "HOME") "/.rustup"))
  (subpath (string-append (param "HOME") "/.npm"))
  (subpath (string-append (param "HOME") "/.cache"))
  (subpath (string-append (param "HOME") "/Library/Caches")))"#;

/// A login zsh running `script`, as Brett's own Run does.
fn plain_shell(script: &str) -> tokio::process::Command {
    let mut c = tokio::process::Command::new("/bin/zsh");
    c.arg("-lc").arg(script);
    c
}

/// A login zsh running `script` in the project, inside the write sandbox when macOS has one.
fn sandboxed(root: &Path, script: &str) -> tokio::process::Command {
    let exec = Path::new("/usr/bin/sandbox-exec");
    let home = std::env::var("HOME").unwrap_or_default();
    let project = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let mut c = if exec.exists() && !home.is_empty() {
        let mut c = tokio::process::Command::new(exec);
        c.arg("-p").arg(SANDBOX).arg("-D").arg(format!("PROJECT={}", project.display()));
        c.arg("-D").arg(format!("HOME={home}")).arg("/bin/zsh");
        c
    } else {
        tokio::process::Command::new("/bin/zsh")
    };
    c.arg("-lc").arg(script);
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_checks() {
        let root = std::env::temp_dir().join(format!("consortium-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(detect_check(&root), None);
        std::fs::write(root.join("game.js"), "let x = 1;").unwrap();
        assert_eq!(detect_check(&root).as_deref(), Some("node --check game.js"));
        std::fs::write(root.join("game.test.js"), "").unwrap();
        assert_eq!(detect_check(&root).as_deref(), Some("node --test"));
        std::fs::write(root.join("test_game.py"), "").unwrap();
        assert_eq!(detect_check(&root).as_deref(), Some("python3 -m unittest"));
        std::fs::write(root.join("package.json"), r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1","build":"vite build"}}"#).unwrap();
        assert_eq!(detect_check(&root).as_deref(), Some("npm run build"));
        std::fs::write(root.join("Cargo.toml"), "").unwrap();
        assert_eq!(detect_check(&root).as_deref(), Some("cargo test"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn allow_rules() {
        assert_eq!(allow_rule("cargo test --quiet").as_deref(), Some("cargo test"));
        assert_eq!(allow_rule("ls -la").as_deref(), Some("ls"));
        assert_eq!(allow_rule("rm -rf build"), None);
        assert_eq!(allow_rule("npm test && rm x"), None);
        assert_eq!(allow_rule("git push"), None);
        assert!(is_allowed(&["cargo test".into()], "cargo test -- foo"));
        assert!(!is_allowed(&["cargo test".into()], "cargo run"));
        // Read-only and syntax checks need no rule.
        assert!(is_allowed(&[], "ls -la src"));
        assert!(is_allowed(&[], "node --check game.js"));
        assert!(is_allowed(&[], "git diff HEAD~1"));
        assert!(!is_allowed(&[], "find . -name '*.tmp' -delete"));
        assert!(!is_allowed(&[], "cat a.txt > b.txt"));
        assert!(!is_allowed(&[], "node --check a.js && node a.js"));
        assert!(!is_allowed(&[], "cargo test"));
        assert!(!is_allowed(&[], "cat ~/Library/settings.json"));
        assert!(!is_allowed(&[], "cat /etc/hosts"));
        assert!(!is_allowed(&[], "ls ../.."));
        assert!(!is_allowed(&[], "grep -r key $HOME"));
    }

    #[test]
    fn notes() {
        let root = std::env::temp_dir().join(format!("consortium-notes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("notes")).unwrap();
        assert_eq!(read_notes(&root), "");
        std::fs::write(root.join("notes/PLAN.md"), "# Plan\n- [ ] board").unwrap();
        std::fs::write(root.join("notes/PROJECT.md"), "Run: open index.html").unwrap();
        std::fs::write(root.join("game.js"), "let x = 1;").unwrap();
        let decisions = vec![crate::data::Decision {
            verdict: crate::data::Verdict::Adopted, text: "Use a canvas".into(), by: "Grok".into(),
            why: String::new(), at: 0, source: String::new(),
        }];
        write_kept_notes(&root, &decisions, &[]);
        let notes = read_notes(&root);
        // PROJECT first, then PLAN, then the kept DECISIONS.
        let (a, b, c) = (notes.find("PROJECT.md").unwrap(), notes.find("PLAN.md").unwrap(), notes.find("DECISIONS.md").unwrap());
        assert!(a < b && b < c, "{notes}");
        assert!(notes.contains("**Adopted**: Use a canvas (from Grok)"));
        assert!(!root.join("notes/IDEAS.md").exists());
        // The code snapshot leaves the notes out.
        let snap = snapshot(&root);
        assert!(snap.contains("game.js") && !snap.contains("PLAN.md"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_run() {
        let root = std::env::temp_dir().join(format!("consortium-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("pages")).unwrap();
        assert_eq!(detect_run(&root), None);
        std::fs::write(root.join("pages/game.html"), "").unwrap();
        assert_eq!(detect_run(&root), Some(RunTarget::Open("pages/game.html".into())));
        std::fs::write(root.join("index.html"), "").unwrap();
        assert_eq!(detect_run(&root), Some(RunTarget::Open("index.html".into())));
        std::fs::write(root.join("main.py"), "").unwrap();
        assert_eq!(detect_run(&root), Some(RunTarget::Command("python3 main.py".into())));
        std::fs::write(root.join("package.json"), r#"{"scripts":{"start":"node server.js","dev":"vite"}}"#).unwrap();
        assert_eq!(detect_run(&root), Some(RunTarget::Command("npm install && npm run dev".into())));
        std::fs::create_dir_all(root.join("node_modules")).unwrap();
        assert_eq!(detect_run(&root), Some(RunTarget::Command("npm run dev".into())));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// cargo test live_screenshot -- --ignored --nocapture   (OUT=a web project)
    #[tokio::test]
    #[ignore]
    async fn live_screenshot() {
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let shot = screenshot(root).await.expect("no screenshot");
        println!("shot: {} ({} bytes)", shot.display(), std::fs::metadata(&shot).unwrap().len());
    }

    /// cargo test live_play -- --ignored --nocapture   (OUT=a web project, SCRIPT=js)
    #[tokio::test]
    #[ignore]
    async fn live_play() {
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let (label, result) = play(root.clone(), std::env::var("SCRIPT").expect("SCRIPT")).await;
        println!("{label}\n{result}");
        assert!(std::fs::read_dir(root.join(".consortium/play")).unwrap().next().is_none(), "test page left behind");
    }

    /// cargo test live_commit -- --ignored --nocapture   (OUT=a git project, FILES=a,b MSG=...)
    #[test]
    #[ignore]
    fn live_commit() {
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        let files: Vec<String> = std::env::var("FILES").unwrap().split(',').map(String::from).collect();
        println!("changed before: {:?}", changed_since_commit(&root));
        println!("commit: {:?}", commit_paths(&root, &files, &std::env::var("MSG").unwrap()));
        println!("log: {:?}", git_log(&root, 3));
        println!("changed after: {:?}", changed_since_commit(&root));
    }

    /// cargo test live_snapshot -- --ignored --nocapture   (OUT=project, MSG=request)
    #[test]
    #[ignore]
    fn live_snapshot() {
        let root = std::path::PathBuf::from(std::env::var("OUT").unwrap());
        let snap = snapshot_focused(&root, &[], &std::env::var("MSG").unwrap_or_default());
        let full: Vec<&str> = snap.lines().filter_map(|l| l.strip_prefix("FILE: ")).collect();
        println!("{} KB, {} files in full; first: {:?}", snap.len() / 1024, full.len(), &full[..full.len().min(5)]);
        println!("pricing in full: {}", full.contains(&"shop/pricing.py"));
    }

    #[test]
    fn multi_line_runs() {
        let reply = "Checking edges.\n\nRUN:\n```sh\npython3 - <<'PY'\nprint(1 + 1)\nPY\n```\n\nRUN: cargo test\n\n```sh\necho not a lookup\n```";
        let got = parse_lookups(reply);
        assert_eq!(got, vec![Lookup::Run("python3 - <<'PY'\nprint(1 + 1)\nPY".into()), Lookup::Run("cargo test".into())]);
        let shown = strip_lookups(reply);
        assert!(shown.starts_with("Checking edges.") && shown.contains("echo not a lookup"));
        assert!(!shown.contains("RUN") && !shown.contains("print(1 + 1)"), "{shown}");
        // The keyword glued to the end of a sentence still opens a script.
        let glued = "I'm running a few cases.RUN:\n```sh\necho hi\n```";
        assert_eq!(parse_lookups(glued), vec![Lookup::Run("echo hi".into())]);
        assert_eq!(strip_lookups(glued), "I'm running a few cases.");
        assert!(parse_lookups("We should RERUN:\n```sh\necho no\n```").is_empty());
        assert!(!looks_like_path("3.0") && !looks_like_path("1.25") && looks_like_path("main.rs") && looks_like_path("a.mp3"));
        assert!(lone_heredoc("python3 - << 'PY'"));
        assert!(lone_heredoc("cat <<EOF > x.txt"));
        assert!(!lone_heredoc("grep x <<< \"$s\""));
        assert!(!lone_heredoc("echo 1 << 2"[..9].trim()));
        assert!(!lone_heredoc("python3 - <<'PY'\nprint(1)\nPY"));
    }

    #[tokio::test]
    async fn commands_get_a_scratch_folder_inside_the_project() {
        let root = std::env::temp_dir().join(format!("consortium-scratch-{}", crate::data::new_id()));
        std::fs::create_dir_all(&root).unwrap();
        // Here-documents still work inside the sandbox.
        let r = run_command(root.clone(), "cat <<'X'\nheredoc ok\nX".into()).await;
        assert!(r.output.contains("heredoc ok"), "{}", r.output);
        // Writes outside the project are refused, with a hint; inside works.
        let outside = std::path::PathBuf::from(format!("/private/tmp/consortium-outside-{}", std::process::id()));
        let r = run_command(root.clone(), format!("echo x > '{}'; echo y > inside.txt", outside.display())).await;
        assert!(!outside.exists(), "wrote outside: {}", r.output);
        assert!(root.join("inside.txt").exists(), "{}", r.output);
        let r = run_command(root.clone(), format!("echo x > '{}'", outside.display())).await;
        assert!(run_report("x", &r).contains("only write inside the project"), "{}", r.output);
        // Godot runs get a home inside the project; other commands keep the real one.
        let r = run_command(root.clone(), "echo godot $HOME".into()).await;
        assert!(r.output.contains(".consortium/home"), "{}", r.output);
        let r = run_command(root.clone(), "echo $HOME".into()).await;
        assert!(!r.output.contains(".consortium"), "{}", r.output);
        let r = run_command(root.clone(), "echo $TMPDIR; touch $TMPDIR/x && ls $TMPDIR".into()).await;
        assert_eq!(r.code, Some(0));
        assert!(r.output.contains(".consortium/tmp/") && r.output.contains("x"), "{}", r.output);
        assert!(std::fs::read_dir(root.join(".consortium/tmp")).unwrap().next().is_none(), "scratch left behind");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// cargo test live_multiline_run -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_multiline_run() {
        let root = std::env::temp_dir();
        let script = "python3 - <<'PY'\nimport sys\nprint('lines', 2 + 2)\nPY\necho done";
        let r = run_command(root.clone(), script.into()).await;
        println!("{:?} {}", r.code, r.output);
        assert_eq!(r.code, Some(0));
        assert!(r.output.contains("lines 4") && r.output.contains("done"));
        let r = run_command(root, "python3 - << 'PY'".into()).await;
        assert!(r.output.starts_with("Not run"), "{}", r.output);
    }

    #[test]
    fn leftovers_are_set_aside() {
        let root = std::env::temp_dir().join(format!("consortium-left-{}", crate::data::new_id()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        let before = list_files(&root);
        std::fs::write(root.join("todos.json"), "[]").unwrap();
        std::fs::create_dir_all(root.join("out/deep")).unwrap();
        std::fs::write(root.join("out/deep/x.txt"), "x").unwrap();
        let left = leftovers(&before, &list_files(&root));
        assert_eq!(left, vec!["todos.json".to_string(), "out/deep/x.txt".to_string()]);
        assert_eq!(set_aside(&root, &left).len(), 2);
        assert_eq!(list_files(&root), vec!["src/main.rs".to_string()]);
        assert!(!root.join("out").exists(), "empty folders the check made go too");
        let kept = std::fs::read_dir(root.join(".consortium/leftovers")).unwrap().next().unwrap().unwrap().path();
        assert!(kept.join("todos.json").exists() && kept.join("out/deep/x.txt").exists());
        assert!(complete_list(&before));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// cargo test live_rust_shot -- --ignored --nocapture   (OUT=a macroquad game with the shot hook)
    #[tokio::test]
    #[ignore]
    async fn live_rust_shot() {
        let root = std::path::PathBuf::from(std::env::var("OUT").expect("OUT"));
        assert!(can_screenshot(&root) && rust_shot_ready(&root));
        let shot = screenshot(root).await.expect("no screenshot");
        println!("{}", shot.display());
    }

    #[test]
    fn rust_games_that_save_a_shot() {
        let root = std::env::temp_dir().join(format!("consortium-rshot-{}", crate::data::new_id()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("Cargo.toml"), "[dependencies]\nmacroquad = \"0.4\"\n").unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        assert!(!rust_shot_ready(&root));
        std::fs::write(root.join("src/main.rs"), "// std::env::var(\"CONSORTIUM_SHOT\")").unwrap();
        assert!(rust_shot_ready(&root) && can_screenshot(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn godot_shots() {
        let frames = std::env::temp_dir().join(format!("consortium-frames-{}", crate::data::new_id()));
        std::fs::create_dir_all(&frames).unwrap();
        for n in [9, 44, 10] {
            std::fs::write(frames.join(format!("f{n:08}.png")), "x").unwrap();
        }
        std::fs::write(frames.join("f.wav"), "x").unwrap();
        assert_eq!(last_frame(&frames).unwrap().file_name().unwrap(), "f00000044.png");
        let args = godot_shot_args("game", &frames).join(" ");
        assert!(args.contains("--path game") && args.contains("--write-movie") && args.contains("--audio-driver Dummy"));
        let _ = std::fs::remove_dir_all(&frames);
    }

    /// cargo test live_godot_shot -- --ignored --nocapture   (OUT=a Godot project)
    #[tokio::test]
    #[ignore]
    async fn live_godot_shot() {
        let root = std::path::PathBuf::from(std::env::var("OUT").unwrap());
        assert!(can_screenshot(&root));
        let shot = screenshot(root.clone()).await.expect("no shot");
        println!("shot: {}", shot.display());
        assert!(std::fs::read_dir(root.join(".consortium/shots")).unwrap().flatten().all(|e| e.path().is_file()), "frames left behind");
    }

    #[test]
    fn runs_godot_projects() {
        let root = std::env::temp_dir().join(format!("consortium-godot-{}", crate::data::new_id()));
        std::fs::create_dir_all(root.join("game")).unwrap();
        std::fs::write(root.join("game/project.godot"), "config_version=5\n").unwrap();
        assert_eq!(godot_project_dir(&root).as_deref(), Some("game"));
        if let Some(bin) = godot_binary() {
            let Some(RunTarget::Command(cmd)) = detect_run(&root) else { panic!("no run target") };
            assert!(cmd.contains("--path game") && cmd.contains(&bin.replace(' ', "")[..5]), "{cmd}");
            assert!(detect_check(&root).unwrap().contains("--headless --path game"));
        }
        std::fs::write(root.join("project.godot"), "config_version=5\n").unwrap();
        assert_eq!(godot_project_dir(&root).as_deref(), Some("."));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn loosely_labelled_files() {
        let reply = "Here's the game.\n\n**src/main.rs**\n```rust\nfn main() {}\n```\n\n### `player.gd`:\n```gdscript\nextends Node2D\n```\n\n```toml Cargo.toml\n[package]\n```\n\nRun it with cargo run.\n\n```bash\ncargo run\n```";
        let (prose, files, cut) = parse_files_writing(reply);
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["src/main.rs", "player.gd", "Cargo.toml"]);
        assert_eq!(files[0].contents, "fn main() {}\n");
        assert!(cut.is_empty() && prose.contains("cargo run") && !prose.contains("fn main"));
        // Reviews and plans stay strict: a quoted snippet is never saved over a file.
        assert!(parse_files(reply).1.is_empty());
        // Plain prose with a file name isn't a header unless code follows.
        assert!(parse_files_writing("I changed main.rs.\n\nNothing else.").1.is_empty());
        assert!(compact_stream("**src/main.rs**\n```rust\nfn main() {}\n").contains("Writing `src/main.rs`"));
    }

    #[test]
    fn focused_snapshots() {
        let root = std::env::temp_dir().join(format!("consortium-snap-{}", crate::data::new_id()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        // 60 modules of ~3 KB each: too big to send whole.
        for i in 0..60 {
            let body = format!("def handler_{i}(x):\n    return x\n\nclass Model{i}:\n    pass\n{}", "# padding\n".repeat(300));
            std::fs::write(root.join(format!("src/mod_{i:02}.py")), body).unwrap();
        }
        std::fs::write(root.join("src/billing.py"), "def charge(amount):\n    return amount\n").unwrap();
        let snap = snapshot_focused(&root, &["src/mod_07.py".into()], "Fix the rounding in billing please");
        assert!(snap.len() < SNAPSHOT_BUDGET + OUTLINE_BUDGET + 500);
        let full = |rel: &str| snap.contains(&format!("FILE: {rel}\n"));
        assert!(full("src/mod_07.py") && full("src/billing.py"), "changed and named files come first");
        assert!(snap.contains("Other files, not shown in full"));
        assert!(snap.contains("(305 lines): handler_"), "outline names the functions: {}", &snap[snap.len() - 400..]);
        // A small project is sent whole, as before.
        let small = std::env::temp_dir().join(format!("consortium-snap-{}", crate::data::new_id()));
        std::fs::create_dir_all(&small).unwrap();
        std::fs::write(small.join("a.py"), "x = 1\n").unwrap();
        assert_eq!(snapshot_focused(&small, &[], ""), "FILE: a.py\n````\nx = 1\n````\n\n");
        assert_eq!(outline("web/app.js", "export function start() {}\nexport default class App {}\n  function inner() {}\n"), "- web/app.js (3 lines): start, App");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&small);
    }

    #[test]
    fn commits_only_the_teams_files() {
        let root = std::env::temp_dir().join(format!("consortium-git-{}", crate::data::new_id()));
        std::fs::create_dir_all(&root).unwrap();
        assert!(!is_git_repo(&root));
        assert!(commit_paths(&root, &["a.txt".into()], "x").is_err());
        let g = |args: &[&str]| git(&root, args).unwrap();
        g(&["init", "-q"]);
        g(&["config", "user.email", "test@example.com"]);
        g(&["config", "user.name", "Test"]);
        std::fs::write(root.join("a.txt"), "team").unwrap();
        std::fs::write(root.join("mine.txt"), "the human's own work").unwrap();
        std::fs::create_dir_all(root.join(".consortium")).unwrap();
        std::fs::write(root.join(".consortium/x"), "app").unwrap();
        assert!(is_git_repo(&root));
        let id = commit_paths(&root, &["a.txt".into(), "../evil".into()], "Add a").unwrap();
        assert!(!id.is_empty());
        let files = g(&["show", "--name-only", "--format=", "HEAD"]);
        assert_eq!(files.trim(), "a.txt");
        let status = g(&["status", "--porcelain"]);
        assert!(status.contains("mine.txt") && !status.contains(".consortium"), "{status}");
        let log = git_log(&root, 5);
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].1, "Add a");
        // A subfolder of another repo isn't its own repo, and won't get one.
        std::fs::create_dir_all(root.join("sub")).unwrap();
        assert!(!is_git_repo(&root.join("sub")));
        assert!(git_init(&root.join("sub")).is_err());
        assert_eq!(changed_since_commit(&root), vec!["mine.txt".to_string()]);
        std::fs::write(root.join("a.txt"), "changed").unwrap();
        let mut changed = changed_since_commit(&root);
        changed.sort();
        assert_eq!(changed, vec!["a.txt".to_string(), "mine.txt".to_string()]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn compacts_streaming_files() {
        let raw = "Here's the change.\n\nFILE: index.html\n```html\n<p>a</p>\n<p>b</p>\n```\n\nEDIT: app.js\n````\n<<<<<<< SEARCH\nx\n=======\ny\n>>>>>>> REPLACE\n````\n\nFILE: style.css\n```css\nbody {}\n";
        assert_eq!(
            compact_stream(raw),
            "Here's the change.\n\n*✓ Wrote `index.html` (2 lines)*\n\n*✓ Edited `app.js`*\n\n*Writing `style.css`… 1 line so far*"
        );
        assert_eq!(compact_stream("Plan first.\n\nFILE: a.js"), "Plan first.\n\n*Writing `a.js`…*");
        assert_eq!(compact_stream("No files here."), "No files here.");
    }

    #[test]
    fn parses_play() {
        let reply = "Let me try it.\n\nPLAY:\n```js\nclick('#start');\nlog(text('#score'));\n```\nREAD: app.js";
        assert_eq!(
            parse_lookups(reply),
            vec![Lookup::Play("click('#start');\nlog(text('#score'));".into()), Lookup::Read("app.js".into())]
        );
        assert_eq!(strip_lookups(reply), "Let me try it.");
        assert_eq!(parse_lookups("ASK: Why is the deck shuffled from samples?"), vec![Lookup::Ask("Why is the deck shuffled from samples?".into())]);
        // A code block that isn't after PLAY: is just code.
        assert!(parse_lookups("```js\nclick('#a')\n```").is_empty());
    }

    #[test]
    fn play_pages() {
        let html = play_page("<html><head><title>x</title></head><body><p>hi</p></body></html>", Path::new("/p q"), "log('a</b>')");
        assert!(html.contains("<head><base href=\"file:///p%20q/\"><title>"), "{html}");
        assert!(html.contains("log('a<\\/b>')") && html.trim_end().ends_with("</body></html>"));
        let html = play_page("<body></body>", Path::new("/p"), "wait(5); await wait(6);");
        assert!(html.contains("await wait(5); await wait(6);"), "{html}");
        let report = format!(
            "<html><pre id=\"__consortium_play\">{}</pre></html>",
            "%7B%22log%22%3A%5B%22moves%201%22%5D%2C%22errors%22%3A%5B%5D%2C%22page%22%3A%22Moves%3A%201%20%E2%9C%93%22%7D"
        );
        let r = play_report(&report).unwrap();
        assert!(r.contains("moves 1") && r.contains("Page errors:\nnone") && r.contains("Moves: 1 ✓"), "{r}");
    }

    #[test]
    fn screenshot_command() {
        let args = screenshot_args(Path::new("/p/index.html"), Path::new("/p/.consortium/shots/a.png"), Path::new("/p/.consortium/browser"));
        assert!(args.contains(&"--headless=new".to_string()));
        assert!(args.contains(&"--screenshot=/p/.consortium/shots/a.png".to_string()));
        assert!(args.contains(&"--user-data-dir=/p/.consortium/browser".to_string()));
        assert_eq!(args.last().unwrap(), "file:///p/index.html");
        assert_eq!(file_url(Path::new("/a/Consortium Workspace/x#1.html")), "file:///a/Consortium%20Workspace/x%231.html");
    }

    #[test]
    fn advice_is_not_a_command() {
        assert!(parse_lookups("Run: open `index.html` in a browser.").is_empty());
        assert!(parse_lookups("Read: the docs first").is_empty());
        assert_eq!(parse_lookups("**RUN:** `node --test`"), vec![Lookup::Run("node --test".into())]);
    }

    #[test]
    fn strips_lookups() {
        let text = "I'll check the tests first.\n\nREAD: src/lib.rs\n- RUN: `cargo test`\n\n```\nREAD: kept in code\n```";
        assert_eq!(strip_lookups(text), "I'll check the tests first.\n\n\n```\nREAD: kept in code\n```");
        assert_eq!(strip_lookups("SEARCH: foo"), "");
    }

    #[tokio::test]
    async fn streams_output() {
        let mut chunks = Vec::new();
        let r = run_command_live(std::env::temp_dir(), "echo one; sleep 0.2; echo two >&2; sleep 0.2; echo three".into(), |c| chunks.push(c)).await;
        assert_eq!(r.code, Some(0));
        assert!(chunks.len() >= 3, "{chunks:?}");
        assert_eq!(r.output, "one\ntwo\nthree\n");
    }

    #[tokio::test]
    async fn timeout_or_stop_kills_children() {
        let marker = std::env::temp_dir().join(format!("consortium-orphan-{}", std::process::id()));
        let _ = std::fs::remove_file(&marker);
        let cmd = format!("(sleep 1; touch {}) & sleep 30", marker.display());
        let run = run_command(std::env::temp_dir(), cmd);
        // Dropping the future is what Stop does.
        let _ = tokio::time::timeout(std::time::Duration::from_millis(300), run).await;
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        assert!(!marker.exists(), "a child process outlived Stop");
    }

    #[tokio::test]
    async fn runs_commands() {
        let r = run_command(std::env::temp_dir(), "echo hi && exit 3".into()).await;
        assert_eq!(r.code, Some(3));
        assert!(r.output.contains("hi"));
        assert!(run_report("x", &r).contains("exit code 3"));
    }

    #[test]
    fn lookups() {
        let raw = "I need to see a few things.\n\nREAD: src/main.js\n- SEARCH: `spawnEnemy`\nLIST: assets\n```\nREAD: not/this\n```\nREAD: src/main.js";
        assert_eq!(
            parse_lookups(raw),
            vec![Lookup::Read("src/main.js".into()), Lookup::Search("spawnEnemy".into()), Lookup::List("assets".into())]
        );
        assert!(parse_lookups("nothing here").is_empty());
    }

    #[test]
    fn edits() {
        let file = "fn a() {\n    one();\n    two();\n}\n\nfn b() {\n    two();\n}\n";
        // Exact, and several pairs in order.
        let out = apply_edits(file, "<<<<<<< SEARCH\nfn a() {\n    one();\n=======\nfn a() {\n    uno();\n>>>>>>> REPLACE\n<<<<<<< SEARCH\nfn b() {\n=======\nfn b2() {\n>>>>>>> REPLACE").unwrap();
        assert_eq!(out, "fn a() {\n    uno();\n    two();\n}\n\nfn b2() {\n    two();\n}\n");
        // Whitespace-tolerant.
        let out = apply_edits(file, "<<<<<<< SEARCH\nfn b() {\n  two();\n=======\nfn b() {\n    three();\n>>>>>>> REPLACE").unwrap();
        assert!(out.ends_with("fn b() {\n    three();\n}\n"));
        // Ambiguous and missing.
        assert!(apply_edits(file, "<<<<<<< SEARCH\n    two();\n=======\nx\n>>>>>>> REPLACE").unwrap_err().contains("2 times"));
        assert!(apply_edits(file, "<<<<<<< SEARCH\nzzz\n=======\nx\n>>>>>>> REPLACE").is_err());
        assert!(apply_edits(file, "no markers").is_err());
    }

    #[test]
    fn parses_file_blocks() {
        let raw = "Here's the game.\n\n### FILE: src/main.js\n```js\nconsole.log(1);\n```\n\n**FILE: README.md**\n````markdown\n# Hi\n```sh\nrun\n```\n````\nNEXT: add sound\n\nFILE: cut.js\n```js\nlet x";
        let (prose, files, cut) = parse_files(raw);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0], FileBlock { path: "src/main.js".into(), contents: "console.log(1);\n".into(), edit: false });
        assert_eq!(files[1].path, "README.md");
        assert!(files[1].contents.contains("```sh"));
        assert_eq!(cut, vec!["cut.js".to_string()]);
        assert!(prose.starts_with("Here's the game."));
        assert!(prose.contains("NEXT: add sound"));
        assert!(!prose.contains("console.log"));
    }

    #[test]
    fn writes_only_inside_the_project() {
        let root = std::env::temp_dir().join(format!("consortium-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let block = |p: &str, c: &str| FileBlock { path: p.into(), contents: c.into(), edit: false };
        let (ok, bad) = write_files(
            &root,
            &[block("a/b.txt", "one"), block("../escape.txt", "x"), block("/etc/x", "x"), block(".git/config", "x")],
        );
        assert_eq!(ok, vec!["a/b.txt".to_string()]);
        assert_eq!(bad.len(), 3);
        assert!(!root.parent().unwrap().join("escape.txt").exists());
        // Replacing keeps a backup.
        let (ok, _) = write_files(&root, &[block("a/b.txt", "two")]);
        assert_eq!(ok.len(), 1);
        assert_eq!(std::fs::read_to_string(root.join("a/b.txt")).unwrap(), "two");
        let backed_up = std::fs::read_dir(root.join(".consortium/history"))
            .unwrap()
            .flatten()
            .any(|d| std::fs::read_to_string(d.path().join("a/b.txt")).is_ok_and(|t| t == "one"));
        assert!(backed_up, "the replaced version wasn't backed up");
        assert!(snapshot(&root).contains("FILE: a/b.txt"));
        // An edit changes part of the file; a failed one changes nothing.
        let edit = |p: &str, c: &str| FileBlock { path: p.into(), contents: c.into(), edit: true };
        std::fs::write(root.join("g.js"), "let a = 1;\nfunction f() {\n  return 1;\n}\n").unwrap();
        let (ok, bad) = write_files(&root, &[edit("g.js", "<<<<<<< SEARCH\n  return 1;\n=======\n  return 2;\n>>>>>>> REPLACE\n")]);
        assert_eq!((ok.len(), bad.len()), (1, 0));
        assert_eq!(std::fs::read_to_string(root.join("g.js")).unwrap(), "let a = 1;\nfunction f() {\n  return 2;\n}\n");
        let (ok, bad) = write_files(&root, &[edit("g.js", "<<<<<<< SEARCH\nnope\n=======\nx\n>>>>>>> REPLACE\n")]);
        assert_eq!((ok.len(), bad.len()), (0, 1));
        assert!(bad[0].contains("couldn't find"));
        // Lookups.
        assert!(run_lookup(&root, &Lookup::Read("g.js".into())).1.contains("return 2;"));
        assert!(run_lookup(&root, &Lookup::Read("../x".into())).1.contains("not a path"));
        assert!(run_lookup(&root, &Lookup::Search("RETURN 2".into())).1.contains("g.js:3:"));
        assert!(run_lookup(&root, &Lookup::List("a".into())).1.contains("a/b.txt"));
        // The project's own name, or its full path, means the project itself.
        let name = root.file_name().unwrap().to_string_lossy().to_string();
        for given in [name.clone(), format!("{name}/"), root.to_string_lossy().to_string(), "./".into()] {
            assert!(run_lookup(&root, &Lookup::List(given.clone())).1.contains("a/b.txt"), "{given}");
        }
        assert!(run_lookup(&root, &Lookup::Read(format!("{name}/a/b.txt"))).1.starts_with("READ a/b.txt:\n"));
        // A missing folder shows what is there instead of "nothing".
        assert!(run_lookup(&root, &Lookup::List("src".into())).1.contains("no folder `src/`") );
        // Undo: two steps, then roll back to before the first.
        std::fs::write(root.join("u.txt"), "original").unwrap();
        let (_, _, first) = write_files_tracked(&root, &[block("u.txt", "step one"), block("new.txt", "made")]);
        let (_, _, second) = write_files_tracked(&root, &[block("u.txt", "step two")]);
        assert_eq!(first.len(), 2);
        assert!(first.iter().any(|c| c.path == "new.txt" && c.backup.is_none()));
        let u = first.iter().find(|c| c.path == "u.txt").unwrap();
        assert_eq!((u.added, u.removed), (1, 1));
        let (rows, _) = change_diff(&root, u).unwrap();
        assert!(rows.contains(&crate::diff::Row::Added("step one".into())));
        let mut all: Vec<_> = second.into_iter().rev().collect();
        all.extend(first.into_iter().rev());
        assert!(undo_changes(&root, &all).is_empty());
        assert_eq!(std::fs::read_to_string(root.join("u.txt")).unwrap(), "original");
        assert!(!root.join("new.txt").exists());
        let kept = std::fs::read_dir(root.join(".consortium/history")).unwrap().flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with("-before-undo"));
        assert!(kept);
        let (_, bad) = write_files(&root, &[edit("missing.js", "<<<<<<< SEARCH\na\n=======\nb\n>>>>>>> REPLACE")]);
        assert!(bad[0].contains("doesn't exist"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
