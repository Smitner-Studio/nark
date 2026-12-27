//! What the screenshot app does, without any window: a desktop hands in what happened
//! ([`Input`]) and gets back what to do ([`Do`]); [`Flow::view`] says what to show. Nothing in
//! here knows of macOS or Linux.
//!
//! One layer over the screen. A drag makes a region, and a field beside it takes the comment.
//! Enter closes that into the number of the region, where the pointer opens it again. The button
//! at the lower right says who will be told, and only another Enter, not at once, tells them.

mod files;
mod letter;
pub mod motion;
mod people;
pub mod place;
mod regions;
mod spans;
pub mod tell;
mod told;

pub use files::{MARKED, Memory, Store};
pub use letter::{MEDIA_TYPE, data, letter, when};
pub use people::{List, Name, Row};
pub use spans::span;
pub use told::next_look;

use agents::{Answer, Person};
use marks::edges::{Edges, Held, Moving};
use marks::{Board, CLICK, Frame, Mark, Part, Point, Rect, Shape, point};
use serde_json::Value;
use std::time::{Duration, Instant};
use told::{Fate, Told};

/// Enter does nothing for so long after the one that ended a comment.
const NOT_TWICE: Duration = Duration::from_millis(400);

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Waiting,
    /// The layer is up, with regions or still without.
    Open,
    /// The list of those who could be told is open.
    Choosing,
}

/// One press of the key.
#[derive(Clone, Debug)]
pub struct Take {
    /// Which screen it is, by a number of the desktop's own.
    pub screen: u32,
    pub frame: Frame,
    /// For a practice: the one part of the screen that is a picture. No region leaves it, all of it
    /// goes along, nobody is told of it, and it is not kept.
    pub only: Option<Rect>,
    /// So far down does the menu bar go, which names the program in front. 0 where there is none.
    pub bar: f32,
    /// The program in front, by its name only.
    pub program: Option<String>,
    /// The moment of the key, as ISO 8601 with the offset.
    pub taken_at: String,
}

impl Take {
    fn is_outside(&self, at: Point) -> bool {
        self.only.is_some_and(|only| !only.contains(at))
    }
}

/// Which pictures are not kept any longer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Forget {
    /// This one: it was left [`KEPT_FOR`] ago. Opened again, it has another number.
    One(u64),
    /// The owner is away: all but what they were in the middle of.
    Finished,
    All,
}

#[derive(Clone, Debug)]
pub enum Input {
    /// The key: a picture of this screen, please. Again while the layer is up, and it goes.
    Key(Take),
    /// The answer to [`Do::Look`]: why there may be no picture now, if there may be none.
    Looked(Option<String>),
    /// The picture of this number is in hand, or why not.
    Picture {
        number: u64,
        got: Result<(), String>,
    },
    /// `near` is how far from an edge, in points, a press still takes it.
    Press {
        at: Point,
        near: f32,
    },
    /// A drag began here, beside the picture: a new region, whatever lies there already.
    Draw(Point),
    /// `free` is Option held: the frame then follows the hand and no edge catches it.
    Drag {
        at: Point,
        free: bool,
    },
    Release {
        at: Point,
        free: bool,
    },
    /// The edges that were found in this picture.
    Edges {
        picture: u64,
        edges: Edges,
    },
    /// The pointer is here, without a button held, or on nothing that is on the picture.
    Hover(Option<Point>),
    /// What stands in the text field now: the comment, or the name looked for.
    Text(String),
    /// Letters while no text field is open: they go on in the comment that is shown, or else begin
    /// one on the whole screen. None at all if they come right after this, as with a paste.
    Letters(String),
    /// `held` is a key that repeats by itself.
    Enter {
        held: bool,
        at: Instant,
    },
    Escape,
    Backspace,
    Undo,
    Redo,
    /// Tab or an arrow: open the list, and in it go to the next one or the one before.
    Else {
        back: bool,
    },
    /// A click on a row of the list.
    Row(usize),
    OnlyClipboard,
    ForgetProgram,
    /// The layer is taken from the owner, who did not mean to leave: another program has the
    /// keyboard, the screens have changed, or the layer has stood too long.
    LostKeyboard,
    /// These screens are there now.
    OpenLast(Vec<(u32, Frame)>),
    /// The picture of the last letter once more, for somebody else, on the screens that are there now.
    TellAnother(Vec<(u32, Frame)>),
    /// Let go of pictures that are kept to be opened again.
    Forget(Forget),
    /// All who can be told by this one of the owner's targets now.
    People {
        target: usize,
        people: Vec<Person>,
    },
    /// Whether this picture has come onto the clipboard.
    Copied {
        picture: u64,
        done: bool,
    },
    /// What became of the letter about this picture, and when, as the person's clock says it.
    Sent {
        picture: u64,
        answer: Answer,
        at: String,
    },
    /// Whether the letter about this picture was opened by then. None where nobody could look.
    Opened {
        picture: u64,
        opened: Option<bool>,
        at: String,
    },
    /// It was asked for as often as [`next_look`] says.
    AskedEnough(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// Say whether something can be seen that must never be in a picture, on any screen, or whether
    /// nobody can tell: [`Input::Looked`], before anything else.
    Look,
    /// Take the picture of the screen in [`Flow::take`], under this number, and say when it is there:
    /// [`Input::Picture`].
    Catch(u64),
    /// Put the layer up on that screen.
    Show,
    /// The picture of this number is the one: it goes on the layer, and its edges are looked for.
    Hold(u64),
    /// Ask who can be told, now and as long as the layer is up: [`Input::People`].
    AskWho,
    /// Put the layer up on the screen in [`Flow::take`], with this picture from before.
    ShowLast(u64),
    Redraw,
    /// A new region has come to rest here.
    Landed(Rect),
    /// Open the field with this comment, and the keyboard in it.
    Edit {
        index: usize,
        text: String,
    },
    CloseEdit,
    /// Open the field that looks for a name, with the keyboard in it, and close it.
    Find,
    CloseFind,
    /// Put this part of the picture on the clipboard with the comments beside it, and keep the raw
    /// picture for a letter.
    Finish {
        crop: Rect,
        marks: Vec<Mark>,
    },
    /// Send this, now and without anybody waiting for it.
    Send {
        picture: u64,
        to: Person,
        text: String,
        data: Value,
    },
    /// The letter has arrived.
    Told(String),
    /// It has not, or nobody knows; why, and that the regions are still there. With the page that says
    /// what to do about it, if there is one.
    NotTold(String, Option<&'static str>),
    /// Ask whether the letter of this number was opened, as often as [`next_look`] says and as long as
    /// [`Flow::waits_for`] names it: [`Input::Opened`], and in the end [`Input::AskedEnough`].
    AskFor {
        picture: u64,
        target: usize,
        letter: String,
    },
    /// Nobody has opened it. Whether somebody else can be told the same: [`Input::TellAnother`].
    NotRead(String, bool),
    /// Take the layer away. Under which number its picture is kept, to be opened again.
    Leave {
        kept: Option<u64>,
    },
    /// Hold no picture any more that is not kept.
    LetGo,
    /// One short line, where it is in nobody's way.
    Say(String),
}

/// What is to be painted now.
pub struct View<'a> {
    pub state: &'a State,
    /// The outlines of the regions. Typing changes nothing on the picture.
    pub shapes: Vec<Shape>,
    /// The numbers, over everything on the picture; that of the active region is the last.
    pub tags: Vec<Tag>,
    /// What is darkened: nothing before the picture is there, then all but the regions.
    pub dimmed: Vec<Rect>,
    /// The places of all regions, in the order of their numbers. The active one is written, drawn
    /// or shown right now.
    pub regions: Vec<Rect>,
    pub active: Option<usize>,
    /// The region that is the whole screen.
    pub whole: Option<usize>,
    pub note: Option<Note<'a>>,
    /// None before the first region.
    pub button: Option<Button<'a>>,
}

/// A number on the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tag {
    pub number: usize,
    pub place: Rect,
    /// It has words, and they are not being written: a small sign says so. It stays when they are
    /// shown, or the number would become narrower and slip away from the pointer that shows them.
    pub signed: bool,
    pub active: bool,
}

