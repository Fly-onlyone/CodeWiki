//! The rows of a long list that are drawn: those in view and a little
//! around them. What is left out above and below takes its room as a gap, so
//! the scroll bar and the place of each row are those of the whole list. A
//! wiki has thousands of notes, and each row drawn costs time in every frame,
//! in view or not.
//!
//! Heights are in design units (`zoom::px`).

use std::ops::Range;

/// What stands in the list, in order.
#[derive(Debug, PartialEq)]
pub enum Part<T> {
    /// Room for rows that are not drawn.
    Gap(f32),
    Item(T),
}

pub struct LongList<T> {
    /// The stretch of the list that is drawn.
    view: Range<f32>,
    /// Where the next row starts.
    at: f32,
    gap: f32,
    parts: Vec<Part<T>>,
}

impl<T> LongList<T> {
    /// A list that starts at `at` in a longer one, of which `view` is drawn.
    pub fn new(at: f32, view: Range<f32>) -> Self {
        Self {
            view,
            at,
            gap: 0.0,
            parts: Vec::new(),
        }
    }

    /// The next row, `height` high, which `build` draws when it is in view
    /// or when `keep` says to draw it wherever it is. `build` is given where
    /// it starts.
    pub fn push(&mut self, height: f32, keep: bool, build: impl FnOnce(f32, &Range<f32>) -> T) {
        let (top, bottom) = (self.at, self.at + height);
        self.at = bottom;
        if keep || (bottom > self.view.start && top < self.view.end) {
            self.close_gap();
            self.parts.push(Part::Item(build(top, &self.view)));
        } else {
            self.gap += height;
        }
    }

    fn close_gap(&mut self) {
        if self.gap > 0.0 {
            self.parts.push(Part::Gap(std::mem::take(&mut self.gap)));
        }
    }

    pub fn finish(mut self) -> Vec<Part<T>> {
        self.close_gap();
        self.parts
    }
}

/// The stretch of a list `height` high to draw while a window of it, `shown`
/// high, is scrolled `offset` down: the part in view and as much again above
/// and below. An offset past the end, of a list that has just become shorter,
/// counts as the end: the list is scrolled there when it is laid out, after
/// its rows are chosen.
pub fn view(offset: f32, shown: f32, height: f32) -> Range<f32> {
    let top = offset.min(height - shown).max(0.0);
    top - shown..top + 2.0 * shown
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(view: Range<f32>, keep: Option<usize>) -> Vec<Part<usize>> {
        let mut list = LongList::new(0.0, view);
        for row in 0..100 {
            list.push(36.0, keep == Some(row), |_, _| row);
        }
        list.finish()
    }

    fn height(parts: &[Part<usize>]) -> f32 {
        let height = |part: &Part<usize>| match part {
            Part::Gap(gap) => *gap,
            Part::Item(_) => 36.0,
        };
        parts.iter().map(height).sum()
    }

    #[test]
    fn only_the_rows_in_view_are_drawn_and_the_list_keeps_its_height() {
        let parts = rows(360.0..720.0, None);
        assert_eq!(parts[0], Part::Gap(360.0));
        assert_eq!(parts[1], Part::Item(10));
        assert_eq!(parts[10], Part::Item(19));
        assert_eq!(parts.len(), 12);
        assert_eq!(height(&parts), 3600.0);
        // A row cut by an edge is in view.
        let parts = rows(370.0..700.0, None);
        assert_eq!(parts[1], Part::Item(10));
        assert_eq!(parts[10], Part::Item(19));
    }

    #[test]
    fn a_row_to_scroll_to_is_drawn_wherever_it_is() {
        let parts = rows(0.0..36.0, Some(50));
        assert_eq!(
            parts,
            [
                Part::Item(0),
                Part::Gap(49.0 * 36.0),
                Part::Item(50),
                Part::Gap(49.0 * 36.0)
            ]
        );
    }

    #[test]
    fn a_list_scrolled_past_its_new_end_shows_its_end() {
        // Every folder was closed while the list was far down.
        assert_eq!(view(9000.0, 600.0, 1000.0), -200.0..1600.0);
        assert_eq!(view(0.0, 600.0, 300.0), -600.0..1200.0);
        assert_eq!(view(1000.0, 600.0, 9000.0), 400.0..2200.0);
    }
}
