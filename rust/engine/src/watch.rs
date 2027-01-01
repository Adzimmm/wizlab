//! A folder that is looked at now and then. Pictures that arrive are handed over once they are whole.

use crate::files::is_image;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

type Look = (u64, Option<SystemTime>);

pub struct Watch {
    pub folder: PathBuf,
    /// what was there already, or has been handed over
    known: HashMap<PathBuf, Look>,
    /// still growing, perhaps
    fresh: HashMap<PathBuf, Look>,
}

impl Watch {
    /// What is in the folder now is left alone.
    pub fn new(folder: &Path) -> Watch {
        Watch { folder: folder.into(), known: list(folder).unwrap_or_default(), fresh: HashMap::new() }
    }
    /// The pictures that arrived and did not change since the last look.
    pub fn look(&mut self) -> Vec<PathBuf> {
        // a disk that is unplugged for a while must not make everything on it new
        let Some(now) = list(&self.folder) else { return vec![] };
        self.known.retain(|p, _| now.contains_key(p));
        let mut out = vec![];
        let fresh = std::mem::take(&mut self.fresh);
        for (p, l) in now {
            if self.known.contains_key(&p) {
                continue;
            }
            if l.0 > 0 && fresh.get(&p) == Some(&l) {
                self.known.insert(p.clone(), l);
                out.push(p);
            } else {
                self.fresh.insert(p, l);
            }
        }
        out.sort();
        out
    }
}

/// Results go somewhere else than the watched folder, or they would be taken for new pictures.
pub fn outside(folder: &Path, out: &Path) -> PathBuf {
    let same = match (folder.canonicalize(), out.canonicalize()) { (Ok(a), Ok(b)) => a == b, _ => folder == out };
    if same { out.join("WizLab") } else { out.into() }
}

fn list(folder: &Path) -> Option<HashMap<PathBuf, Look>> {
    let d = std::fs::read_dir(folder).ok()?;
    Some(
        d.flatten()
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.') && is_image(&e.path()))
            .filter_map(|e| e.metadata().ok().filter(|m| m.is_file()).map(|m| (e.path(), (m.len(), m.modified().ok()))))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::write;

    #[test]
    fn only_new_and_whole_pictures() {
        let d = tempfile::tempdir().unwrap();
        let p = |n: &str| d.path().join(n);
        write(p("old.png"), "1").unwrap();
        let mut w = Watch::new(d.path());
        assert!(w.look().is_empty());
        write(p("new.png"), "1").unwrap();
        write(p("note.txt"), "1").unwrap();
        write(p(".hidden.png"), "1").unwrap();
        assert!(w.look().is_empty());
        write(p("new.png"), "123").unwrap(); // still being copied
        assert!(w.look().is_empty());
        assert_eq!(w.look(), [p("new.png")]);
        assert!(w.look().is_empty());
        // taken away and put back: new again
        std::fs::remove_file(p("new.png")).unwrap();
        w.look();
        write(p("new.png"), "9").unwrap();
        w.look();
        assert_eq!(w.look(), [p("new.png")]);
        assert_eq!(outside(d.path(), d.path()), p("WizLab"));
        assert_eq!(outside(d.path(), Path::new("/x")), Path::new("/x"));
    }
}
