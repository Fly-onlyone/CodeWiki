//! Drawn Mermaid diagrams, kept so that a note opens without waiting.
//!
//! Drawing one diagram takes seconds in a debug build, and the first of a
//! session also reads every installed font. The view therefore never draws:
//! it asks here, shows a placeholder for what is missing, and has the missing
//! diagrams drawn off the UI thread. No view types, so it is unit-tested.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use cw_mermaid::Palette;

/// A diagram is known by the palette it is drawn in, its Mermaid source and
/// the scale it is drawn at ([`scale_key`]).
pub type Key = (Palette, String, u32);

/// Steps per whole scale in a [`Key`], so that the key can be hashed.
const SCALE_STEPS: f32 = 1000.0;

/// The pixels per diagram unit a picture is drawn with, as the part of a
/// [`Key`] that tells two scales apart.
pub fn scale_key(scale: f32) -> u32 {
    (scale * SCALE_STEPS).round().max(1.0) as u32
}

/// The scale a key's scale part stands for.
pub fn key_scale(scale: u32) -> f32 {
    scale as f32 / SCALE_STEPS
}

/// Pixels per diagram unit to draw a note's diagram with: the text around it
/// is `zoom` times its design size and the display has `display` device
/// pixels to each of GPUI's pixels, so the picture takes both. Its labels are
/// then as large as the body text, and as sharp as the display allows.
pub fn drawing_scale(zoom: f32, display: f32) -> f32 {
    zoom * display
}

/// Drawn diagrams kept before the store starts over. Notes hold one diagram
/// each, so this covers every note a session is likely to visit.
const LIMIT: usize = 32;

/// A drawn diagram: its picture, the scale part of the key it was asked for
/// with, and the pixels per unit the picture really has (the renderer
/// shrinks a very large one).
pub struct Picture<I> {
    pub image: Arc<I>,
    /// Width and height in pixels.
    pub pixels: (u32, u32),
    pub asked: u32,
    pub scale: f32,
}

impl<I> Clone for Picture<I> {
    fn clone(&self) -> Self {
        Self {
            image: self.image.clone(),
            pixels: self.pixels,
            asked: self.asked,
            scale: self.scale,
        }
    }
}

/// What the store knows about one diagram.
pub enum Lookup<I> {
    /// Drawn; `None` when the source is not a diagram that can be drawn.
    Ready(Option<Picture<I>>),
    /// Not drawn at this scale yet, and queued. The picture is the one drawn
    /// at another scale, to show until this one is there.
    Pending(Option<Picture<I>>),
}

/// The store, over the type `I` of the decoded pictures it keeps.
pub struct Diagrams<I> {
    done: HashMap<Key, Option<Picture<I>>>,
    /// Asked for, and not yet handed out by [`Diagrams::take_queued`].
    queued: Vec<Key>,
    /// Handed out, and not yet stored.
    running: HashSet<Key>,
    /// Pictures the store let go of, until nothing else holds them.
    dropped: Vec<Arc<I>>,
    /// How often drawing a key failed, for [`Diagrams::fail`].
    failures: HashMap<Key, u8>,
}

/// Drawing a diagram is tried this often when it fails in a way that may
/// pass.
const ATTEMPTS: u8 = 3;

impl<I> Default for Diagrams<I> {
    fn default() -> Self {
        Self {
            failures: HashMap::new(),
            done: HashMap::new(),
            queued: Vec::new(),
            running: HashSet::new(),
            dropped: Vec::new(),
        }
    }
}

impl<I> Diagrams<I> {
    /// The drawn diagram, or `Pending` after queueing it once.
    pub fn lookup(&mut self, source: &str, palette: Palette, scale: u32) -> Lookup<I> {
        let key = (palette, source.to_string(), scale);
        if let Some(picture) = self.done.get(&key) {
            return Lookup::Ready(picture.clone());
        }
        if !self.running.contains(&key) && !self.queued.contains(&key) {
            // Starting over only when something new is asked for means a page
            // whose diagrams are all drawn is never drawn again.
            if self.done.len() >= LIMIT {
                self.dropped
                    .extend(self.done.drain().filter_map(|(_, p)| p).map(|p| p.image));
            }
            self.queued.push(key);
        }
        // The nearest scale of the same diagram stands in meanwhile.
        let stale = self
            .done
            .iter()
            .filter(|((p, s, k), _)| *p == palette && s == source && *k != scale)
            .filter_map(|((_, _, k), picture)| picture.as_ref().map(|picture| (*k, picture)))
            .min_by_key(|(k, _)| k.abs_diff(scale))
            .map(|(_, picture)| picture.clone());
        Lookup::Pending(stale)
    }

