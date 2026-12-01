use serde::{Deserialize, Serialize};

/// A widget's position and size in cells of the page's `columns` x `rows` grid; the origin is the top-left cell.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct GridRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl GridRect {
    /// Why the rectangle does not fit a `columns` x `rows` grid, if it does not.
    pub fn problem_within(&self, columns: u32, rows: u32) -> Option<String> {
        if self.w == 0 || self.h == 0 {
            return Some("w and h must be at least 1".into());
        }
        let fits = self.x.checked_add(self.w).is_some_and(|right| right <= columns)
            && self.y.checked_add(self.h).is_some_and(|bottom| bottom <= rows);
        (!fits).then(|| format!("must fit inside the {columns}x{rows} grid"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_grid_bounds() {
        let rect = |x, y, w, h| GridRect { x, y, w, h };
        assert!(rect(0, 0, 24, 12).problem_within(24, 12).is_none());
        assert!(rect(23, 11, 1, 1).problem_within(24, 12).is_none());
        assert!(rect(23, 0, 2, 1).problem_within(24, 12).is_some());
        assert!(rect(0, 0, 0, 1).problem_within(24, 12).is_some());
        assert!(rect(u32::MAX, 0, 2, 1).problem_within(24, 12).is_some());
    }
}
