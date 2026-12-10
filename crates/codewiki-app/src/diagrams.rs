//! Drawn Mermaid diagrams, kept so that a note opens without waiting.
//!
//! Drawing one diagram takes seconds in a debug build, and the first of a
//! session also reads every installed font. The view therefore never draws:
//! it asks here, shows a placeholder for what is missing, and has the missing
//! diagrams drawn off the UI thread. No view types, so it is unit-tested.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use cw_mermaid::Palette;
use gpui_kit::Image;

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

/// What the store knows about one diagram.
pub enum Lookup {
    /// Drawn; `None` when the source is not a diagram that can be drawn.
    Ready(Option<Arc<Image>>),
    /// Not drawn yet. It has been queued.
    Pending,
}

#[derive(Default)]
pub struct Diagrams {
    done: HashMap<Key, Option<Arc<Image>>>,
    /// Asked for, and not yet handed out by [`Diagrams::take_queued`].
    queued: Vec<Key>,
    /// Handed out, and not yet stored.
    running: HashSet<Key>,
}

impl Diagrams {
    /// The drawn diagram, or `Pending` after queueing it once.
    pub fn lookup(&mut self, source: &str, palette: Palette, scale: u32) -> Lookup {
        let key = (palette, source.to_string(), scale);
        if let Some(image) = self.done.get(&key) {
            return Lookup::Ready(image.clone());
        }
        if !self.running.contains(&key) && !self.queued.contains(&key) {
            // Starting over only when something new is asked for means a page
            // whose diagrams are all drawn is never drawn again.
            if self.done.len() >= LIMIT {
                self.done.clear();
            }
            self.queued.push(key);
        }
        Lookup::Pending
    }

    /// The diagrams to draw now. The caller must [`Diagrams::store`] each.
    pub fn take_queued(&mut self) -> Vec<Key> {
        let keys = std::mem::take(&mut self.queued);
        self.running.extend(keys.iter().cloned());
        keys
    }

    /// Keep the result of drawing `key`; `None` when it could not be drawn.
    pub fn store(&mut self, key: Key, image: Option<Arc<Image>>) {
        self.running.remove(&key);
        self.done.insert(key, image);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::ImageFormat;

    const SOURCE: &str = "flowchart LR\n    A --> B\n";
    const ONE: u32 = 1000;

    #[test]
    fn each_scale_has_its_own_drawing() {
        let mut store = Diagrams::default();
        store.lookup(SOURCE, Palette::Dark, scale_key(1.0));
        for key in store.take_queued() {
            store.store(key, image());
        }
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, scale_key(1.5)),
            Lookup::Pending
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

    fn image() -> Option<Arc<Image>> {
        Some(Arc::new(Image::from_bytes(ImageFormat::Png, Vec::new())))
    }

    #[test]
    fn a_missing_diagram_is_queued_once_and_ready_after_it_is_stored() {
        let mut store = Diagrams::default();
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, ONE),
            Lookup::Pending
        ));
        // Asked again before the job starts: still one job.
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, ONE),
            Lookup::Pending
        ));
        let jobs = store.take_queued();
        assert_eq!(jobs, [(Palette::Dark, SOURCE.to_string(), ONE)]);
        // Asked again while the job runs: no second job.
        assert!(matches!(
            store.lookup(SOURCE, Palette::Dark, ONE),
            Lookup::Pending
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
        let mut store = Diagrams::default();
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
        let mut store = Diagrams::default();
        store.lookup(SOURCE, Palette::Dark, ONE);
        for key in store.take_queued() {
            store.store(key, image());
        }
        assert!(matches!(
            store.lookup(SOURCE, Palette::Light, ONE),
            Lookup::Pending
        ));
        assert_eq!(
            store.take_queued(),
            [(Palette::Light, SOURCE.to_string(), ONE)]
        );
    }

    #[test]
    fn the_store_starts_over_at_its_limit_and_settles() {
        let mut store = Diagrams::default();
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
