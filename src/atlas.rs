//! Puts many small pictures into one texture, so that drawing one after another
//! doesn't have to change what the GPU reads from.

/// Which parts of a square are taken. Pictures stand on shelves, one next to
/// another.
#[derive(Debug)]
pub struct Shelves {
    side: u32,
    shelves: Vec<Shelf>,
}

#[derive(Debug)]
struct Shelf {
    top: u32,
    height: u32,
    used: u32,
}

/// The empty pixels between two pictures.
const GAP: u32 = 1;

impl Shelves {
    /// An empty square.
    pub fn new(side: u32) -> Shelves {
        Shelves { side, shelves: Vec::new() }
    }

    /// Finds room for a picture, unless there is none.
    pub fn place(&mut self, width: u32, height: u32) -> Option<[u32; 2]> {
        let (width, height) = (width + GAP, height + GAP);
        if width > self.side || height > self.side {
            return None;
        }
        // The shelf that wastes the least, unless that is most of it.
        let fits = |shelf: &&mut Shelf| {
            height <= shelf.height && shelf.height <= height * 2 && width <= self.side - shelf.used
        };
        if let Some(shelf) = self.shelves.iter_mut().filter(fits).min_by_key(|shelf| shelf.height) {
            let at = [shelf.used, shelf.top];
            shelf.used += width;
            return Some(at);
        }
        let top = self.shelves.last().map_or(0, |shelf| shelf.top + shelf.height);
        if height > self.side - top {
            return None;
        }
        self.shelves.push(Shelf { top, height, used: width });
        Some([0, top])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_never_touch() {
        let mut shelves = Shelves::new(128);
        let mut placed: Vec<[u32; 4]> = Vec::new();
        for index in 0..200u32 {
            let (width, height) = (3 + index * 7 % 20, 2 + index * 5 % 17);
            let Some([x, y]) = shelves.place(width, height) else {
                continue;
            };
            assert!(x + width <= 128 && y + height <= 128);
            for [left, top, right, bottom] in &placed {
                assert!(x > *right || *left > x + width || y > *bottom || *top > y + height);
            }
            placed.push([x, y, x + width, y + height]);
        }
        assert!(placed.len() > 40, "{} fit", placed.len());
        assert_eq!(shelves.place(128, 1), None);
    }
}
