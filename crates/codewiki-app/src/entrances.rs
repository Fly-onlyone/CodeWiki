//! How the app's pages and their parts come in: the rise of a page, the
//! staggered cascade of its cards and the slide of the rows of a list.
//!
//! The springs and the stagger come from `mui::motion`. What is here is the
//! app's own use of them: how far each thing travels, and how long each
//! step of a cascade waits. The travel is in design units and becomes
//! pixels at the zoom of the moment, so build an entrance when you draw
//! it, never keep one.

use std::time::Duration;

use crate::mui::motion::{Enter, SNAPPY, Spring, stagger_delay};
use crate::mui::scale::px;

/// The spring of a page's rise and of a scroll reveal.
pub const PAGE: Spring = Spring::new(300.0, 30.0);

/// How far a page rises into place, in design units.
pub const PAGE_RISE: f32 = 30.0;

/// How far a card of a cascade rises, in design units.
pub const CARD_RISE: f32 = 40.0;

/// How far a row of a list slides in from the left, in design units.
pub const ROW_SLIDE: f32 = 20.0;

/// How much later each card of a cascade starts than the one before.
pub const CARD_STAGGER: Duration = Duration::from_millis(80);

/// How much later each row of a list starts than the one before.
pub const ROW_STAGGER: Duration = Duration::from_millis(30);

/// How many items of a group are staggered. The ones after it come in
/// together with the last: nobody waits seconds for the end of a long list.
pub const STAGGER_CAP: usize = 12;

/// The entrances of the app's pages.
pub trait AppEntrances {
    /// A page rises into place.
    fn page() -> Self;

    /// Item `index` of a cascade of cards: a rise, a little later than the
    /// one before.
    fn card(index: usize) -> Self;

    /// Row `index` of a list: a slide from the left, a little later than the
    /// one before.
    fn row(index: usize) -> Self;
}

impl AppEntrances for Enter {
    fn page() -> Self {
        Self::rise(px(PAGE_RISE), PAGE)
    }

    fn card(index: usize) -> Self {
        Self::rise(px(CARD_RISE), SNAPPY).after(stagger_delay(index, CARD_STAGGER, STAGGER_CAP))
    }

    fn row(index: usize) -> Self {
        Self::slide(px(ROW_SLIDE), SNAPPY).after(stagger_delay(index, ROW_STAGGER, STAGGER_CAP))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_rises_thirty_units_on_its_own_spring() {
        let page = Enter::page();
        assert_eq!(page.from, (px(0.0), px(30.0)));
        assert_eq!(page.spring, PAGE);
        assert_eq!(page.delay, Duration::ZERO);
    }

    #[test]
    fn a_card_rises_and_a_row_slides_in_from_the_left() {
        assert_eq!(Enter::card(0).from, (px(0.0), px(40.0)));
        assert_eq!(Enter::row(0).from, (px(-20.0), px(0.0)));
        assert_eq!(Enter::card(0).spring, SNAPPY);
        assert_eq!(Enter::row(0).spring, SNAPPY);
    }

    #[test]
    fn each_item_waits_one_step_longer_than_the_one_before() {
        assert_eq!(Enter::card(0).delay, Duration::ZERO);
        assert_eq!(Enter::card(2).delay, Duration::from_millis(160));
        assert_eq!(Enter::row(2).delay, Duration::from_millis(60));
    }

    #[test]
    fn a_long_list_never_waits_more_than_the_cap() {
        assert!(stagger_delay(500, ROW_STAGGER, STAGGER_CAP) <= Duration::from_millis(400));
        assert_eq!(Enter::row(500).delay, Enter::row(STAGGER_CAP).delay);
    }

    #[test]
    fn the_travel_follows_the_zoom() {
        let at_100 = crate::zoom::unscaled(|| (Enter::page().from.1, Enter::row(0).from.0));
        crate::zoom::at_factor(2.0, || {
            assert_eq!(Enter::page().from.1, at_100.0 * 2.0);
            assert_eq!(Enter::row(0).from.0, at_100.1 * 2.0);
        });
    }
}