/// The one comment that is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Note<'a> {
    pub index: usize,
    pub text: &'a str,
    /// It is in the text field; else the pointer only shows it.
    pub written: bool,
    pub place: place::Field,
}

/// The next step, always in the same place and never with the same look.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    /// Outlined: Enter does this first, and tells nobody yet.
    First(String),
    /// Filled: Enter does this.
    Go(String),
    /// Nothing to press.
    Wait(String),
}

pub struct Button<'a> {
    pub place: Rect,
    pub next: Next,
    /// What goes along beside the comments: this part of the picture, and the program in front.
    pub crop: Rect,
    pub program: Option<&'a str>,
    /// The name is hidden, but a region lies on the menu bar, which goes along with it.
    pub bar_names_it: bool,
    /// Whether there is anybody to choose from, and the names while the owner is choosing.
    pub can_choose: bool,
    pub list: Option<&'a List>,
}

enum Press {
    /// On nothing: a region begins once the mouse has moved, or, with a click, around what is
    /// there. `closes`: the click has closed a comment or the names, and does no more than that.
    Nothing {
        from: Point,
        closes: bool,
    },
    /// On a region or its edge; a click there opens its text.
    Region {
        from: Point,
        index: usize,
        part: Part,
        /// Where it was then.
        before: Rect,
        moved: bool,
    },
    Drawing {
        from: Point,
    },
    /// On the number of the whole screen, which cannot be moved.
    Whole(Point),
}

/// The button steps up for a region at most once in a take.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Home,
    /// While the region is still being drawn; it may turn back.
    Rising(f32),
    Up(f32),
}

/// What the button does where nobody is told: the choice for people, and the only one without agents.
pub const COPY: &str = "Copy as picture";
/// The same where nobody has written a word.
pub const COPY_BARE: &str = "Copy the bare picture";
/// What to do where a letter cannot leave this Mac.
pub const ANOTHER_MACHINE: &str = "https://github.com/Smitner-Studio/nark/blob/main/docs/tell-an-agent.md#another-machine-in-your-own-network";
/// So far, in points, the pointer may slip off what it shows.
const BESIDE: f32 = 6.0;

/// So many pictures are kept to be opened again: the last one, and one whose letter came back.
const KEPT: usize = 2;
/// And none of them for longer than this.
pub const KEPT_FOR: Duration = Duration::from_secs(10 * 60);

/// What a look at the screens was for.
enum Looks {
    Before(Take),
    /// What was not there a moment ago may be in the picture.
    After,
}

struct Kept {
    picture: u64,
    take: Take,
    board: Board,
    /// Neither copied, told nor left on purpose: it outlives a locked screen.
    unfinished: bool,
}

pub struct Flow {
    state: State,
    /// The question that is open.
    looks: Option<Looks>,
    take: Take,
    board: Board,
    picture: bool,
    /// Enter came before the picture did.
    hurry: bool,
    press: Option<Press>,
    /// The strong edges of the picture, as soon as they are found, and those that hold the frame
    /// in this drag.
    edges: Option<Edges>,
    held: Held,
    /// The region that was touched last; Backspace takes it away while nothing is written or shown.
    active: Option<usize>,
    /// The comment of the active region is in the text field.
    writing: bool,
    /// When Enter last ended a comment.
    ended: Option<Instant>,
    /// The region or number the pointer is on.
    pointed: Option<usize>,
    /// Its comment was closed under the pointer, and stays closed until the pointer has left.
    closed: Option<usize>,
    way: Way,
    /// The newest is the last.
    kept: Vec<Kept>,
    /// The number of the picture that is open.
    picture_number: u64,
    people: Vec<Person>,
    /// Who the button names. None is the clipboard alone.
    to: Option<Person>,
    /// The owner named them, so nobody else is suggested.
    chosen: bool,
    memory: Memory,
    /// Whether there is anybody to ask who could get the picture.
    can_send: bool,
    /// The entry, and the name on its list, that is offered while nobody was told before.
    first: Option<(usize, String)>,
    list: List,
    /// Letters on their way, with the number of the picture and whether it was copied as well.
    sending: Vec<(u64, Person, bool)>,
    /// The last letter, if there is more to say of it than that it was taken.
    told: Option<Told>,
    /// The latest picture of which an answer has come.
    answered: u64,
}

