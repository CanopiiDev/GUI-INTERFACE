//! Things that open on top of the main window (Settings, the profile card,
//! the quick switcher) and the order they are stacked in, so `Esc` closes
//! only the one on top.

/// Something that opens on top of the main window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// The full-screen settings overlay.
    Settings,
    /// The mini profile card above the user panel.
    ProfileCard,
    /// The Ctrl+K quick switcher.
    Switcher,
}

/// The open layers, bottom first. Each layer is in the list at most once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layers {
    pub open: Vec<Layer>,
}

impl Layers {
    /// Opens `layer` on top (moves it there if it was already open).
    pub fn open(&mut self, layer: Layer) {
        self.close(layer);
        self.open.push(layer);
    }

    /// Closes `layer` if it is open.
    pub fn close(&mut self, layer: Layer) {
        self.open.retain(|&l| l != layer);
    }

    /// Whether `layer` is open.
    pub fn is_open(&self, layer: Layer) -> bool {
        self.open.contains(&layer)
    }

    /// Closes the layer on top and returns it (what `Esc` does).
    pub fn close_topmost(&mut self) -> Option<Layer> {
        self.open.pop()
    }

    /// The layer on top, if any.
    pub fn top(&self) -> Option<Layer> {
        self.open.last().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_closes_topmost_layer_only() {
        let mut layers = Layers::default();
        layers.open(Layer::Settings);
        layers.open(Layer::Switcher);
        assert_eq!(layers.close_topmost(), Some(Layer::Switcher));
        assert!(layers.is_open(Layer::Settings));
        assert!(!layers.is_open(Layer::Switcher));
        assert_eq!(layers.top(), Some(Layer::Settings));
    }

    #[test]
    fn reopening_moves_layer_to_top() {
        let mut layers = Layers::default();
        layers.open(Layer::Switcher);
        layers.open(Layer::Settings);
        layers.open(Layer::Switcher);
        assert_eq!(layers.open, [Layer::Settings, Layer::Switcher]);
        layers.close(Layer::Switcher);
        assert_eq!(layers.top(), Some(Layer::Settings));
        assert_eq!(layers.close_topmost(), Some(Layer::Settings));
        assert_eq!(layers.close_topmost(), None);
    }
}
