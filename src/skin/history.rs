//! Undo / redo for the skin editor: whole-document snapshots (a skin is
//! small, about 20 KB per layer), at most [`LIMIT`] steps back.

use super::doc::SkinDoc;

/// How many steps can be undone.
pub const LIMIT: usize = 100;

/// The undo and redo stacks.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<SkinDoc>,
    redo: Vec<SkinDoc>,
}

impl History {
    /// Remembers `before`, the document as it was before an edit. A new
    /// edit makes the redo steps impossible, so they are dropped.
    pub fn push(&mut self, before: SkinDoc) {
        self.undo.push(before);
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Steps `doc` back. `false` when there is nothing to undo.
    pub fn undo(&mut self, doc: &mut SkinDoc) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(doc, prev));
        true
    }

    /// Steps `doc` forward again. `false` when there is nothing to redo.
    pub fn redo(&mut self, doc: &mut SkinDoc) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(doc, next));
        true
    }

    /// Whether [`History::undo`] would do something.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether [`History::redo`] would do something.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skin::layout::Model;

    fn doc(name: &str) -> SkinDoc {
        SkinDoc::new(name, Model::Classic)
    }

    #[test]
    fn undo_redo_round_trip() {
        let mut h = History::default();
        let mut d = doc("a");
        h.push(d.clone());
        d.name = "b".into();
        assert!(h.undo(&mut d));
        assert_eq!(d.name, "a");
        assert!(!h.undo(&mut d));
        assert!(h.redo(&mut d));
        assert_eq!(d.name, "b");
        assert!(!h.redo(&mut d));
        // A new edit drops the redo step.
        h.undo(&mut d);
        h.push(d.clone());
        assert!(!h.can_redo());
    }

    #[test]
    fn history_caps_at_100() {
        let mut h = History::default();
        let mut d = doc("0");
        for i in 1..=150 {
            h.push(d.clone());
            d.name = i.to_string();
        }
        let mut steps = 0;
        while h.undo(&mut d) {
            steps += 1;
        }
        assert_eq!(steps, LIMIT);
        assert_eq!(d.name, "50");
    }
}
