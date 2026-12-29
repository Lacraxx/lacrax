//! The list that an AI makes of its work, and which part of it each thing that it does is for.

use serde::Serialize;

#[derive(Serialize, Clone, Copy, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum TodoState {
    #[default]
    Next,
    Now,
    Done,
}

impl TodoState {
    /// As either AI writes it.
    fn of(text: &str) -> Self {
        match text {
            "in_progress" | "inProgress" => Self::Now,
            "completed" => Self::Done,
            _ => Self::Next,
        }
    }
}

/// One of the parts of its work. That its AI says it is done does not mean that it is right.
#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Todo {
    /// Only of its conversation: what was done for it names it.
    pub id: String,
    pub text: String,
    pub state: TodoState,
}

/// The list of a turn, as its AI has it now.
#[derive(Default)]
pub(crate) struct Todos {
    all: Vec<Todo>,
    /// The one that it is on, or the last one that it was: what comes is for this one.
    now: Option<String>,
    /// Those that its AI took out, which may be of an earlier turn.
    gone: Vec<String>,
    /// How many were given a name here, when its AI gives them none.
    named: usize,
}

impl Todos {
    pub(crate) fn now(&self) -> Option<String> {
        self.now.clone()
    }

    fn find(&mut self, id: &str) -> Option<&mut Todo> {
        self.all.iter_mut().find(|x| x.id == id)
    }

    /// One more. Until its AI says how it is called, it goes by the name of what makes it.
    pub(crate) fn add(&mut self, id: &str, text: &str) {
        if !text.trim().is_empty() {
            self.all.push(Todo { id: id.into(), text: text.trim().into(), ..Default::default() });
        }
    }

    /// How the one that it made is called. Nothing: it could not be. False: it made none.
    pub(crate) fn is_made(&mut self, by: &str, id: impl FnOnce() -> Option<String>) -> bool {
        let Some(at) = self.all.iter().position(|x| x.id == by) else { return false };
        match id() {
            Some(id) => self.all[at].id = id,
            None => drop(self.all.remove(at)),
        }
        true
    }

    /// How one of them goes. One of an earlier turn has no words here: they are in its list.
    pub(crate) fn mark(&mut self, id: &str, state: Option<&str>, text: Option<&str>) {
        if id.is_empty() {
            return;
        }
        if state == Some("deleted") {
            self.gone.push(id.into());
            return self.all.retain(|x| x.id != id);
        }
        if self.find(id).is_none() {
            self.all.push(Todo { id: id.into(), ..Default::default() });
        }
        let Some(todo) = self.find(id) else { return };
        if let Some(text) = text {
            todo.text = text.trim().into();
        }
        if let Some(state) = state {
            todo.state = TodoState::of(state);
            self.go_on(id);
        }
    }

