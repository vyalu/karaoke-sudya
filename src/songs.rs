//! «Мои песни»: karaoke from the user's own files, without YouTube.
//! The files live in the «Песни» folder next to the program; a song plays in the same
//! built-in player as a clip from YouTube (with sound — the judge hears it through the
//! system, like any music).

use std::path::{Path, PathBuf};

/// What can be sung from a file. MKV is turned into MP4 when added (the player can't open it).
pub const EXT: [&str; 10] = ["mp4", "m4v", "mov", "webm", "mkv", "mp3", "m4a", "wav", "ogg", "flac"];
const AUDIO: [&str; 5] = ["mp3", "m4a", "wav", "ogg", "flac"];

fn ext(p: &Path) -> String { p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase() }
pub fn is_song(p: &Path) -> bool { EXT.contains(&ext(p).as_str()) }
pub fn is_audio(p: &Path) -> bool { AUDIO.contains(&ext(p).as_str()) }
fn needs_remux(p: &Path) -> bool { ext(p) == "mkv" }

/// The songs in `dir`, by name.
pub fn list(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_file() && is_song(p) && !needs_remux(p)).collect()).unwrap_or_default();
    v.sort_by_key(|p| title(p).to_lowercase());
    v
}

/// «Кино — Группа крови» from «Кино_—_Группа_крови.mp4».
pub fn title(p: &Path) -> String { p.file_stem().map(|s| s.to_string_lossy().replace('_', " ").trim().to_string()).unwrap_or_default() }

/// The address for the player; `#sing` tells the page to play with sound and report progress.
pub fn url(p: &Path) -> String { format!("{}#sing", crate::dub::file_url(p)) }

/// A free name in `dir` for `name` (adds « (2)», « (3)»…).
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() { return p; }
    let (stem, ext) = match name.rsplit_once('.') { Some((s, e)) => (s.to_string(), format!(".{e}")), None => (name.to_string(), String::new()) };
    (2..).map(|i| dir.join(format!("{stem} ({i}){ext}"))).find(|p| !p.exists()).unwrap()
}

/// Copy the files into `dir` (MKV becomes MP4). Returns the added songs and what failed.
pub fn add(dir: &Path, paths: &[PathBuf]) -> (Vec<PathBuf>, Vec<String>) {
    let (mut added, mut bad) = (vec![], vec![]);
    for p in paths {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if !p.is_file() || !is_song(p) { bad.push(format!("{name} — не песня (подходят mp4, mkv, webm, mp3, m4a, wav, ogg, flac)")); continue; }
        // already in the folder
        if p.parent().map(|d| same_dir(d, dir)).unwrap_or(false) && !needs_remux(p) { added.push(p.clone()); continue; }
        if needs_remux(p) {
            let dst = free_name(dir, &format!("{}.mp4", p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()));
            match crate::ff::to_mp4(p, &dst) {
                Ok(()) => added.push(dst),
                Err(e) => { let _ = std::fs::remove_file(&dst); bad.push(format!("{name} — {e}")); }
            }
        } else {
            let dst = free_name(dir, &name);
            match std::fs::copy(p, &dst) {
                Ok(_) => added.push(dst),
                Err(e) => { let _ = std::fs::remove_file(&dst); bad.push(format!("{name} — {e}")); }
            }
        }
    }
    (added, bad)
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) { (Ok(a), Ok(b)) => a == b, _ => a == b }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songs_folder() {
        let root = std::env::temp_dir().join(format!("kj_songs_{}", std::process::id()));
        let (src, dir) = (root.join("src"), root.join("Песни"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["Кино_—_Группа_крови.mp4", "abba - sos.mp3", "заметки.txt"] { std::fs::write(src.join(n), b"x").unwrap(); }
        let files: Vec<PathBuf> = ["Кино_—_Группа_крови.mp4", "abba - sos.mp3", "заметки.txt"].iter().map(|n| src.join(n)).collect();
        let (ok, bad) = add(&dir, &files);
        assert_eq!(ok.len(), 2);
        assert_eq!(bad.len(), 1, "{bad:?}");
        // the same file again gets its own name; a file already in the folder is not copied
        let (again, _) = add(&dir, &files[..1]);
        assert!(again[0].ends_with("Кино_—_Группа_крови (2).mp4"), "{again:?}");
        let (inside, _) = add(&dir, &[dir.join("abba - sos.mp3")]);
        assert_eq!(inside, vec![dir.join("abba - sos.mp3")]);
        let l = list(&dir);
        assert_eq!(l.len(), 3);
        assert_eq!(title(&l[0]), "abba - sos");
        assert_eq!(title(&l[1]), "Кино — Группа крови");
        assert!(is_audio(&l[0]) && !is_audio(&l[1]));
        assert!(url(&l[1]).starts_with("file:///") && url(&l[1]).ends_with(".mp4#sing"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
