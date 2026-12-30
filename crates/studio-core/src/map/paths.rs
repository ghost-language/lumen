//! How one file of a game says where another is.

/// The path of a file as another folder has to write it. Both are from the same folder, with `/`
/// between their parts.
pub fn path_from(folder: &str, to: &str) -> String {
    let parts = |path: &str| -> Vec<String> {
        path.split('/').filter(|it| !it.is_empty()).map(str::to_owned).collect()
    };
    let (from, to) = (parts(folder), parts(to));
    let same = from.iter().zip(&to).take_while(|(one, other)| one == other).count();
    // A file is never one of the folders that are the same.
    let same = same.min(to.len().saturating_sub(1));
    let up = std::iter::repeat_n("..", from.len() - same);
    up.chain(to[same..].iter().map(String::as_str)).collect::<Vec<_>>().join("/")
}

/// Where a file is that another folder has written down, or nothing if that is outside of it all.
pub fn path_in(folder: &str, path: &str) -> Option<String> {
    let mut all: Vec<&str> = folder.split('/').filter(|it| !it.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => _ = all.pop()?,
            _ => all.push(part),
        }
    }
    Some(all.join("/"))
}

/// What a path is from here if another folder has written it down, and that is `folder` from here.
pub fn path_beside(folder: &str, path: &str) -> String {
    let mut all: Vec<&str> = folder.split('/').filter(|it| !it.is_empty()).collect();
    for part in path.split('/') {
        match all.last() {
            Some(&last) if part == ".." && last != ".." => _ = all.pop(),
            _ => all.push(part),
        }
    }
    all.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_told_from_elsewhere() {
        let all = [
            ("", "a.png", "a.png"),
            ("../tiles", "../art/a.png", "../art/a.png"),
            ("..", "../a.png", "../../a.png"),
            ("tiles", "a.png", "tiles/a.png"),
        ];
        for (folder, path, here) in all {
            assert_eq!(path_beside(folder, path), here);
        }
    }

    #[test]
    fn says_where_a_file_is_and_finds_it_again() {
        let all = [
            ("resources", "resources/a.tiles", "a.tiles"),
            ("resources/maps", "resources/tiles/a.tiles", "../tiles/a.tiles"),
            ("", "a.tiles", "a.tiles"),
            ("maps/one", "a.tiles", "../../a.tiles"),
            ("", "maps/a.tiles", "maps/a.tiles"),
        ];
        for (folder, to, written) in all {
            assert_eq!(path_from(folder, to), written);
            assert_eq!(path_in(folder, written).as_deref(), Some(to));
        }
        assert_eq!(path_in("maps", "../../secret"), None);
        assert_eq!(path_in("maps", "./a//b.tiles").as_deref(), Some("maps/a/b.tiles"));
    }
}
