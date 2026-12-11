//! Code mode projects: the folder a chat works in.

use std::path::Path;

const SKIP_DIRS: &[&str] = &["node_modules", "target", "dist", "build", "__pycache__", "venv", ".venv"];
const MAX_FILES: usize = 500;
const MAX_DEPTH: usize = 8;

/// Every file in the project, as sorted relative paths ("src/main.js").
/// Hidden files and build/dependency folders are skipped.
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
