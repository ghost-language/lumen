//! The files of a game as they are in its folders.

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::{File, Project};

/// A row of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// A folder.
    Folder {
        /// Where it is in the project's folder.
        path: String,
        /// How many folders it is in.
        depth: usize,
        /// Whether what is in it is shown.
        is_open: bool,
    },
    /// A file.
    File {
        /// Which one.
        file: File,
        /// How many folders it is in.
        depth: usize,
    },
}

/// The folders that something is in, the outermost first.
pub fn folders_of(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').map(|(at, _)| &path[..at])
}

impl Project {
    /// The rows of the tree, given which folders are open. In each folder there are its folders
    /// and then its files, by name.
    pub fn tree(&self, open: &HashSet<String>) -> Vec<Row> {
        // Folders end with `/` here, which tells them from files.
        let mut all: Vec<(String, Option<&File>)> =
            self.folders.iter().map(|folder| (format!("{folder}/"), None)).collect();
        all.extend(self.files.iter().map(|file| (file.path.clone(), Some(file))));
        all.retain(|(path, _)| {
            folders_of(path.trim_end_matches('/')).all(|folder| open.contains(folder))
        });
        all.sort_by(|one, other| in_order(&one.0, &other.0));
        let rows = all.into_iter().map(|(path, file)| match file {
            Some(file) => Row::File { file: file.clone(), depth: folders_of(&path).count() },
            None => {
                let path = path.trim_end_matches('/').to_owned();
                let (depth, is_open) = (folders_of(&path).count(), open.contains(&path));
                Row::Folder { path, depth, is_open }
            }
        });
        rows.collect()
    }
}

/// Which of two paths comes first.
fn in_order(one: &str, other: &str) -> Ordering {
    let (mut ones, mut others) = (one.split_inclusive('/'), other.split_inclusive('/'));
    loop {
        match (ones.next(), others.next()) {
            (Some(a), Some(b)) if a == b => {}
            (Some(a), Some(b)) => {
                let key = |name: &str| (!name.ends_with('/'), name.to_lowercase());
                return key(a).cmp(&key(b)).then_with(|| a.cmp(b));
            }
            // A folder comes before what is in it.
            (a, b) => return a.is_some().cmp(&b.is_some()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::Kind;

    fn project(files: &[&str], folders: &[&str]) -> Project {
        let file = |path: &&str| File {
            path: path.to_string(),
            kind: Kind::of(path),
            size: 0,
            changed: None,
        };
        Project {
            folder: PathBuf::new(),
            name: String::new(),
            files: files.iter().map(file).collect(),
            folders: folders.iter().map(|folder| folder.to_string()).collect(),
            has_library: false,
        }
    }

    /// The tree as it would be written, with a `-` before a folder that is open.
    fn drawn(project: &Project, open: &[&str]) -> Vec<String> {
        let open = open.iter().map(|folder| folder.to_string()).collect();
        let draw = |row| match row {
            Row::Folder { path, depth, is_open } => {
                format!("{}{}{path}", "  ".repeat(depth), if is_open { "-" } else { "+" })
            }
            Row::File { file, depth } => format!("{}{}", "  ".repeat(depth), file.name()),
        };
        project.tree(&open).into_iter().map(draw).collect()
    }

    #[test]
    fn has_folders_first_and_only_what_is_in_open_ones() {
        let files =
            ["main.gs", "Battle.gs", "art/hero.png", "art/tiles/a.png", "art-old.txt", "README.md"];
        let project = project(&files, &["art", "art/tiles", "maps"]);
        let closed = ["+art", "+maps", "art-old.txt", "Battle.gs", "main.gs", "README.md"];
        assert_eq!(drawn(&project, &[]), closed);
        // One that is open in one that isn't is not seen.
        assert_eq!(drawn(&project, &["art/tiles"]), closed);
        let open = ["-art", "  +art/tiles", "  hero.png", "+maps", "art-old.txt"];
        assert_eq!(drawn(&project, &["art"])[..5], open);
        let both = ["-art", "  -art/tiles", "    a.png", "  hero.png", "+maps"];
        assert_eq!(drawn(&project, &["art", "art/tiles"])[..5], both);
    }

    #[test]
    fn knows_the_folders_something_is_in() {
        assert_eq!(folders_of("a/b/c.png").collect::<Vec<_>>(), ["a", "a/b"]);
        assert_eq!(folders_of("main.gs").count(), 0);
    }
}