impl Flow {
    pub fn new(can_send: bool, first: Option<(usize, String)>, memory: Memory) -> Flow {
        let frame = Frame { width_px: 1, height_px: 1, scale: 1.0 };
        Flow {
            state: State::Waiting,
            looks: None,
            take: Take {
                screen: 0,
                frame,
                only: None,
                bar: 0.0,
                program: None,
                taken_at: String::new(),
            },
            board: Board::new(frame),
            picture: false,
            hurry: false,
            press: None,
            edges: None,
            held: Held::default(),
            active: None,
            writing: false,
            ended: None,
            pointed: None,
            closed: None,
            way: Way::Home,
            kept: Vec::new(),
            picture_number: 0,
            people: Vec::new(),
            to: None,
            chosen: false,
            memory,
            can_send,
            first,
            list: List::default(),
            sending: Vec::new(),
            told: None,
            answered: 0,
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn marks(&self) -> &[Mark] {
        self.board.marks()
    }

    pub fn frame(&self) -> &Frame {
        &self.take.frame
    }

    /// Of the picture that is open, or was last.
    pub fn take(&self) -> &Take {
        &self.take
    }

    /// The number of the picture that is open, or was last.
    pub fn picture(&self) -> u64 {
        self.picture_number
    }

    pub fn memory(&self) -> &Memory {
        &self.memory
    }

    /// The number of the picture that "Open the last one" opens.
    pub fn last(&self) -> Option<u64> {
        self.kept.last().map(|kept| kept.picture)
    }

    /// What is known of the last letter, in one line.
    pub fn last_letter(&self) -> Option<String> {
        self.told.as_ref().map(Told::line)
    }

    /// The picture whose letter is asked for by itself now, as often as [`next_look`] says.
    pub fn waits_for(&self) -> Option<u64> {
        let waits = |told: &&Told| told.number.is_some() && !told.is_over;
        self.told.as_ref().filter(waits).map(|told| told.picture)
    }

    /// The last letter, if somebody who opens the menu can still ask for it: its picture, its target
    /// and its number.
    pub fn asks_for(&self) -> Option<(u64, usize, &str)> {
        let told = self.told.as_ref()?;
        Some((told.picture, told.target, told.number.as_deref()?))
    }

    /// Whether nobody has read the last letter, and somebody else can still be told the same.
    pub fn can_tell_another(&self) -> bool {
        let unread = |told: &&Told| matches!(told.fate, Fate::NotReadBy(_) | Fate::Refused);
        self.told.as_ref().filter(unread).is_some_and(|told| self.keeps(told.picture))
    }

    pub fn is_sending(&self) -> bool {
        !self.sending.is_empty()
    }

    /// Whether this picture can still be asked for.
    pub fn keeps(&self, picture: u64) -> bool {
        self.kept.iter().any(|kept| kept.picture == picture)
    }

    pub fn view(&self) -> View<'_> {
        let (marks, frame) = (self.marks(), self.frame());
        let note = self.note();
        let active = match self.press {
            // A region that is being drawn is the active one already.
            Some(Press::Drawing { .. }) => self.count().checked_sub(1),
            Some(Press::Region { index, moved: true, .. }) => Some(index),
            _ => note.as_ref().map(|note| note.index),
        };
        let drawing = matches!(self.press, Some(Press::Drawing { .. }));
        let regions: Vec<(Rect, bool)> = marks
            .iter()
            .enumerate()
            .take(self.count() - usize::from(drawing))
            .filter_map(|(index, mark)| {
                let is_open = note.as_ref().is_some_and(|n| n.index == index && n.written);
                Some((regions::place(mark)?, !regions::comment(mark)?.is_empty() && !is_open))
            })
            .collect();
        let places = place::tags(&regions, frame).into_iter().zip(&regions).enumerate();
        let mut tags: Vec<Tag> = places
            .map(|(index, (place, (_, signed)))| Tag {
                number: index + 1,
                place,
                signed: *signed,
                active: active == Some(index),
            })
            .collect();
        tags.sort_by_key(|tag| tag.active);
        View {
            state: &self.state,
            shapes: marks::shapes_on_screen(marks, frame, active),
            tags,
            dimmed: if self.picture { regions::dimmed(marks, frame) } else { Vec::new() },
            regions: marks.iter().filter_map(regions::place).collect(),
            active,
            whole: self.whole(),
            note,
            button: self.button(),
        }
    }

    fn whole(&self) -> Option<usize> {
        let is_whole = |r: Rect| regions::is_whole(r, self.frame());
        self.marks().iter().position(|mark| regions::place(mark).is_some_and(is_whole))
    }

    /// The comment that is written, or else the one under the pointer. A pointer that passes by
    /// never closes what is written.
    fn note(&self) -> Option<Note<'_>> {
        let index = match self.press {
            // Between the two halves of a click nothing blinks.
            Some(Press::Region { index, moved: false, .. }) => Some(index),
            Some(_) => None,
            None if self.writing => self.active,
            None if self.state == State::Open => self.pointed,
            None => None,
        }?;
        let mark = self.marks().get(index)?;
        let (region, text) = (regions::place(mark)?, regions::comment(mark)?);
        let button = self.button_place();
        let place = if self.whole() == Some(index) {
            place::field_for_all(&button)
        } else {
            let bare = |mark: &Mark| regions::place(mark).map(|region| (region, false));
            let regions: Vec<_> = self.marks().iter().filter_map(bare).collect();
            let tag = place::tags(&regions, self.frame())[index];
            place::field(&region, &tag, &button, self.frame())
        };
        Some(Note { index, text, written: self.writing, place })
    }

    /// Whether the picture is wanted for itself: no word is written, so nothing is drawn on it, nothing
    /// stands around what was marked, and nobody is told of it by Enter alone. In a practice it is the
    /// marks that are looked at.
    fn is_bare(&self) -> bool {
        self.take.only.is_none() && regions::are_wordless(self.marks())
    }

    /// What a picture of this moment would show, as long as it is wanted for itself: to be copied before
    /// anybody says that they are done. None while the hand is still at it.
    pub fn bare(&self) -> Option<Rect> {
        self.crop().filter(|_| self.is_bare() && self.press.is_none())
    }

    /// Who is told by the next Enter. Without a word it is only somebody whom the owner has named for
    /// this picture.
    fn told_next(&self) -> Option<&Person> {
        self.to.as_ref().filter(|_| self.chosen || !self.is_bare())
    }

