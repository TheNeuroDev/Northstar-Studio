//! What happens next on the graphics card. Nothing in here does anything: it looks at the state and names one step, so every
//! state can be tested (northstar/part-3/states.md has the table).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    /// Nothing of ours is on it.
    Off,
    /// Something is starting or ending.
    Moving,
    Ready,
    /// It runs but doesn't answer, or what is left of it can't be used.
    Stuck,
}
/// Somebody who wants something on the card: the first job in the line, or a person who opened Chat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want {
    pub place: f64,
    /// What it needs is what is loaded.
    pub fits: bool,
    /// It comes from the program that holds the card now (Clip, a 3D model, the Code agent's job).
    pub holder: bool,
    /// A person's own press. It also counts while the line is stopped.
    pub person: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub card: Card,
    /// A job is being made or saved.
    pub working: bool,
    pub held: bool,
    /// A chat answer is being written, or the model was used a moment ago.
    pub talking: bool,
    /// The card was freed on purpose. Nothing starts until somebody asks for something.
    pub stopped: bool,
    pub wants: &'a [Want],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Rest,
    /// Put what this one needs on the card.
    Change(usize),
    /// What it needs is there: go.
    Go(usize),
}

pub fn next(v: &View) -> Step {
    if v.working || v.card == Card::Moving { return Step::Rest; }
    let first = v.wants.iter().enumerate().filter(|(_, w)| w.person || !v.stopped).filter(|(_, w)| w.holder || !v.held).min_by(|(_, a), (_, b)| a.place.total_cmp(&b.place));
    let Some((i, w)) = first else { return Step::Rest };
    match v.card {
        Card::Ready if w.fits => Step::Go(i),
        Card::Ready if v.talking && !w.holder => Step::Rest,
        _ => Step::Change(i),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn want(place: f64) -> Want { Want { place, fits: false, holder: false, person: false } }
    fn view(card: Card, wants: &[Want]) -> View<'_> { View { card, working: false, held: false, talking: false, stopped: false, wants } }

    #[test]
    fn one_thing_at_a_time_and_the_first_in_line_first() {
        let (a, b) = (want(2.0), want(1.0));
        for card in [Card::Off, Card::Ready, Card::Stuck] {
            assert_eq!(next(&view(card, &[a, b])), Step::Change(1), "{card:?}");
            assert_eq!(next(&view(card, &[])), Step::Rest, "{card:?}: an engine that nobody needs stays, and nothing is loaded for nobody");
            assert_eq!(next(&View { working: true, ..view(card, &[a, b]) }), Step::Rest, "{card:?}: what is being made is never interrupted");
        }
        assert_eq!(next(&view(Card::Moving, &[a, b])), Step::Rest);
        let there = Want { fits: true, ..b };
        assert_eq!(next(&view(Card::Ready, &[a, there])), Step::Go(1));
        assert_eq!(next(&view(Card::Ready, &[Want { fits: true, ..a }, b])), Step::Change(1), "no overtaking, even when the model is there");
        assert_eq!(next(&view(Card::Stuck, &[a, there])), Step::Change(1), "an engine that hangs is started again");
    }
    #[test]
    fn an_answer_is_finished_first_but_an_idle_chat_gives_way() {
        let w = [want(1.0)];
        assert_eq!(next(&View { talking: true, ..view(Card::Ready, &w) }), Step::Rest);
        assert_eq!(next(&view(Card::Ready, &w)), Step::Change(0));
        // The model ended or hangs: no answer can be finished any more.
        for card in [Card::Off, Card::Stuck] { assert_eq!(next(&View { talking: true, ..view(card, &w) }), Step::Change(0)); }
        assert_eq!(next(&View { talking: true, ..view(Card::Ready, &[Want { fits: true, ..want(1.0) }]) }), Step::Go(0));
    }
    #[test]
    fn a_freed_card_stays_free_until_somebody_asks() {
        let person = Want { person: true, ..want(5.0) };
        assert_eq!(next(&View { stopped: true, ..view(Card::Off, &[want(1.0)]) }), Step::Rest);
        assert_eq!(next(&View { stopped: true, ..view(Card::Off, &[want(1.0), person]) }), Step::Change(1));
    }
    #[test]
    fn only_the_one_that_holds_the_card_may_use_it() {
        let mine = Want { holder: true, ..want(9.0) };
        for card in [Card::Off, Card::Ready, Card::Stuck] {
            assert_eq!(next(&View { held: true, ..view(card, &[want(1.0)]) }), Step::Rest);
            assert_eq!(next(&View { held: true, ..view(card, &[want(1.0), mine]) }), Step::Change(1));
        }
        assert_eq!(next(&View { held: true, talking: true, ..view(Card::Ready, &[mine]) }), Step::Change(0), "its own answers don't hold it up");
    }
}