    /// The diagrams to draw now. The caller must [`Diagrams::store`] each.
    pub fn take_queued(&mut self) -> Vec<Key> {
        let keys = std::mem::take(&mut self.queued);
        self.running.extend(keys.iter().cloned());
        keys
    }

    /// Keep the result of drawing `key`; `None` when it could not be drawn.
    pub fn store(&mut self, key: Key, picture: Option<Picture<I>>) {
        self.running.remove(&key);
        if let Some(Some(old)) = self.done.insert(key, picture) {
            self.dropped.push(old.image);
        }
    }

    /// Drawing `key` failed in a way that may pass, such as a picture that
    /// would not decode: it is asked for again the next time a page wants it,
    /// and after [`ATTEMPTS`] failures given up for good, as a diagram that
    /// cannot be drawn. Returns whether it was given up.
    pub fn fail(&mut self, key: Key) -> bool {
        self.running.remove(&key);
        let failures = self.failures.entry(key.clone()).or_default();
        *failures += 1;
        if *failures < ATTEMPTS {
            return false;
        }
        self.failures.remove(&key);
        self.done.insert(key, None);
        true
    }

    /// A picture the caller let go of (the viewer's): released like the
    /// store's own once nothing else holds it.
    pub fn let_go(&mut self, image: Arc<I>) {
        if !self.dropped.iter().any(|held| Arc::ptr_eq(held, &image)) {
            self.dropped.push(image);
        }
    }

    /// Whether pictures wait for their last holder to let go.
    pub fn has_waiting(&self) -> bool {
        !self.dropped.is_empty()
    }

    /// Let go of the pictures at scales other than `wanted`: those of a
    /// diagram on the page (`in_use` holds the sources of the page's) wait
    /// until the picture at `wanted` is there, since they stand in for it.
    pub fn drop_other_scales(&mut self, wanted: u32, in_use: &[String]) {
        let stale: Vec<Key> = self
            .done
            .keys()
            .filter(|(palette, source, scale)| {
                *scale != wanted
                    && (!in_use.contains(source)
                        || self.done.contains_key(&(*palette, source.clone(), wanted)))
            })
            .cloned()
            .collect();
        for key in stale {
            if let Some(Some(old)) = self.done.remove(&key) {
                self.dropped.push(old.image);
            }
        }
    }