    /// What goes along, once there is a region. Without the name of the program, the menu bar that
    /// says it stays out as well.
    fn crop(&self) -> Option<Rect> {
        let around = if self.is_bare() {
            marks::bare_frame_of(self.marks(), self.frame())?
        } else {
            regions::around(self.marks(), self.frame())?
        };
        Some(match self.take {
            Take { only: Some(only), .. } => only,
            Take { program: None, bar, .. } => {
                regions::without_bar(around, self.marks(), bar, self.frame())
            }
            _ => around,
        })
    }

    fn may_send(&self) -> bool {
        self.can_send && self.take.only.is_none()
    }

    fn button_place(&self) -> Rect {
        let top = match self.way {
            Way::Home => None,
            Way::Rising(top) | Way::Up(top) => Some(top),
        };
        place::button(top, self.frame())
    }

    fn button(&self) -> Option<Button<'_>> {
        let place = self.button_place();
        let drawing = usize::from(matches!(self.press, Some(Press::Drawing { .. })));
        let dragged = match self.press {
            Some(Press::Drawing { .. }) => self.marks().last(),
            Some(Press::Region { index, moved: true, .. }) => self.marks().get(index),
            _ => None,
        };
        // Where it cannot step up any more it is gone for as long as the drag needs the place.
        let is_in_the_way =
            dragged.and_then(regions::place).is_some_and(|region| place::meet(&region, &place));
        if self.count() == drawing || is_in_the_way {
            return None;
        }
        Some(Button {
            place,
            next: self.next(),
            crop: self.crop()?,
            program: self.take.program.as_deref(),
            bar_names_it: self.take.program.is_none()
                && self.take.only.is_none()
                && regions::is_on_bar(self.marks(), self.take.bar),
            can_choose: self.may_send(),
            list: (self.state == State::Choosing).then_some(&self.list),
        })
    }

    /// Up for a region that has come under the button, but only once.
    fn step_up(&mut self, index: usize) {
        if let Way::Up(_) = self.way {
            return;
        }
        let region = self.marks().get(index).and_then(regions::place);
        let region = region.filter(|region| !regions::is_whole(*region, self.frame()));
        let over = region.and_then(|region| place::button_over(&region, self.frame()));
        self.way = over.map_or(Way::Home, Way::Rising);
    }

    fn next(&self) -> Next {
        match (&self.state, self.active) {
            (State::Choosing, _) => Next::First(match self.list.picked() {
                Some(person) => format!("Take {}", self.list.name(person)),
                None => COPY.into(),
            }),
            _ if self.hurry => Next::Wait("The picture is coming".into()),
            (_, Some(index)) if self.writing => Next::First(format!("Done with {}", index + 1)),
            _ => Next::Go(match self.told_next() {
                Some(person) => format!("Tell {}", person.name_among(&self.people)),
                None if self.is_bare() => COPY_BARE.into(),
                None => COPY.into(),
            }),
        }
    }

    /// Name the likeliest. Never while Enter would already tell them: it may be on its way.
    fn suggest(&mut self) {
        let ready = !self.writing && self.count() > 0;
        if self.may_send() && !self.chosen && !ready {
            self.to = self.likeliest();
        }
    }

    /// Who was told last or, while nobody ever was, the owner's first contact. None if they are not
    /// there: nobody else is guessed in their place.
    fn likeliest(&self) -> Option<Person> {
        if !self.memory.is_empty() {
            return self.memory.likeliest(&self.people);
        }
        let (target, name) = self.first.as_ref()?;
        let is_first = |p: &&Person| p.reachable && p.target == *target && p.name == *name;
        let mut first = self.people.iter().filter(is_first);
        // Of two with that name neither is guessed.
        first.next().filter(|_| first.next().is_none()).cloned()
    }

    pub fn on(&mut self, input: Input) -> Vec<Do> {
        // These come at any time.
        match input {
            Input::Looked(why_not) => return self.looked(why_not),
            Input::Picture { number, got } => return self.pictured(number, got),
            Input::People { target, people } => return self.people(target, people),
            Input::Copied { picture, done } => return self.copied(picture, done),
            Input::Sent { picture, answer, at } => return self.sent(picture, answer, at),
            Input::Opened { picture, opened, at } => return self.opened(picture, opened, at),
            Input::AskedEnough(picture) => return self.asked_enough(picture),
            Input::Forget(which) => {
                self.kept.retain(|kept| match which {
                    Forget::One(picture) => kept.picture != picture,
                    Forget::Finished => kept.unfinished,
                    Forget::All => false,
                });
                // Nobody looks at a locked screen. Whoever opens the menu later asks for the letter.
                if let Some(told) = &mut self.told
                    && !matches!(which, Forget::One(_))
                {
                    told.is_over = true;
                }
                return vec![Do::LetGo];
            }
            Input::Edges { picture, edges } => {
                // Those of a picture from before are worth nothing.
                if picture == self.picture_number && self.state != State::Waiting {
                    self.edges = Some(edges);
                }
                return Vec::new();
            }
            _ => {}
        }
        match self.state {
            State::Waiting => self.waiting(input),
            State::Open => self.open(input),
            State::Choosing => self.choosing(input),
        }
    }

    fn waiting(&mut self, input: Input) -> Vec<Do> {
        match input {
            // Of the screen nothing is in it, so there is nothing to look for.
            Input::Key(take) if take.only.is_some() => self.start(take),
            Input::Key(take) => {
                self.looks = Some(Looks::Before(take));
                vec![Do::Look]
            }
            Input::OpenLast(screens) => {
                // In another size its regions would lie elsewhere.
                let is_there =
                    |kept: &mut Kept| screens.contains(&(kept.take.screen, kept.take.frame));
                if self.kept.is_empty() {
                    return Vec::new();
                }
                let Some(kept) = self.kept.pop_if(is_there) else {
                    let why = "The screen of the last one is not there now, or has another size.";
                    return vec![Do::Say(why.into())];
                };
                self.board = Board::new(kept.take.frame);
                self.take = kept.take;
                self.begin(true);
                self.board = kept.board;
                self.active = self.count().checked_sub(1);
                let mut to_do = vec![Do::ShowLast(kept.picture), Do::Redraw];
                to_do.extend(self.can_send.then_some(Do::AskWho));
                to_do
            }
            Input::TellAnother(screens) => {
                let of_letter =
                    |kept: &Kept| self.told.as_ref().is_some_and(|t| t.picture == kept.picture);
                let Some(at) = self.kept.iter().position(of_letter) else { return Vec::new() };
                let kept = self.kept.remove(at);
                self.kept.push(kept);
                let mut to_do = self.waiting(Input::OpenLast(screens));
                if self.state == State::Open {
                    to_do.extend(self.open(Input::Else { back: false }));
                }
                to_do
            }
            _ => Vec::new(),
        }
    }

    fn looked(&mut self, why_not: Option<String>) -> Vec<Do> {
        match (self.looks.take(), why_not) {
            (None, _) => Vec::new(),
            (Some(Looks::Before(_)), Some(why)) => vec![Do::Say(why)],
            (Some(Looks::Before(take)), None) => self.start(take),
            (Some(Looks::After), Some(why)) => {
                self.without_picture(format!("{why} The one just taken is thrown away."))
            }
            (Some(Looks::After), None) => {
                self.picture = true;
                let mut to_do = vec![Do::Hold(self.picture_number)];
                to_do.extend(if self.hurry { self.finish() } else { vec![Do::Redraw] });
                to_do
            }
        }
    }

    /// The picture first: what is under the pointer may be gone in a moment.
    fn start(&mut self, take: Take) -> Vec<Do> {
        self.board = Board::within(take.only.unwrap_or(take.frame.bounds()), take.frame);
        self.take = take;
        self.begin(false);
        let mut to_do = vec![Do::Catch(self.picture_number), Do::Show, Do::Redraw];
        to_do.extend(self.may_send().then_some(Do::AskWho));
        to_do
    }

    fn pictured(&mut self, number: u64, got: Result<(), String>) -> Vec<Do> {
        // One that comes late, after the layer has gone or at the next one, is nobody's.
        if number != self.picture_number || self.state == State::Waiting || self.picture {
            return vec![Do::LetGo];
        }
        match got {
            Ok(()) => {
                self.looks = Some(Looks::After);
                if self.take.only.is_some() { self.looked(None) } else { vec![Do::Look] }
            }
            Err(why) => self.without_picture(format!("No picture: {why}.")),
        }
    }

    /// Without a picture the regions are worth nothing.
    fn without_picture(&mut self, why: String) -> Vec<Do> {
        let mut to_do = vec![match self.state {
            State::Choosing => Do::CloseFind,
            _ => Do::CloseEdit,
        }];
        self.rest();
        self.state = State::Waiting;
        to_do.extend([Do::Leave { kept: None }, Do::Say(why)]);
        to_do
    }

    fn begin(&mut self, picture: bool) {
        self.rest();
        self.picture_number += 1;
        self.edges = None;
        self.state = State::Open;
        self.picture = picture;
        self.chosen = false;
        self.to = None;
        self.suggest();
    }

    /// Nothing is under way any more.
    fn rest(&mut self) {
        self.hurry = false;
        self.press = None;
        self.active = None;
        self.writing = false;
        self.ended = None;
        self.pointed = None;
        self.closed = None;
        self.way = Way::Home;
    }

    fn open(&mut self, input: Input) -> Vec<Do> {
        // A hand is on the mouse, and what it draws is not there yet: nothing is sent, chosen or
        // written before it lets go.
        let too_soon = matches!(
            input,
            Input::Enter { .. }
                | Input::Else { .. }
                | Input::Letters(_)
                | Input::OnlyClipboard
                | Input::ForgetProgram
        );
        if too_soon && self.press.is_some() {
            return Vec::new();
        }
        match input {
            Input::Hover(at) => return self.point(at),
            Input::Drag { at, free } => return self.drag(at, free),
            Input::Release { at, free } => return self.release(at, free),
            _ => self.hurry = false,
        }
        match input {
            Input::Press { at, near } => {
                let closes = self.writing;
                self.held = Held::default();
                let mut to_do = self.close_text();
                (self.pointed, self.closed) = (None, None);
                let on_tag = self.tag_at(at);
                let of_tag = |index| marks::Pick { index, part: marks::Part::Whole };
                self.press = Some(match on_tag.map(of_tag).or_else(|| self.pick(at, near)) {
                    Some(pick) if self.whole() == Some(pick.index) => Press::Whole(at),
                    Some(pick) => {
                        let before = self.marks().get(pick.index).and_then(regions::place);
                        let (index, part) = (pick.index, pick.part);
                        self.board.begin_move(pick, at);
                        let before = before.unwrap_or_default();
                        Press::Region { from: at, index, part, before, moved: false }
                    }
                    None => Press::Nothing { from: at, closes },
                });
                to_do.push(Do::Redraw);
                to_do
            }
            Input::Draw(at) => {
                let mut to_do = self.close_text();
                (self.pointed, self.closed, self.held) = (None, None, Held::default());
                self.press = Some(Press::Nothing { from: at, closes: true });
                to_do.push(Do::Redraw);
                to_do
            }
            Input::Text(text) => {
                let Some(index) = self.active.filter(|_| self.writing) else { return Vec::new() };
                self.board.set_text(index, text.clone());
                let kept = regions::comment(&self.marks()[index]).unwrap_or_default();
                if kept == text {
                    return vec![Do::Redraw];
                }
                // One always sees what the comment holds, and not what was left out of it.
                vec![Do::Edit { index, text: kept.to_owned() }]
            }
            Input::Enter { held: false, at } if self.writing => {
                self.ended = Some(at);
                // Nothing opens by itself now, wherever the pointer happens to lie.
                self.closed = self.pointed.take().or(self.active);
                self.close_text()
            }
            Input::Enter { held: false, at } => {
                let since = |ended| at.saturating_duration_since(ended);
                if self.ended.is_some_and(|ended| since(ended) < NOT_TWICE) {
                    return Vec::new();
                }
                self.finish()
            }
            Input::Backspace if !self.writing => {
                if let Some(Press::Drawing { .. }) = self.let_go() {
                    self.board.cancel();
                } else if let Some(index) = self.pointed.or(self.active) {
                    self.board.delete(index);
                    self.active = self.count().checked_sub(1).map(|last| index.min(last));
                    (self.pointed, self.closed) = (None, None);
                }
                vec![Do::Redraw]
            }
            Input::Undo => self.step(true),
            Input::Redo => self.step(false),
            // While a comment is written its letters are its own, and Tab does nothing.
            Input::Else { .. } if !self.writing => self.choose(),
            Input::Letters(letters) if !self.writing => self.go_on(&letters),
            Input::OnlyClipboard if self.count() > 0 => {
                self.to = None;
                let mut to_do = self.close_text();
                to_do.extend(self.finish());
                to_do
            }
            Input::ForgetProgram => {
                self.take.program = None;
                vec![Do::Redraw]
            }
            Input::Escape | Input::LostKeyboard | Input::Key(_) => {
                let unfinished = matches!(input, Input::LostKeyboard);
                let mut to_do = self.close_text();
                to_do.extend(self.leave(unfinished));
                to_do
            }
            _ => Vec::new(),
        }
    }

    /// Which region is meant here: the whole screen never is, or nothing on it could be marked.
    fn pick(&self, at: Point, near: f32) -> Option<marks::Pick> {
        self.board.pick(at, near).filter(|pick| Some(pick.index) != self.whole())
    }

    /// The number under this place, the uppermost first.
    fn tag_at(&self, at: Point) -> Option<usize> {
        let tags = self.view().tags;
        tags.iter().rev().find(|tag| tag.place.contains(at)).map(|tag| tag.number - 1)
    }

    /// Go on in the comment that is shown, or else in the one on the whole screen, which is made as
    /// any region is, so that it can be undone and taken away as any.
    fn go_on(&mut self, letters: &str) -> Vec<Do> {
        let there = self.note().map(|note| note.index).or_else(|| self.whole());
        self.press = None;
        let made = || {
            self.board.begin_region(Point::default());
            self.board.drag(marks::point(self.take.frame.width(), self.take.frame.height()));
            self.board.end().then(|| self.board.marks().len() - 1)
        };
        let Some(index) = there.or_else(made) else { return Vec::new() };
        let mut text = regions::comment(&self.marks()[index]).unwrap_or_default().to_owned();
        if !text.is_empty() && !text.ends_with(char::is_whitespace) {
            text.push(' ');
        }
        text += letters;
        self.board.set_text(index, text);
        let edit = self.open_text(index);
        edit.into_iter().chain([Do::Redraw]).collect()
    }

    /// What was closed under the pointer opens again at its number, or once the pointer has been
    /// elsewhere.
    fn point(&mut self, at: Option<Point>) -> Vec<Do> {
        let before = self.pointed;
        let tag = at.and_then(|at| self.tag_at(at));
        let region = at.and_then(|at| self.pick(at, 0.0)).map(|pick| pick.index);
        if region != self.closed {
            self.closed = None;
        }
        let region = region.filter(|_| self.closed.is_none());
        let keeps = |index: &usize| at.is_some_and(|at| self.is_beside(*index, at, tag.is_some()));
        self.pointed = before.filter(keeps).or(tag).or(region);
        if before == self.pointed { Vec::new() } else { vec![Do::Redraw] }
    }

    /// Just outside the number of a region, or outside the region itself where no other number lies.
    /// What is shown stays there, whatever else begins, so that a hand that is not quite still does
    /// not go to and fro between two.
    fn is_beside(&self, index: usize, at: Point, on_number: bool) -> bool {
        let beside = |place: Rect| {
            let far = place.distance(at);
            far > 0.0 && far <= BESIDE
        };
        let region = self.marks().get(index).and_then(regions::place);
        let region = region.filter(|_| self.whole() != Some(index) && !on_number);
        let tags = self.view().tags;
        let tag = tags.iter().find(|tag| tag.number == index + 1).map(|tag| tag.place);
        region.is_some_and(beside) || tag.is_some_and(beside)
    }

    fn drag(&mut self, at: Point, free: bool) -> Vec<Do> {
        match &mut self.press {
            None => return Vec::new(),
            Some(Press::Nothing { from, .. }) => {
                let from = *from;
                if from.distance(at) < CLICK || self.take.is_outside(from) {
                    return Vec::new();
                }
                self.board.begin_region(from);
                self.press = Some(Press::Drawing { from });
            }
            Some(Press::Region { from, index, moved, .. }) => {
                *moved |= from.distance(at) >= CLICK;
                if !*moved {
                    return Vec::new();
                }
                self.active = Some(*index);
            }
            Some(Press::Whole(from)) => {
                let from = *from;
                if from.distance(at) >= CLICK {
                    self.press = Some(Press::Nothing { from, closes: true });
                }
                return Vec::new();
            }
            Some(Press::Drawing { .. }) => {}
        }
        let at = self.caught(at, free);
        self.board.drag(at);
        let index = match self.press {
            Some(Press::Region { index, .. }) => Some(index),
            _ => self.count().checked_sub(1),
        };
        index.into_iter().for_each(|index| self.step_up(index));
        vec![Do::Redraw]
    }

    /// Where the hand would have to be for the sides of the frame to lie on the edges near them.
    fn caught(&mut self, at: Point, free: bool) -> Point {
        let before = std::mem::take(&mut self.held);
        let Some(edges) = self.edges.as_ref().filter(|_| !free) else { return at };
        let sign = |v: f32| if v < 0.0 { -1 } else { 1 };
        let (rect, moving) = match self.press {
            Some(Press::Drawing { from }) => {
                let moving = Moving { x: sign(at.x - from.x), y: sign(at.y - from.y) };
                (Rect::between(from, at), moving)
            }
            // Moved as a whole it is not caught, only by a side or a corner.
            Some(Press::Region { from, part: Part::Edge { x, y }, before: r, .. }) => {
                let by = at - from;
                let side = |sign: i8, low: f32, long: f32, by: f32| match sign {
                    -1 => (low + by, low + long),
                    1 => (low, low + long + by),
                    _ => (low, low + long),
                };
                let ((left, right), (top, bottom)) =
                    (side(x, r.x, r.width, by.x), side(y, r.y, r.height, by.y));
                // Pulled past its other side, it has no side that could be caught.
                if left >= right || top >= bottom {
                    return at;
                }
                (Rect::between(point(left, top), point(right, bottom)), Moving { x, y })
            }
            _ => return at,
        };
        let (caught, held) = edges.catch(rect, moving, before);
        self.held = held;
        let along = |sign: i8, was: (f32, f32), is: (f32, f32)| match sign {
            -1 => is.0 - was.0,
            1 => is.0 + is.1 - was.0 - was.1,
            _ => 0.0,
        };
        at + point(
            along(moving.x, (rect.x, rect.width), (caught.x, caught.width)),
            along(moving.y, (rect.y, rect.height), (caught.y, caught.height)),
        )
    }

    fn release(&mut self, at: Point, free: bool) -> Vec<Do> {
        let mut to_do = self.drag(at, free);
        if let Way::Rising(top) = self.way {
            self.way = Way::Up(top);
        }
        match self.press.take() {
            Some(Press::Drawing { from }) => {
                // One too small to be meant is dropped by the board; it was a click all the same.
                let more = if self.board.end() { self.landed() } else { self.click(from) };
                to_do.extend(more);
            }
            Some(Press::Region { index, moved: false, .. }) => {
                self.board.cancel();
                to_do.extend(self.open_text(index));
            }
            Some(Press::Region { index, .. }) => {
                self.board.end();
                (self.active, self.closed) = (Some(index), Some(index));
            }
            Some(Press::Whole(_)) => {
                let whole = self.whole();
                to_do.extend(whole.and_then(|index| self.open_text(index)));
            }
            Some(Press::Nothing { from, closes: false }) => to_do.extend(self.click(from)),
            Some(Press::Nothing { .. }) | None => {}
        }
        to_do.push(Do::Redraw);
        to_do
    }

    /// The last region is new.
    fn landed(&mut self) -> Vec<Do> {
        let Some(last) = self.count().checked_sub(1) else { return Vec::new() };
        let place = regions::place(&self.marks()[last]);
        place.map(Do::Landed).into_iter().chain(self.open_text(last)).collect()
    }

    /// A region around what is under the pointer. It is made as with a drag, so all that follows is
    /// the same.
    fn click(&mut self, at: Point) -> Vec<Do> {
        if self.take.is_outside(at) {
            return Vec::new();
        }
        let found = self.edges.as_ref().and_then(|edges| edges.box_at(at));
        let r = place::clicked(found, at, self.frame());
        self.board.begin_region(point(r.x, r.y));
        self.board.drag(point(r.x + r.width, r.y + r.height));
        if !self.board.end() {
            return Vec::new();
        }
        self.count().checked_sub(1).into_iter().for_each(|index| self.step_up(index));
        if let Way::Rising(top) = self.way {
            self.way = Way::Up(top);
        }
        self.landed()
    }

    fn open_text(&mut self, index: usize) -> Option<Do> {
        let text = regions::comment(self.marks().get(index)?)?.to_owned();
        self.active = Some(index);
        self.writing = true;
        self.suggest();
        Some(Do::Edit { index, text })
    }

    fn close_text(&mut self) -> Vec<Do> {
        self.board.end_text();
        if std::mem::take(&mut self.writing) { vec![Do::CloseEdit, Do::Redraw] } else { Vec::new() }
    }

    /// The mouse draws and moves nothing any more, and a button that was on its way up for it comes
    /// back.
    fn let_go(&mut self) -> Option<Press> {
        if let Way::Rising(_) = self.way {
            self.way = Way::Home;
        }
        self.press.take()
    }

    /// One step back or forward. The field stays open if its region is still there: what was
    /// typed into it is one step.
    fn step(&mut self, back: bool) -> Vec<Do> {
        let writing = self.writing;
        let mut to_do = self.close_text();
        self.let_go();
        (self.pointed, self.closed) = (None, None);
        if back {
            self.board.undo()
        } else {
            self.board.redo()
        };
        let there = self.active.filter(|index| *index < self.count());
        match there {
            Some(index) if writing => to_do.extend(self.open_text(index)),
            _ => self.active = there.or(self.count().checked_sub(1)),
        }
        to_do.push(Do::Redraw);
        to_do
    }

    fn choose(&mut self) -> Vec<Do> {
        if !self.may_send() || self.count() == 0 {
            return Vec::new();
        }
        self.list = List::open(&self.people, self.to.clone());
        self.state = State::Choosing;
        vec![Do::Find, Do::Redraw]
    }

    fn choosing(&mut self, input: Input) -> Vec<Do> {
        match input {
            Input::Text(text) => self.list.look_for(&text),
            Input::Else { back } => self.list.step(!back),
            Input::Enter { held: false, at } => {
                // It names somebody; whoever presses twice does not tell them yet.
                self.ended = Some(at);
                return self.chose();
            }
            Input::Row(row) => {
                return if self.list.pick(row) { self.chose() } else { Vec::new() };
            }
            Input::ForgetProgram => self.take.program = None,
            Input::Escape | Input::Undo => return self.close_list(),
            Input::Press { .. } | Input::Draw(_) => {
                let mut to_do = self.close_list();
                to_do.extend(self.open(input));
                if let Some(Press::Nothing { closes, .. }) = &mut self.press {
                    *closes = true;
                }
                return to_do;
            }
            Input::LostKeyboard | Input::Key(_) => {
                let unfinished = matches!(input, Input::LostKeyboard);
                let mut to_do = self.close_list();
                to_do.extend(self.leave(unfinished));
                return to_do;
            }
            _ => return Vec::new(),
        }
        vec![Do::Redraw]
    }

    fn chose(&mut self) -> Vec<Do> {
        self.to = self.list.picked().cloned();
        self.chosen = true;
        self.close_list()
    }

    fn close_list(&mut self) -> Vec<Do> {
        self.state = State::Open;
        vec![Do::CloseFind, Do::Redraw]
    }

    fn count(&self) -> usize {
        self.board.marks().len()
    }

    /// Do what the button says.
    fn finish(&mut self) -> Vec<Do> {
        let Some(crop) = self.crop() else {
            return self.leave(false);
        };
        self.hurry = !self.picture;
        if self.hurry {
            return vec![Do::Redraw];
        }
        let marks = self.marks().to_vec();
        let (text, data) = (letter(&marks, crop, self.frame()), data(&self.take, &marks, crop));
        let drawn = if self.is_bare() { Vec::new() } else { marks };
        let mut to_do = vec![Do::Finish { crop, marks: drawn }];
        if let Some(to) = self.told_next().cloned() {
            let picture = self.picture_number;
            self.sending.push((picture, to.clone(), false));
            // Whatever is said by itself from now on would be taken for a word about this one.
            if let Some(told) = &mut self.told {
                told.is_over = true;
            }
            to_do.push(Do::Send { picture, to, text, data });
        }
        to_do.extend(self.leave(false));
        to_do
    }

    /// Nothing is said of a copy before it is there to be pasted.
    fn copied(&mut self, picture: u64, done: bool) -> Vec<Do> {
        if !done {
            return vec![Do::Say("The picture could not be put on the clipboard.".into())];
        }
        match self.sending.iter_mut().find(|(number, ..)| *number == picture) {
            // Whoever is told: both are said at once.
            Some((_, _, copied)) => {
                *copied = true;
                Vec::new()
            }
            None => vec![Do::Say("Copied as one picture".into())],
        }
    }

    fn people(&mut self, target: usize, people: Vec<Person>) -> Vec<Do> {
        self.people.retain(|person| person.target != target);
        self.people.extend(people);
        // One target may answer long after another, and no name then jumps to another place.
        self.people.sort_by_key(|person| (!person.reachable, person.target));
        if self.state == State::Waiting {
            return Vec::new();
        }
        if self.state == State::Choosing {
            self.list.refresh(&self.people);
        }
        // Somebody who is gone gets nothing, whatever the button said a moment ago.
        if self.to.as_ref().is_some_and(|to| !self.people.contains(to)) {
            // In the place of somebody who was chosen, nobody else is offered.
            self.to = None;
        }
        self.suggest();
        vec![Do::Redraw]
    }

    /// The owner may be anywhere by now, even at the next picture.
    fn sent(&mut self, picture: u64, answer: Answer, at: String) -> Vec<Do> {
        let Some(place) = self.sending.iter().position(|(number, ..)| *number == picture) else {
            return Vec::new();
        };
        let (_, person, copied) = self.sending.remove(place);
        let name = person.name_among(&self.people);
        let page = matches!(answer, Answer::KeptIn(_)).then_some(ANOTHER_MACHINE);
        let (fate, number) = match &answer {
            Answer::Taken => (Fate::Taken, None),
            Answer::TakenAs(number) => (Fate::Taken, Some(number.clone())),
            Answer::Unsure => (Fate::Unsure, None),
            Answer::Refused(_) | Answer::KeptIn(_) => (Fate::Refused, None),
        };
        // An answer may come when a later letter is on its way, or has its own already.
        let is_on_its_way = self.sending.iter().any(|(later, ..)| *later > picture);
        let is_last = !is_on_its_way && picture > self.answered;
        self.answered = self.answered.max(picture);
        if is_last {
            let (target, name, number) = (person.target, name.clone(), number.clone());
            let told = Told { picture, target, name, at, number, fate, is_over: false };
            self.told = (answer != Answer::Taken).then_some(told);
        }
        let why = match answer {
            Answer::Taken | Answer::TakenAs(_) => {
                self.memory.remember(&person);
                let copied = if copied { ", and copied as picture" } else { "" };
                let mut to_do = vec![Do::Told(format!("Told {name}{copied}"))];
                let target = person.target;
                let ask = number.filter(|_| is_last);
                to_do.extend(ask.map(|letter| Do::AskFor { picture, target, letter }));
                return to_do;
            }
            Answer::Unsure => {
                format!("Nobody can say whether {name} was told. Look before you try again.")
            }
            Answer::Refused(why) => format!("{name} was not told: {why}."),
            Answer::KeptIn(why) => format!(
                "{name} was not told: {why}. macOS may keep Nark's commands out of your own network."
            ),
        };
        // It goes to the top, so that "Open the last one" opens this one.
        let Some(at) = self.kept.iter().position(|kept| kept.picture == picture) else {
            return vec![Do::NotTold(why, page)];
        };
        let kept = self.kept.remove(at);
        self.kept.push(Kept { unfinished: true, ..kept });
        vec![Do::NotTold(format!("{why} Nothing is lost: Open the Last One."), page)]
    }

    fn opened(&mut self, picture: u64, opened: Option<bool>, at: String) -> Vec<Do> {
        let asked = |told: &&mut Told| told.picture == picture && told.number.is_some();
        let Some(told) = self.told.as_mut().filter(asked) else { return Vec::new() };
        match opened {
            Some(true) => {
                (told.fate, told.number) = (Fate::ReadBy(at), None);
                if !told.is_over {
                    return vec![Do::Say(format!("{} has read it", told.name))];
                }
            }
            Some(false) => told.fate = Fate::NotReadBy(at),
            // What is known stays true, and the next one who asks may find out more.
            None => {}
        }
        Vec::new()
    }

    fn asked_enough(&mut self, picture: u64) -> Vec<Do> {
        if self.waits_for() != Some(picture) {
            return Vec::new();
        }
        let is_kept = self.keeps(picture);
        let Some(told) = &mut self.told else { return Vec::new() };
        told.is_over = true;
        match told.fate {
            Fate::NotReadBy(_) => {
                vec![Do::NotRead(format!("{} has not read it yet", told.name), is_kept)]
            }
            _ => Vec::new(),
        }
    }

    /// The layer goes; regions stay for "Open the last one". Whoever did not mean to leave hears it.
    fn leave(&mut self, unfinished: bool) -> Vec<Do> {
        self.board.cancel();
        self.rest();
        self.state = State::Waiting;
        if self.count() == 0 || !self.picture || self.take.only.is_some() {
            return vec![Do::Leave { kept: None }];
        }
        let picture = self.picture_number;
        let board = std::mem::replace(&mut self.board, Board::new(self.take.frame));
        self.kept.push(Kept { picture, take: self.take.clone(), board, unfinished });
        while self.kept.len() > KEPT {
            // One whose letter is on its way may be needed once more.
            let on_its_way =
                |k: &Kept| self.sending.iter().any(|(number, ..)| *number == k.picture);
            let oldest = self.kept.iter().position(|kept| !on_its_way(kept)).unwrap_or(0);
            self.kept.remove(oldest);
        }
        let mut to_do = vec![Do::Leave { kept: Some(picture) }];
        if unfinished {
            to_do.push(Do::Say("Put aside, nothing is lost: Open the Last One.".into()));
        }
        to_do
    }
}