    /// The whole list again, as those who do not name each one tell it.
    pub(crate) fn set<'a>(&mut self, list: impl Iterator<Item = (&'a str, &'a str)>) {
        let mut before = std::mem::take(&mut self.all);
        for (text, state) in list {
            // With the same words it is the same one, wherever it is now.
            let known = before.iter().position(|x| x.text == text.trim());
            let id = known.map(|at| before.remove(at).id).unwrap_or_else(|| {
                self.named += 1;
                self.named.to_string()
            });
            self.all.push(Todo { id, text: text.trim().into(), state: TodoState::of(state) });
        }
        if let Some(id) = self.last_begun() {
            self.go_on(&id);
        }
    }

    fn last_begun(&self) -> Option<String> {
        self.all.iter().rfind(|x| x.state == TodoState::Now).map(|x| x.id.clone())
    }

    /// Where what comes next belongs. With none begun, to the one it was on: nobody said another.
    fn go_on(&mut self, id: &str) {
        let is_on = |id: &str| self.all.iter().any(|x| x.id == id && x.state == TodoState::Now);
        if is_on(id) {
            self.now = Some(id.into());
        } else if !self.now.as_deref().is_some_and(is_on) {
            self.now = self.last_begun().or(self.now.take());
        }
    }

    /// It goes on with a list that it left halfway: it only says how the ones of before are.
    fn goes_on(&self) -> bool {
        self.all.iter().any(|x| x.text.is_empty())
    }

    /// The one that it had left halfway, if it goes on with it: what it does first is for that one.
    pub(crate) fn left(&self, known: &[Todo]) -> Option<String> {
        let left = known.iter().rfind(|x| x.state == TodoState::Now)?;
        self.goes_on().then(|| left.id.clone())
    }

    /// As it is told. `known` is every one of the earlier turns, and those of this one from now on.
    pub(crate) fn told(&self, known: &mut Vec<Todo>) -> Vec<Todo> {
        let own = |id: &str| self.all.iter().find(|x| x.id == id);
        // What was left of that one is also of this one.
        let goes_on = self.goes_on();
        known.retain(|x| !self.gone.contains(&x.id));
        let mut told = Vec::new();
        for before in known.iter_mut() {
            let now = own(&before.id);
            let is_left = goes_on && before.state != TodoState::Done;
            // The same name with words of its own is another one: its AI began a new list.
            let is_same = now.is_none_or(|x| x.text.is_empty() || x.text == before.text);
            if !is_same {
                continue;
            }
            before.state = now.map_or(before.state, |x| x.state);
            if is_left || now.is_some_and(|x| x.text.is_empty()) {
                told.push(before.clone());
            }
        }
        for todo in self.all.iter().filter(|x| !x.text.is_empty()) {
            known.retain(|x| x.id != todo.id);
            known.push(todo.clone());
            if !told.iter().any(|x| x.id == todo.id) {
                told.push(todo.clone());
            }
        }
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TodoState::{Done, Next, Now};

    fn seen(todos: &[Todo]) -> Vec<(&str, &str, TodoState)> {
        todos.iter().map(|x| (x.id.as_str(), x.text.as_str(), x.state)).collect()
    }

    #[test]
    fn what_it_does_is_for_the_last_one_that_it_began() {
        let mut t = Todos::default();
        for id in ["a", "b", "c"] {
            t.add(id, id);
        }
        assert_eq!(t.now(), None, "it has not begun any");
        t.mark("a", Some("in_progress"), None);
        assert_eq!(t.now().as_deref(), Some("a"));
        // Done, and nobody says which one is next: it is still there.
        t.mark("a", Some("completed"), None);
        assert_eq!(t.now().as_deref(), Some("a"));
        // Two at once: on ending one, what comes is of the other.
        t.mark("b", Some("in_progress"), None);
        t.mark("c", Some("in_progress"), None);
        assert_eq!(t.now().as_deref(), Some("c"));
        t.mark("c", Some("completed"), None);
        assert_eq!(t.now().as_deref(), Some("b"));
        // One that was never begun takes nothing from the one it is on.
        t.add("d", "d");
        t.mark("d", Some("completed"), None);
        assert_eq!(t.now().as_deref(), Some("b"));
    }

    #[test]
    fn a_whole_list_keeps_each_one_by_its_words() {
        let mut t = Todos::default();
        t.set([("Look", "inProgress"), ("Write", "pending")].into_iter());
        let first = t.now();
        // One more in the middle, and another that is not there any more.
        t.set([("Look", "completed"), ("Ask", "inProgress"), ("Write", "pending")].into_iter());
        t.set([("Ask", "completed"), ("Write", "in_progress")].into_iter());
        let all = t.told(&mut Vec::new());
        assert_eq!(seen(&all), [("3", "Ask", Done), ("2", "Write", Now)]);
        assert_eq!((first.as_deref(), t.now().as_deref()), (Some("1"), Some("2")));
    }

    #[test]
    fn a_list_goes_on_in_the_next_turn_with_what_was_left_of_it() {
        let mut known = Vec::new();
        let mut first = Todos::default();
        for (id, state) in [("1", "completed"), ("2", "in_progress"), ("3", "pending")] {
            first.add(id, &format!("Part {id}"));
            first.mark(id, Some(state), None);
        }
        first.told(&mut known);
        // It only says their numbers, and it adds one.
        let mut then = Todos::default();
        then.mark("2", Some("completed"), None);
        then.add("4", "Part 4");
        assert_eq!(then.left(&known).as_deref(), Some("2"));
        let told = then.told(&mut known);
        assert_eq!(
            seen(&told),
            [("2", "Part 2", Done), ("3", "Part 3", Next), ("4", "Part 4", Next)]
        );
        // Another matter: what was left behind is not part of it.
        let mut other = Todos::default();
        other.add("5", "Part 5");
        assert_eq!(other.left(&known), None);
        assert_eq!(seen(&other.told(&mut known)), [("5", "Part 5", Next)]);
        // Of one that nobody knows there is nothing to say.
        let mut lost = Todos::default();
        lost.mark("9", Some("completed"), None);
        assert!(!lost.told(&mut known).iter().any(|x| x.id == "9"));
        // Without a list, the turn has none, also with those that were left.
        assert!(Todos::default().told(&mut known).is_empty());
    }

    #[test]
    fn a_new_session_begins_its_numbers_again() {
        let mut known = vec![Todo { id: "1".into(), text: "Old".into(), state: Now }];
        let mut t = Todos::default();
        t.add("1", "New");
        assert_eq!(seen(&t.told(&mut known)), [("1", "New", Next)]);
        assert_eq!(seen(&known), [("1", "New", Next)]);
    }

    #[test]
    fn one_that_could_not_be_made_or_was_taken_out_is_not_told() {
        let mut t = Todos::default();
        t.add("made-1", "One");
        t.add("made-2", "Two");
        assert!(t.is_made("made-1", || Some("7".into())) && t.is_made("made-2", || None));
        assert!(!t.is_made("other", || None));
        assert_eq!(seen(&t.told(&mut Vec::new())), [("7", "One", Next)]);
        t.mark("7", None, Some("One, better said"));
        assert_eq!(t.told(&mut Vec::new())[0].text, "One, better said");
        t.mark("7", Some("deleted"), None);
        assert!(t.told(&mut Vec::new()).is_empty());
        // Neither one of an earlier turn, there or in those to come.
        let one = |id: &str| Todo { id: id.into(), text: format!("Part {id}"), state: Next };
        let mut known = vec![one("1"), one("2")];
        let mut then = Todos::default();
        then.mark("1", Some("deleted"), None);
        then.mark("2", Some("in_progress"), None);
        assert_eq!(seen(&then.told(&mut known)), [("2", "Part 2", Now)]);
        assert_eq!(known.len(), 1);
    }

    #[test]
    fn one_without_words_is_not_one() {
        let mut t = Todos::default();
        t.add("1", " ");
        assert!(t.told(&mut vec![Todo { text: "Old".into(), ..Default::default() }]).is_empty());
    }
}