    /// The pictures the store let go of, and nothing else holds any more: the
    /// caller drops each from GPUI's atlas, which keeps a painted picture
    /// (and its decoded copy, up to 64 MB) until told. One that the page or
    /// the viewer still holds stays on the list until they let it go, so a
    /// picture on screen is never taken away.
    pub fn take_released(&mut self) -> Vec<Arc<I>> {
        let (free, held) = std::mem::take(&mut self.dropped)
            .into_iter()
            .partition(|image| Arc::strong_count(image) == 1);
        self.dropped = held;
        free
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "flowchart LR\n    A --> B\n";
    const ONE: u32 = 1000;

    #[test]
    fn each_scale_has_its_own_drawing() {
        let mut store: Diagrams<u8> = Diagrams::default();
        store.lookup(SOURCE, Palette::Dark, scale_key(1.0));
        for key in store.take_queued() {
            store.store(key, image());
        }
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, scale_key(1.5)),
            Lookup::Pending(_)
        ));
        assert_eq!(
            store.take_queued(),
            [(Palette::Dark, SOURCE.to_string(), scale_key(1.5))]
        );
        assert_ne!(scale_key(1.0), scale_key(1.5));
        assert_eq!(key_scale(scale_key(1.5)), 1.5);
    }

    #[test]
    fn a_zoom_of_150_percent_draws_at_one_and_a_half() {
        let zoom = f32::from(150_u16) / 100.0;
        assert_eq!(drawing_scale(zoom, 1.0), 1.5);
        // A display with 1.25 device pixels to a pixel needs more of them.
        assert_eq!(drawing_scale(zoom, 1.25), 1.875);
        assert_eq!(drawing_scale(1.0, 1.0), 1.0);
    }

    /// The store does not look into a picture: any type will do.
    fn image() -> Option<Picture<u8>> {
        Some(Picture {
            image: Arc::new(0),
            pixels: (10, 10),
            asked: ONE,
            scale: 1.0,
        })
    }

    #[test]
    fn the_picture_of_another_scale_stands_in_until_the_new_one_is_stored() {
        let mut store: Diagrams<u8> = Diagrams::default();
        store.lookup(SOURCE, Palette::Dark, scale_key(1.0));
        for key in store.take_queued() {
            store.store(key, image());
        }
        let Lookup::Pending(Some(stale)) = store.lookup(SOURCE, Palette::Dark, scale_key(1.5))
        else {
            panic!("the picture of scale 1 stands in");
        };
        assert_eq!(stale.scale, 1.0);
        // Another palette has nothing to show.
        assert!(matches!(
            store.lookup(SOURCE, Palette::Light, scale_key(1.5)),
            Lookup::Pending(None)
        ));
    }

    fn drawn(store: &mut Diagrams<u8>, scale: f32) -> Picture<u8> {
        store.lookup(SOURCE, Palette::Dark, scale_key(scale));
        let picture = image().unwrap();
        for key in store.take_queued() {
            store.store(key, Some(picture.clone()));
        }
        picture
    }

    #[test]
    fn another_scale_is_let_go_only_once_the_wanted_one_is_there() {
        let mut store: Diagrams<u8> = Diagrams::default();
        let old = drawn(&mut store, 1.0);
        let page = vec![SOURCE.to_string()];
        store.lookup(SOURCE, Palette::Dark, scale_key(1.5));
        // The wanted scale is still being drawn: the old picture stands in.
        store.drop_other_scales(scale_key(1.5), &page);
        drop(old);
        assert!(store.take_released().is_empty());
        let new = drawn(&mut store, 1.5);
        store.drop_other_scales(scale_key(1.5), &page);
        let released = store.take_released();
        assert_eq!(released.len(), 1);
        assert!(!Arc::ptr_eq(&released[0], &new.image));
        // The wanted one is kept, and a slow job for an old scale cannot
        // evict it.
        drawn(&mut store, 1.25);
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, scale_key(1.5)),
            Lookup::Ready(Some(_))
        ));
    }

    #[test]
    fn a_failed_decode_is_asked_for_again_a_few_times_and_then_given_up() {
        let mut store: Diagrams<u8> = Diagrams::default();
        for attempt in 1..=ATTEMPTS {
            assert!(matches!(
                store.lookup(SOURCE, Palette::Dark, ONE),
                Lookup::Pending(_)
            ));
            let jobs = store.take_queued();
            assert_eq!(jobs.len(), 1, "attempt {attempt}");
            let given_up = store.fail(jobs[0].clone());
            assert_eq!(given_up, attempt == ATTEMPTS);
        }
        // Given up: the page shows the source and the store stops asking.
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, ONE),
            Lookup::Ready(None)
        ));
        assert!(store.take_queued().is_empty());
    }

    #[test]
    fn a_picture_the_viewer_lets_go_is_released_once_and_only_when_free() {
        let mut store: Diagrams<u8> = Diagrams::default();
        let shown = Arc::new(7u8);
        store.let_go(shown.clone());
        store.let_go(shown.clone());
        assert!(store.has_waiting());
        // The viewer's own clone is still there.
        assert!(store.take_released().is_empty());
        drop(shown);
        assert_eq!(store.take_released().len(), 1);
        assert!(!store.has_waiting());
    }

    #[test]
    fn a_picture_that_something_else_holds_is_not_released_until_it_lets_go() {
        let mut store: Diagrams<u8> = Diagrams::default();
        let held = drawn(&mut store, 1.0);
        drawn(&mut store, 1.5);
        store.drop_other_scales(scale_key(1.5), &[SOURCE.to_string()]);
        // The page or the viewer still shows it.
        assert!(store.take_released().is_empty());
        assert!(store.take_released().is_empty());
        drop(held);
        assert_eq!(store.take_released().len(), 1);
        assert!(store.take_released().is_empty());
    }

    #[test]
    fn starting_over_during_a_page_does_not_release_what_the_page_uses() {
        let mut store: Diagrams<u8> = Diagrams::default();
        let mut page = Vec::new();
        for n in 0..LIMIT {
            let source = format!("flowchart LR\n    A{n}\n");
            store.lookup(&source, Palette::Dark, ONE);
            for key in store.take_queued() {
                store.store(key, image());
            }
        }
        // The page takes two of them, then asks for a new one: the store
        // starts over in the middle of the page.
        for n in 0..2 {
            let source = format!("flowchart LR\n    A{n}\n");
            let Lookup::Ready(Some(picture)) = store.lookup(&source, Palette::Dark, ONE) else {
                panic!("drawn");
            };
            page.push(picture);
        }
        store.lookup(SOURCE, Palette::Dark, ONE);
        let released = store.take_released();
        assert_eq!(released.len(), LIMIT - 2);
        assert!(
            released
                .iter()
                .all(|image| page.iter().all(|p| !Arc::ptr_eq(image, &p.image)))
        );
        // They go once the page lets go of them.
        drop(page);
        assert_eq!(store.take_released().len(), 2);
    }

    #[test]
    fn a_missing_diagram_is_queued_once_and_ready_after_it_is_stored() {
        let mut store: Diagrams<u8> = Diagrams::default();
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, ONE),
            Lookup::Pending(_)
        ));
        // Asked again before the job starts: still one job.
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, ONE),
            Lookup::Pending(_)
        ));
        let jobs = store.take_queued();
        assert_eq!(jobs, [(Palette::Dark, SOURCE.to_string(), ONE)]);
        // Asked again while the job runs: no second job.
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, ONE),
            Lookup::Pending(_)
        ));
        assert!(store.take_queued().is_empty());

        store.store(jobs[0].clone(), image());
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, ONE),
            Lookup::Ready(Some(_))
        ));
        assert!(store.take_queued().is_empty());
    }

    #[test]
    fn a_diagram_that_cannot_be_drawn_is_not_tried_again() {
        let mut store: Diagrams<u8> = Diagrams::default();
        store.lookup("broken\n", Palette::Dark, ONE);
        for key in store.take_queued() {
            store.store(key, None);
        }
        assert!(matches!(
            store.lookup("broken\n", Palette::Dark, ONE),
            Lookup::Ready(None)
        ));
        assert!(store.take_queued().is_empty());
    }

    #[test]
    fn each_palette_has_its_own_drawing() {
        let mut store: Diagrams<u8> = Diagrams::default();
        store.lookup(SOURCE, Palette::Dark, ONE);
        for key in store.take_queued() {
            store.store(key, image());
        }
        assert!(matches!(
            store.lookup(SOURCE, Palette::Light, ONE),
            Lookup::Pending(_)
        ));
        assert_eq!(
            store.take_queued(),
            [(Palette::Light, SOURCE.to_string(), ONE)]
        );
    }

    #[test]
    fn the_store_starts_over_at_its_limit_and_settles() {
        let mut store: Diagrams<u8> = Diagrams::default();
        // One page with more diagrams than the limit.
        let sources: Vec<String> = (0..LIMIT + 3)
            .map(|n| format!("flowchart LR\n    A{n}\n"))
            .collect();
        let mut rounds = 0;
        loop {
            for source in &sources {
                store.lookup(source, Palette::Dark, ONE);
            }
            let jobs = store.take_queued();
            if jobs.is_empty() {
                break;
            }
            for key in jobs {
                store.store(key, image());
            }
            rounds += 1;
            assert!(rounds < 4, "drawing the same page must come to an end");
        }
        assert_eq!(store.done.len(), sources.len());

        // The next new diagram empties the store.
        store.lookup(SOURCE, Palette::Dark, ONE);
        assert!(store.done.is_empty());
    }
}
