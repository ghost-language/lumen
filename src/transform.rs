//! Where a point goes when what it is part of is moved, turned and stretched.

/// A matrix that maps `x` to `a·x + c·y + tx`, and `y` to `b·x + d·y + ty`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}

impl Transform {
    /// Leaves everything where it is.
    pub const IDENTITY: Transform = Transform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };

    /// Does another transform first, and then this one.
    pub fn after(self, first: Transform) -> Transform {
        Transform {
            a: self.a * first.a + self.c * first.b,
            b: self.b * first.a + self.d * first.b,
            c: self.a * first.c + self.c * first.d,
            d: self.b * first.c + self.d * first.d,
            tx: self.a * first.tx + self.c * first.ty + self.tx,
            ty: self.b * first.tx + self.d * first.ty + self.ty,
        }
    }

    /// Moves what is drawn in it.
    pub fn translate(self, x: f64, y: f64) -> Transform {
        self.after(Transform { tx: x, ty: y, ..Transform::IDENTITY })
    }

    /// Stretches what is drawn in it.
    pub fn scale(self, x: f64, y: f64) -> Transform {
        self.after(Transform { a: x, d: y, ..Transform::IDENTITY })
    }

    /// Turns what is drawn in it, clockwise, since `y` goes down.
    pub fn rotate(self, radians: f64) -> Transform {
        if radians == 0.0 {
            return self;
        }
        let (sin, cos) = radians.sin_cos();
        self.after(Transform { a: cos, b: sin, c: -sin, d: cos, ..Transform::IDENTITY })
    }

    /// Slants what is drawn in it.
    pub fn shear(self, x: f64, y: f64) -> Transform {
        self.after(Transform { b: y, c: x, ..Transform::IDENTITY })
    }

    /// Where a point goes.
    pub fn apply(self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.c * y + self.tx, self.b * x + self.d * y + self.ty)
    }

    /// What undoes it, unless it flattens everything.
    pub fn inverse(self) -> Option<Transform> {
        let size = self.a * self.d - self.b * self.c;
        (size != 0.0).then(|| Transform {
            a: self.d / size,
            b: -self.b / size,
            c: -self.c / size,
            d: self.a / size,
            tx: (self.c * self.ty - self.d * self.tx) / size,
            ty: (self.b * self.tx - self.a * self.ty) / size,
        })
    }

    /// About how much larger it makes things.
    pub fn size(self) -> f64 {
        (self.a.hypot(self.b) + self.c.hypot(self.d)) / 2.0
    }

    /// The box around where a rectangle goes, as left, top, right and bottom.
    pub fn bounds(self, x: f64, y: f64, width: f64, height: f64) -> [f64; 4] {
        let corners = [(x, y), (x + width, y), (x + width, y + height), (x, y + height)];
        let mut bounds = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for (x, y) in corners {
            let (x, y) = self.apply(x, y);
            bounds = [bounds[0].min(x), bounds[1].min(y), bounds[2].max(x), bounds[3].max(y)];
        }
        bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undoes_itself() {
        let there =
            Transform::IDENTITY.translate(40.0, -3.0).rotate(0.7).scale(2.0, 3.0).shear(0.2, 0.0);
        let back = there.inverse().unwrap();
        let (x, y) = there.apply(5.0, 9.0);
        let (x, y) = back.apply(x, y);
        assert!((x - 5.0).abs() < 1e-9 && (y - 9.0).abs() < 1e-9);
        assert_eq!(Transform::IDENTITY.scale(0.0, 1.0).inverse(), None);
    }

    #[test]
    fn the_last_step_is_done_first() {
        assert_eq!(
            Transform::IDENTITY.translate(10.0, 0.0).scale(2.0, 2.0).apply(3.0, 1.0),
            (16.0, 2.0)
        );
        assert_eq!(
            Transform::IDENTITY.scale(2.0, 2.0).translate(10.0, 0.0).apply(3.0, 1.0),
            (26.0, 2.0)
        );
    }
}
