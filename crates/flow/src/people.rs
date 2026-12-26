//! The list of those who could be told, over the button.

use crate::COPY;
use agents::Person;

/// So many names are shown at once.
const MOST_NAMES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row<'a> {
    Person(&'a Person),
    Nobody,
}

/// A row that is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    /// Its place among all rows, as a click names it.
    pub index: usize,
    pub shown: String,
    pub picked: bool,
    /// It can be taken.
    pub open: bool,
}

/// The rows to choose from. The last one is always "nobody".
#[derive(Clone, Debug, Default)]
pub struct List {
    people: Vec<Person>,
    looked_for: String,
    /// None is the last row.
    picked: Option<Person>,
}

impl List {
    /// `picked` stands at the top.
    pub fn open(people: &[Person], picked: Option<Person>) -> List {
        let mut list = List { people: people.to_vec(), looked_for: String::new(), picked };
        if let Some(first) = &list.picked {
            list.people.sort_by_key(|person| person != first);
        }
        list
    }

    /// A newer list. It never picks anybody by itself: Enter may already be on its way.
    pub(crate) fn refresh(&mut self, people: &[Person]) {
        let first = self.people.first().cloned();
        self.people = people.to_vec();
        self.people.sort_by_key(|person| Some(person) != first.as_ref());
        if self.picked.as_ref().is_some_and(|picked| !self.people.contains(picked)) {
            self.picked = None;
        }
    }

    pub fn name(&self, person: &Person) -> String {
        person.name_among(&self.people)
    }

    pub fn picked(&self) -> Option<&Person> {
        self.picked.as_ref()
    }

    pub fn looked_for(&self) -> &str {
        &self.looked_for
    }

    pub fn rows(&self) -> Vec<Row<'_>> {
        let wanted = self.looked_for.to_lowercase();
        let fits = |p: &&Person| {
            p.shown.to_lowercase().contains(&wanted) || p.name.to_lowercase().contains(&wanted)
        };
        let people = self.people.iter().filter(fits).map(Row::Person);
        people.chain([Row::Nobody]).collect()
    }

    /// What there is room for: the picked one is always in it, and "nobody" is always the last.
    pub fn names(&self) -> Vec<Name> {
        let rows = self.rows();
        let people = rows.len() - 1;
        let picked = rows.iter().position(|row| self.is_picked(row)).unwrap_or(people);
        let room = MOST_NAMES - 1;
        let first = picked.min(people.saturating_sub(1)).saturating_sub(room - 1);
        let name = |index: usize| {
            let (shown, open) = match rows[index] {
                Row::Person(person) => (self.name(person), person.reachable),
                Row::Nobody => (COPY.to_owned(), true),
            };
            Name { index, shown, picked: index == picked, open }
        };
        (first..people).take(room).chain([people]).map(name).collect()
    }

    pub fn is_picked(&self, row: &Row) -> bool {
        match row {
            Row::Person(person) => self.picked.as_ref() == Some(*person),
            Row::Nobody => self.picked.is_none(),
        }
    }

    pub(crate) fn look_for(&mut self, text: &str) {
        let text = text.trim();
        if text == self.looked_for {
            return;
        }
        self.looked_for = text.to_owned();
        let first = self.rows().into_iter().find_map(|row| match row {
            Row::Person(person) if person.reachable => Some(person.clone()),
            _ => None,
        });
        if !text.is_empty() {
            self.picked = first;
        }
    }

    pub(crate) fn step(&mut self, down: bool) {
        let rows = self.rows();
        let open = |row: &Row| !matches!(row, Row::Person(person) if !person.reachable);
        let rows: Vec<_> = rows.into_iter().filter(open).collect();
        let now = rows.iter().position(|row| self.is_picked(row)).unwrap_or(rows.len() - 1);
        let next = if down { now + 1 } else { now + rows.len() - 1 } % rows.len();
        self.picked = match rows[next] {
            Row::Person(person) => Some(person.clone()),
            Row::Nobody => None,
        };
    }

    /// False if that row cannot be taken.
    pub(crate) fn pick(&mut self, row: usize) -> bool {
        let picked = match self.rows().get(row) {
            Some(Row::Person(person)) if person.reachable => Some((*person).clone()),
            Some(Row::Nobody) => None,
            _ => return false,
        };
        self.picked = picked;
        true
    }
}
