//! What is in the way, and how far something gets before it.
//!
//! None of it knows of maps: it has boxes that move, and shapes that hold them.

/// How far things may be into each other and still only touch, in pixels.
const TOUCH: f64 = 1e-6;
/// The same for the area they share, where one is slanted.
const TOUCH_AREA: f64 = 1e-6;
/// How steep something may be to be walked up: so many pixels for each to the side.
const STEEP: f64 = 2.0;
/// How far below its feet somebody looks for the ground.
const NEAR: f64 = 0.05;
/// The most steps of a single move.
const MOST_STEPS: f64 = 20_000.0;

/// Something that is in the way.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    points: Vec<[f64; 2]>,
    /// Its left, top, right and bottom.
    around: [f64; 4],
    is_box: bool,
    /// Whether it only holds what comes from above.
    is_platform: bool,
}

/// Something that moves: its corner and its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    pub at: [f64; 2],
    pub size: [f64; 2],
}

/// Where something got to, and on which sides it was stopped.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moved {
    pub at: [f64; 2],
    pub left: bool,
    pub right: bool,
    pub above: bool,
    pub below: bool,
}

impl Shape {
    pub fn new(points: Vec<[f64; 2]>, is_platform: bool) -> Shape {
        let side = |side: usize| points.iter().map(move |it| it[side]);
        let least = |at| side(at).fold(f64::INFINITY, f64::min);
        let most = |at| side(at).fold(f64::NEG_INFINITY, f64::max);
        let around = [least(0), least(1), most(0), most(1)];
        let [left, top, right, bottom] = around;
        let is_corner =
            |it: &[f64; 2]| (it[0] == left || it[0] == right) && (it[1] == top || it[1] == bottom);
        let is_box = points.len() == 4 && points.iter().all(is_corner);
        Shape { points, around, is_box, is_platform }
    }

    pub fn block([left, top, right, bottom]: [f64; 4], is_platform: bool) -> Shape {
        let points = vec![[left, top], [right, top], [right, bottom], [left, bottom]];
        Shape::new(points, is_platform)
    }

    /// Whether a box is in it. One that only touches it isn't.
    fn has(&self, it: Mover) -> bool {
        // A point is a very small box, to the right of it and below.
        let size = it.size.map(|it| it.max(0.01));
        let (from, to) = (it.at, [it.at[0] + size[0], it.at[1] + size[1]]);
        let [left, top, right, bottom] = self.around;
        let is_beside = to[0] <= left + TOUCH
            || from[0] >= right - TOUCH
            || to[1] <= top + TOUCH
            || from[1] >= bottom - TOUCH;
        if is_beside || self.is_box {
            return !is_beside;
        }
        // What is left of the shape inside of the box, side by side.
        let mut points: Vec<[f64; 2]> =
            self.points.iter().map(|it| [it[0] - from[0], it[1] - from[1]]).collect();
        for (side, edge, sign) in
            [(0, 0.0, 1.0), (1, 0.0, 1.0), (0, size[0], -1.0), (1, size[1], -1.0)]
        {
            let inside = |it: &[f64; 2]| (it[side] - edge) * sign;
            let mut kept = Vec::with_capacity(points.len() + 2);
            for (at, to) in points.iter().enumerate() {
                let from = &points[(at + points.len() - 1) % points.len()];
                let (one, other) = (inside(from), inside(to));
                if (one > 0.0) != (other > 0.0) {
                    let part = one / (one - other);
                    kept.push([0, 1].map(|it| from[it] + (to[it] - from[it]) * part));
                }
                if other > 0.0 {
                    kept.push(*to);
                }
            }
            points = kept;
        }
        let next = points.iter().cycle().skip(1);
        let twice: f64 = points.iter().zip(next).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
        twice.abs() / 2.0 > TOUCH_AREA
    }

    /// Whether a box that goes straight somewhere gets into it on the way, or is in it already.
    pub fn is_hit(&self, it: Mover, by: [f64; 2]) -> bool {
        if !is_crossed(self.around, it, by) {
            return false;
        }
        let steps = if self.is_box { 0.0 } else { by[0].abs().max(by[1].abs()).ceil() };
        self.is_box
            || (0..=steps as u32).any(|step| {
                let part = f64::from(step) / steps.max(1.0);
                self.has(it.by(by[0] * part, by[1] * part))
            })
    }

