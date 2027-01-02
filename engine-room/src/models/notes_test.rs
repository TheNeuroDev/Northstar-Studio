//! What is noted of a model file.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
use super::*;
use crate::models::config::tests::Home;

#[test]
fn a_note_follows_its_file() {
    let h = Home::new();
    let of = |rel: &str| Notes::read(&h.0).of("llm", rel);
    gone(&h.0, "llm", "a.gguf").unwrap(); renamed(&h.0, "llm", "a.gguf", "b.gguf").unwrap(); came(&h.0, "llm", "a.gguf", None).unwrap();
    assert!(!h.0.join("config/model-notes.json").exists(), "nothing to say: nothing is written");
    came(&h.0, "llm", "a.gguf", Some(false)).unwrap();
    length(&h.0, "a.gguf", Some(65_536)).unwrap();
    assert_eq!(of("A.gguf"), Note { open: Some(false), ctx: Some(65_536), ..Note::default() });
    label(&h.0, "llm", "a.gguf", Some(true)).unwrap();
    came(&h.0, "llm", "a.gguf", Some(false)).unwrap();
    assert!(of("a.gguf").open == Some(true) && of("a.gguf").own_word, "the person's own word stays");
    renamed(&h.0, "llm", "a.gguf", "New.gguf").unwrap();
    assert!(of("a.gguf") == Note::default() && of("New.gguf").ctx == Some(65_536));
    label(&h.0, "llm", "New.gguf", None).unwrap();
    assert!(of("New.gguf").open.is_none() && !of("New.gguf").own_word);
    brought(&h.0, "llm", "New.gguf").unwrap();
    assert_eq!(of("New.gguf"), Note { own: true, ..Note::default() }, "another file of the same name starts anew");
    gone(&h.0, "llm", "New.gguf").unwrap();
    assert_eq!(h.get("model-notes.json"), json!({}));
}