    /// Whether something that is there is in it. One that only touches it isn't.
    pub fn holds(&self, it: Mover) -> bool {
        self.has(it)
    }

    /// Its left, top, right and bottom, if it has no other corners.
    pub fn as_box(&self) -> Option<[f64; 4]> {
        self.is_box.then_some(self.around)
    }

    pub fn is_platform(&self) -> bool {
        self.is_platform
    }
}

/// Whether a box that goes straight somewhere is over a part of an area on the way. One that only
/// touches it isn't.
pub fn is_crossed([left, top, right, bottom]: [f64; 4], it: Mover, by: [f64; 2]) -> bool {
    // The same as a point that goes through an area that is larger by the box.
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for (side, [low, high]) in [[left, right], [top, bottom]].into_iter().enumerate() {
        let (low, high) = (low - it.size[side].max(0.01) + TOUCH, high - TOUCH);
        if by[side] == 0.0 {
            if it.at[side] <= low || it.at[side] >= high {
                return false;
            }
            continue;
        }
        let (one, other) = ((low - it.at[side]) / by[side], (high - it.at[side]) / by[side]);
        (from, to) = (from.max(one.min(other)), to.min(one.max(other)));
    }
    from < to
}

/// Whether something is in the way of a box. What only holds from above isn't.
pub fn is_blocked(shapes: &[Shape], it: Mover) -> bool {
    shapes.iter().any(|shape| !shape.is_platform && shape.has(it))
}

impl Mover {
    fn by(self, x: f64, y: f64) -> Mover {
        Mover { at: [self.at[0] + x, self.at[1] + y], ..self }
    }
}

/// Moves a box as far as it gets: to the side and then up or down, a pixel at a time, along what
/// is slanted. What it is in already doesn't hold it.
pub fn go(shapes: &[Shape], from: Mover, by: [f64; 2]) -> Moved {
    let shapes: Vec<&Shape> = shapes.iter().filter(|it| !it.has(from)).collect();
    let steps = by[0].abs().max(by[1].abs()).ceil().clamp(1.0, MOST_STEPS);
    let [across, down] = by.map(|it| it / steps);
    let mut now = from;
    let mut moved = Moved::default();
    let hits = |it: Mover| shapes.iter().any(|shape| !shape.is_platform && shape.has(it));
    if shapes.is_empty() {
        moved.at = from.by(by[0], by[1]).at;
        return moved;
    }
    let mut is_along = false;
    for _ in 0..steps as u32 {
        if across != 0.0 && !moved.left && !moved.right {
            let stands_on = |is: fn(&Shape) -> bool| {
                let below = now.by(0.0, NEAR);
                shapes.iter().any(|it| is(it) && !it.has(now) && it.has(below))
            };
            let is_on_slope = stands_on(|it| !it.is_box);
            let is_on_platform = stands_on(|it| it.is_platform);
            let next = now.by(across, 0.0);
            // Somebody on a platform that is slanted goes on along it.
            let here = now;
            let blocks = |it: Mover| {
                let is_there = |shape: &&&Shape| {
                    !shape.is_platform || is_on_platform && !shape.is_box && !shape.has(here)
                };
                shapes.iter().filter(is_there).any(|shape| shape.has(it))
            };
            let room = across.abs() * STEEP;
            if !blocks(next) {
                now = next;
                // It stays on a slope that it goes down.
                if is_on_slope && down > 0.0 && blocks(now.by(0.0, room)) {
                    now = now.by(0.0, reach(room, |it| !blocks(now.by(0.0, it))));
                    is_along = true;
                }
            } else {
                let is_slanted = is_on_slope || shapes.iter().any(|it| !it.is_box && it.has(next));
                let ways = [-room, room].into_iter().filter(|_| is_slanted);
                let way = ways.into_iter().find(|way| !blocks(next.by(0.0, *way)));
                if let Some(way) = way {
                    // As little as is enough, which is all of it but what can be gone back.
                    let back = reach(-way, |it| !blocks(next.by(0.0, way + it)));
                    now = next.by(0.0, way + back);
                    is_along = true;
                } else {
                    let far = reach(across, |it| !hits(now.by(it, 0.0)));
                    let edge = if across > 0.0 { now.size[0] } else { 0.0 };
                    now.at[0] = even(now.at[0] + far, edge, |at| {
                        !hits(Mover { at: [at, now.at[1]], ..now })
                    });
                    (moved.left, moved.right) = (across < 0.0, across > 0.0);
                }
            }
        }
        if down != 0.0 && !moved.above && !moved.below {
            let here = now;
            let blocks = |it: Mover| {
                let is_there =
                    |shape: &&&Shape| !shape.is_platform || down > 0.0 && !shape.has(here);
                shapes.iter().filter(is_there).any(|shape| shape.has(it))
            };
            if !blocks(now.by(0.0, down)) {
                now = now.by(0.0, down);
            } else {
                let far = reach(down, |it| !blocks(now.by(0.0, it)));
                let edge = if down > 0.0 { now.size[1] } else { 0.0 };
                let to =
                    even(now.at[1] + far, edge, |at| !blocks(Mover { at: [now.at[0], at], ..now }));
                now.at[1] = to;
                (moved.above, moved.below) = (down < 0.0, down > 0.0);
            }
        }
    }
    moved.at = now.at;
    // Many small steps are not quite the same as a single one.
    if !moved.left && !moved.right {
        moved.at[0] = from.at[0] + by[0];
    }
    if !moved.above && !moved.below && !is_along {
        moved.at[1] = from.at[1] + by[1];
    }
    moved
}

/// How much of a way is free, of which the start is and the end isn't.
fn reach(way: f64, is_free: impl Fn(f64) -> bool) -> f64 {
    let (mut free, mut held) = (0.0, way);
    for _ in 0..24 {
        let middle = (free + held) / 2.0;
        if is_free(middle) { free = middle } else { held = middle }
    }
    free
}

/// Puts an edge right beside what it nearly touches, so that a wall at 32 is touched at 32.
fn even(at: f64, edge: f64, is_free: impl Fn(f64) -> bool) -> f64 {
    let to = ((at + edge) * 1024.0).round() / 1024.0 - edge;
    if (to - at).abs() < 1e-4 && is_free(to) { to } else { at }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(left: f64, top: f64, right: f64, bottom: f64) -> Shape {
        Shape::block([left, top, right, bottom], false)
    }

    /// It goes up to the right, from the bottom of a tile to its top.
    fn slope(x: f64, y: f64) -> Shape {
        Shape::new(vec![[x, y + 16.0], [x + 16.0, y], [x + 16.0, y + 16.0]], false)
    }

    fn mover(x: f64, y: f64) -> Mover {
        Mover { at: [x, y], size: [10.0, 12.0] }
    }

    fn sides(it: Moved) -> [bool; 4] {
        [it.left, it.right, it.above, it.below]
    }

    #[test]
    fn a_wall_is_touched_and_not_gone_into() {
        let wall = [block(32.0, 0.0, 48.0, 64.0)];
        for by in [3.0, 10.3, 500.0] {
            let it = go(&wall, mover(20.0, 5.0), [by, 0.0]);
            assert_eq!((it.at, sides(it)), ([22.0, 5.0], [false, true, false, false]), "{by}");
            assert!(!is_blocked(&wall, mover(it.at[0], it.at[1])));
        }
        // It goes along what it touches, and slides along the wall that it is pushed at.
        let it = go(&wall, mover(22.0, 5.0), [4.0, 7.5]);
        assert_eq!((it.at, it.right), ([22.0, 12.5], true));
        let it = go(&wall, mover(60.0, 5.0), [-40.0, 0.0]);
        assert_eq!((it.at, it.left), ([48.0, 5.0], true));
        let odd = Mover { at: [0.1, 0.0], size: [12.3, 4.0] };
        let it = go(&wall, odd, [30.0, 0.0]);
        assert!((it.at[0] - 19.7).abs() < 1e-9, "{it:?}");
        assert_eq!(go(&[], mover(0.0, 0.0), [900.0, -3.0]).at, [900.0, -3.0]);
        assert_eq!(go(&wall, mover(1.0, 2.0), [0.0, 0.0]).at, [1.0, 2.0]);
    }

    #[test]
    fn a_box_that_goes_straight_hits_what_is_on_its_way() {
        let wall = block(32.0, 0.0, 48.0, 64.0);
        let from = mover(10.0, 70.0);
        // It is 10 wide and 12 high: it goes by below it, touches its corner, and cuts it.
        assert!(!wall.is_hit(from, [60.0, 0.0]) && !wall.is_hit(from, [60.0, -6.0]));
        assert!(wall.is_hit(from, [60.0, -10.0]) && !wall.is_hit(from, [12.0, -60.0]));
        assert!(!wall.is_hit(from, [-60.0, -60.0]) && !wall.is_hit(from, [0.0, 0.0]));
        assert!(wall.is_hit(mover(40.0, 40.0), [0.0, 0.0]));
        // The upper left half of a slope is free.
        let slope = slope(16.0, 16.0);
        let point = |x, y| Mover { at: [x, y], size: [0.0; 2] };
        assert!(!slope.is_hit(point(17.0, 28.0), [11.0, -11.0]));
        assert!(slope.is_hit(point(17.0, 28.0), [12.0, 0.0]));
    }

    #[test]
    fn it_lands_and_stops_at_a_ceiling() {
        let room = [block(0.0, 100.0, 90.0, 116.0), block(0.0, 0.0, 90.0, 16.0)];
        let it = go(&room, mover(20.0, 80.0), [2.0, 30.0]);
        assert_eq!((it.at, sides(it)), ([22.0, 88.0], [false, false, false, true]));
        let it = go(&room, mover(20.0, 20.0), [0.0, -9.0]);
        assert_eq!((it.at, sides(it)), ([20.0, 16.0], [false, false, true, false]));
    }

    #[test]
    fn a_platform_only_holds_what_comes_from_above() {
        let platform = [Shape::block([0.0, 50.0, 90.0, 54.0], true)];
        assert!(!is_blocked(&platform, mover(10.0, 45.0)));
        let it = go(&platform, mover(10.0, 30.0), [0.0, 20.0]);
        assert_eq!((it.at[1], it.below), (38.0, true));
        let it = go(&platform, mover(10.0, 60.0), [0.0, -30.0]);
        assert_eq!((it.at[1], it.above), (30.0, false));
        assert_eq!(go(&platform, mover(-20.0, 45.0), [40.0, 0.0]).at, [20.0, 45.0]);
        // Somebody a little inside of it falls through, which is how one goes down.
        assert_eq!(go(&platform, mover(10.0, 39.0), [0.0, 9.0]).at[1], 48.0);
    }

    #[test]
    fn a_slope_is_walked_up_and_down() {
        let hill = [
            block(0.0, 32.0, 64.0, 48.0),
            slope(16.0, 16.0),
            block(32.0, 16.0, 64.0, 32.0),
            block(60.0, 0.0, 64.0, 16.0),
        ];
        let mut at = mover(0.0, 20.0);
        for _ in 0..40 {
            let it = go(&hill, at, [1.5, 1.0]);
            assert!(it.below, "it stays on the ground: {it:?}");
            at.at = it.at;
        }
        // It is on top, at the wall.
        assert!((at.at[0] - 50.0).abs() < 0.01 && (at.at[1] - 4.0).abs() < 0.01, "{at:?}");
        for _ in 0..33 {
            let it = go(&hill, at, [-1.5, 1.0]);
            assert!(it.below, "it doesn't jump off: {it:?}");
            at.at = it.at;
        }
        assert!((at.at[1] - 20.0).abs() < 0.01, "{at:?}");
        // A point is in the lower half of it and not in the upper.
        let point = |x, y| is_blocked(&hill[1..2], Mover { at: [x, y], size: [0.0, 0.0] });
        assert!(point(28.0, 28.0) && !point(18.0, 18.0));
    }

    #[test]
    fn what_it_is_in_already_lets_it_out() {
        let walls = [block(0.0, 0.0, 16.0, 16.0), block(16.0, 0.0, 32.0, 16.0)];
        let it = go(&walls, mover(3.0, 2.0), [8.0, 0.0]);
        assert_eq!((it.at[0], it.right), (6.0, true));
        assert_eq!(go(&walls, mover(3.0, 2.0), [0.0, 40.0]).at, [3.0, 42.0]);
    }
}
