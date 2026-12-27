//! What lies over the output, and the hand on it: the mouse and the keys go to the flow, and what
//! it says stands on the screen is painted.

mod words;

use crate::brush::Brush;
use crate::clipboard::Bare;
use crate::door::Knocks;
use crate::field::Field;
use crate::layer;
use crate::learning;
use crate::moves::{self, Moves};
use crate::screen::{Seen, Shot};
use crate::spans;
use agents::{Person, Target};
use flow::place::{self, BUTTON_HIGH};
use flow::{Do, Flow, Input, State, Take};
use gpui::{
    App, Context, CursorStyle, ElementInputHandler, FocusHandle, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, RenderImage, Window, canvas, div,
    prelude::*,
};
use marks::edges::Edges;
use marks::{Mark, Picture, Point, Rect, point};
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// How far from an edge, in points, a press still takes it.
const NEAR: f32 = 8.0;
/// A press on the button that moves so far, in points, is a drag.
const A_DRAG: f32 = 4.0;
/// So long the desk may take to say on which screen the layer is. Nothing is seen of it before, and it has
/// the keyboard.
const TOO_LONG: Duration = Duration::from_secs(2);
/// The list of agents is asked for again while the layer is up.
const ASK_AGAIN: Duration = Duration::from_secs(30);

/// It is there longer than the window: what becomes of a letter is its to say.
pub type Shared = Rc<RefCell<Flow>>;

pub enum End {
    Finished(Box<Made>),
    /// The person went away without a picture.
    Left,
}

/// What a person has made.
pub struct Made {
    /// The screen it was made on.
    pub picture: Arc<Picture>,
    pub crop: Rect,
    /// What is drawn on it: nothing where nobody has written a word.
    pub marks: Vec<Mark>,
    /// Who is told, and what, and the same as data.
    pub letter: Option<(Person, String, Value)>,
    /// When the last key or button came.
    pub ended: Instant,
}

pub type Ends = Sender<Result<End, String>>;

/// Where the mouse went down, if not on the picture.
#[derive(Clone, Copy)]
enum Held {
    /// On the button, until it is known what that becomes.
    Button(Point),
    Names,
    /// In the words, and what it passes is chosen.
    Words,
}

/// The screen that is marked, and the same as GPUI takes it.
pub struct Sight {
    pub picture: Arc<Picture>,
    image: Arc<RenderImage>,
}

impl Sight {
    pub fn of(picture: Picture) -> Sight {
        let (frame, mut pixels) = (picture.frame(), picture.rgba().to_vec());
        // GPUI wants blue first.
        pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel.swap(0, 2));
        let image = image::RgbaImage::from_raw(frame.width_px, frame.height_px, pixels);
        let image = image.expect("as many pixels as the picture has");
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(image)]));
        Sight { picture: Arc::new(picture), image }
    }
}

/// What the stage begins with.
pub enum Before {
    At(Sight),
    Among(Shot),
}

impl Before {
    /// All that can be done before there is a window.
    pub fn of(seen: Seen) -> Before {
        match seen {
            Seen::One(picture) => Before::At(Sight::of(picture)),
            Seen::Several(shot) => Before::Among(shot),
        }
    }
}

pub struct Stage {
    flow: Shared,
    /// None until the desk has said which of its screens this is: then it is out of `shot`.
    sight: Option<Sight>,
    shot: Option<Shot>,
    /// The moment of the key.
    taken_at: String,
    /// None for a still, which hears nothing.
    ends: Option<Ends>,
    focus: FocusHandle,
    held: Option<Held>,
    /// The comment that is being written, or the name that is looked for.
    field: Option<Field>,
    /// Nobody has shown this person the keys yet.
    is_new: bool,
    /// Esc was pressed once, and would throw words away.
    asks: bool,
    moves: Moves,
    /// The mouse is over the words that are being written.
    on_words: bool,
    made: Option<Made>,
    /// Takes what was marked and has no words, to copy it at once.
    pub copies: Option<Sender<Bare>>,
    /// What it was given last.
    copied: Option<Rect>,
    /// The picture was painted once.
    is_shown: bool,
}

/// The picture is there already, and which programs are in it no desk of Wayland says: so whenever the
/// flow wants to know that, there is nothing to tell.
pub fn begin(flow: &mut Flow, take: Take) {
    flow.on(Input::Key(take));
    flow.on(Input::Looked(None));
    let number = flow.picture();
    flow.on(Input::Picture { number, got: Ok(()) });
    flow.on(Input::Looked(None));
}

impl Stage {
    /// `flow` has done with it all that is to be seen.
    pub fn still(flow: Shared, sight: Sight, cx: &mut Context<Self>) -> Stage {
        let written = |flow: &Flow| Some(Field::of(flow.view().note.filter(|n| n.written)?.text));
        let field = written(&flow.borrow());
        Stage { sight: Some(sight), field, ..Stage::empty(flow, cx) }
    }

    fn empty(flow: Shared, cx: &mut Context<Self>) -> Stage {
        Stage {
            flow,
            sight: None,
            shot: None,
            taken_at: String::new(),
            ends: None,
            focus: cx.focus_handle(),
            held: None,
            field: None,
            is_new: false,
            asks: false,
            moves: Moves::new(),
            on_words: false,
            made: None,
            copies: None,
            copied: None,
            is_shown: false,
        }
    }

    pub fn live(
        before: Before,
        taken_at: String,
        flow: Shared,
        targets: &[Target],
        ends: Ends,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stage {
        let is_new = learning::is_new();
        let mut stage = Stage { taken_at, ends: Some(ends), is_new, ..Stage::empty(flow, cx) };
        match before {
            Before::At(sight) => stage.begin(sight, cx),
            Before::Among(shot) => {
                stage.shot = Some(shot);
                cx.spawn_in(window, async move |stage, cx| {
                    cx.background_executor().timer(TOO_LONG).await;
                    // Without a stage it has ended long ago.
                    let _ = stage.update_in(cx, |stage, window, _| {
                        if stage.sight.is_none() {
                            stage.give_up(window);
                        }
                    });
                })
                .detach();
            }
        }
        targets.iter().for_each(|target| ask_who(target.clone(), cx));
        cx.spawn(async move |stage, cx| {
            let less = moves::wants_less().await;
            // Without a stage nothing moves any more.
            let _ = stage.update(cx, |stage, _| stage.moves.less = less);
        })
        .detach();
        stage.focus.focus(window, cx);
        stage
    }

    fn begin(&mut self, sight: Sight, cx: &mut Context<Self>) {
        let (frame, taken_at) = (*sight.picture.frame(), std::mem::take(&mut self.taken_at));
        begin(
            &mut self.flow.borrow_mut(),
            Take { screen: 0, frame, only: None, bar: 0.0, program: None, taken_at },
        );
        find_edges(sight.picture.clone(), self.flow.borrow().picture(), cx);
        self.sight = Some(sight);
    }

    /// The desk names the screen once the window is on it, and has it painted anew then.
    fn find_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = window.display(cx).and_then(|screen| screen.uuid().ok());
        let (Some(shot), Some(name)) = (&self.shot, name) else { return };
        match shot.of(name) {
            Some(picture) => {
                self.shot = None;
                self.begin(Sight::of(picture), cx);
            }
            None => self.give_up(window),
        }
    }

    fn give_up(&self, window: &mut Window) {
        if let Some(ends) = &self.ends {
            let _ = ends.send(Err("the desk does not say on which screen you are".into()));
        }
        window.remove_window();
    }

    /// That the keyboard is lost is not told to the flow: it would leave, and nothing is kept here
    /// that could be opened again.
    fn hear(&mut self, input: Input, window: &mut Window, cx: &mut Context<Self>) {
        let ended = Instant::now();
        self.moves.stop_for(&input);
        let before = moves::Before::of(&self.flow.borrow().view());
        let mut closed = None;
        let to_do = self.flow.borrow_mut().on(input);
        let is_new = !to_do.is_empty();
        for act in to_do {
            match act {
                Do::Finish { crop, marks } => {
                    let picture = self.sight.as_ref().map(|sight| sight.picture.clone());
                    self.made =
                        picture.map(|picture| Made { picture, crop, marks, letter: None, ended });
                }
                Do::Send { to, text, data, .. } => {
                    if let Some(made) = &mut self.made {
                        made.letter = Some((to, text, data));
                    }
                }
                Do::Leave { .. } => self.leave(window),
                Do::Edit { text, .. } => self.take_words(&text),
                Do::Find => self.field = Some(Field::default()),
                Do::CloseEdit | Do::CloseFind => closed = self.field.take(),
                Do::Landed(region) => {
                    // The newest one has the highest number.
                    let number = self.flow.borrow().view().regions.len();
                    self.moves.land(region, number);
                }
                // Whatever else changed is in what the flow shows, and that is painted as a whole.
                _ => {}
            }
        }
        self.moves.follow(before, &self.flow.borrow().view(), closed);
        self.copy_now();
        if is_new {
            cx.notify();
        }
    }

    fn copy_now(&mut self) {
        let (Some(copies), Some(sight)) = (&self.copies, &self.sight) else { return };
        let bare = self.flow.borrow().bare();
        if let Some(crop) = bare.filter(|_| self.copied != bare) {
            self.copied = bare;
            let _ = copies.send(Some((sight.picture.clone(), crop)));
        }
    }

    fn leave(&mut self, window: &mut Window) {
        let end = self.made.take().map_or(End::Left, |made| End::Finished(Box::new(made)));
        if matches!(end, End::Finished(_)) {
            learning::count_one();
        }
        if let Some(ends) = &self.ends {
            let _ = ends.send(Ok(end));
        }
        window.remove_window();
    }

    /// What lies there over the picture.
    fn over(&self, at: Point) -> Option<Held> {
        let flow = self.flow.borrow();
        let button = flow.view().button?;
        let names = button.list.map(|list| list.names().len());
        let names = names.map(|count| place::names(&button.place, count, flow.frame().height()));
        if names.is_some_and(|names| names.contains(at)) {
            return Some(Held::Names);
        }
        button.place.contains(at).then_some(Held::Button(at))
    }

    /// The row of the list that a click there means.
    fn row_at(&self, at: Point) -> Option<usize> {
        let flow = self.flow.borrow();
        let button = flow.view().button?;
        let names = button.list?.names();
        let all = place::names(&button.place, names.len(), flow.frame().height());
        Some(names.get(place::name_at(&all, at)?)?.index)
    }

    /// What a click there on the button means.
    fn on_button(&self, at: Point, window: &mut Window, cx: &mut App) -> Option<Input> {
        let flow = self.flow.borrow();
        let button = flow.view().button.filter(|button| button.place.contains(at))?;
        if layer::tab(&Brush::new(window, cx), &button).is_some_and(|tab| tab.contains(at)) {
            return Some(Input::Else { back: false });
        }
        // Under the next step it only says what goes along. "Hide the name" is never there, for
        // nobody says which program was in front.
        let is_next = at.y < button.place.y + BUTTON_HIGH;
        is_next.then(|| Input::Enter { held: false, at: Instant::now() })
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.asks = false;
        if self.press_words(event, window, cx) {
            return;
        }
        let at = place(event.position);
        self.held = self.over(at);
        if self.held.is_none() {
            self.hear(Input::Press { at, near: NEAR }, window, cx);
        }
    }

    fn moved(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let at = place(event.position);
        match event.pressed_button {
            None => {
                let on_words = self.is_on_words(at, window, cx);
                if std::mem::replace(&mut self.on_words, on_words) != on_words {
                    cx.notify();
                }
                let on_picture = self.over(at).is_none();
                self.hear(Input::Hover(on_picture.then_some(at)), window, cx);
            }
            Some(MouseButton::Left) => self.drag(at, event.modifiers.alt, window, cx),
            Some(_) => {}
        }
    }

    /// `free` is Alt held, which is Option on a Mac: no edge catches the frame.
    fn drag(&mut self, at: Point, free: bool, window: &mut Window, cx: &mut Context<Self>) {
        match self.held {
            Some(Held::Words) => return self.drag_words(at, window, cx),
            Some(Held::Names) => return,
            Some(Held::Button(from)) if from.distance(at) < A_DRAG => return,
            // It marks what lies under the button.
            Some(Held::Button(from)) => {
                self.held = None;
                self.hear(Input::Draw(from), window, cx);
            }
            None => {}
        }
        self.hear(Input::Drag { at, free }, window, cx);
    }

    fn release(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let at = place(event.position);
        // Shift, held as the mouse is let go: copied, and gone, and nobody is told.
        let goes = event.modifiers.shift && self.held.is_none();
        let means = match self.held.take() {
            None => Some(Input::Release { at, free: event.modifiers.alt }),
            Some(Held::Words) => None,
            Some(Held::Names) => self.row_at(at).map(Input::Row),
            Some(Held::Button(_)) => self.on_button(at, window, cx),
        };
        if let Some(input) = means {
            self.hear(input, window, cx);
        }
        if goes {
            self.hear(Input::OnlyClipboard, window, cx);
        }
    }

    /// What is no key for the flow or the words goes on, and comes back as letters.
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let asked = std::mem::take(&mut self.asks);
        if asked {
            cx.notify();
        }
        if self.key_in_words(event, window, cx) {
            return cx.stop_propagation();
        }
        let chooses = self.is_choosing();
        let Some(input) = meant(event, self.field.is_some(), chooses) else { return };
        cx.stop_propagation();
        // One slip must not cost anybody their words; and a key that is held is pressed once.
        if matches!(input, Input::Escape) && !chooses && self.has_words() {
            self.asks = !asked || event.is_held;
            if self.asks {
                return cx.notify();
            }
        }
        self.hear(input, window, cx);
    }

    /// The keys that are named on the layer now.
    fn named(&self) -> &'static [layer::Key] {
        let flow = self.flow.borrow();
        let begun = flow.view().regions.is_empty() && *flow.state() == State::Open;
        match (self.asks, self.is_new && begun) {
            (true, _) => layer::AGAIN,
            (_, true) => layer::FIRST,
            _ => &[],
        }
    }
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.sight.is_none() {
            self.find_screen(window, cx);
        }
        if self.sight.is_some() && !std::mem::replace(&mut self.is_shown, true) {
            window.on_next_frame(|_, _| spans::since_key("shown"));
            self.moves.begin();
        }
        if self.moves.tick() {
            window.request_animation_frame();
        }
        let stage = cx.entity();
        let listens = self.ends.is_some();
        let paint = move |whole, (), window: &mut Window, cx: &mut App| {
            if listens {
                let focus = stage.read(cx).focus.clone();
                window.handle_input(&focus, ElementInputHandler::new(whole, stage.clone()), cx);
            }
            stage.update(cx, |stage, cx| {
                let Some(sight) = &stage.sight else { return };
                let (field, named) = (stage.field.as_ref(), stage.named());
                let (flow, moves) = (stage.flow.borrow(), &stage.moves);
                layer::paint(&flow, field, named, moves, &sight.image, window, cx);
            });
        };
        let sheet = div().size_full().child(canvas(|_, _, _| (), paint).size_full());
        sheet.when(listens, |sheet| {
            sheet
                .track_focus(&self.focus)
                .cursor(if self.on_words { CursorStyle::IBeam } else { CursorStyle::Crosshair })
                .on_key_down(cx.listener(Self::key))
                .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
                .on_mouse_move(cx.listener(Self::moved))
                .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
                // To GPUI the mouse is on nothing after a key, until it moves again.
                .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release))
        })
    }
}

/// A knock, and the layer goes. Where words would go with it, the first one asks, as Esc does.
pub fn goes_with(knocks: Knocks, window: &mut Window, cx: &mut Context<Stage>) {
    cx.spawn_in(window, async move |stage, cx| {
        while knocks.accept().await.is_ok() {
            let knocked = stage.update_in(cx, |stage, window, cx| {
                stage.asks = !stage.asks && stage.has_words();
                if !stage.asks {
                    stage.leave(window);
                }
                cx.notify();
                stage.asks
            });
            // Without a stage it has ended long ago.
            if !knocked.unwrap_or(false) {
                return;
            }
        }
    })
    .detach();
}

/// Beside the hand: until the edges are there, a frame simply follows it.
fn find_edges(picture: Arc<Picture>, number: u64, cx: &mut Context<Stage>) {
    let finding = cx.background_executor().spawn(async move { Edges::find(&picture) });
    cx.spawn(async move |stage, cx| {
        let edges = finding.await;
        let found = Input::Edges { picture: number, edges };
        // Without a stage nobody needs them any more.
        let _ = stage.update(cx, |stage, _| stage.flow.borrow_mut().on(found));
    })
    .detach();
}

/// Who can be told, now and as long as the layer is up. A list that is slow or away holds up nobody.
fn ask_who(target: Target, cx: &mut Context<Stage>) {
    cx.spawn(async move |stage, cx| {
        loop {
            let asked = target.clone();
            let people = cx.background_executor().spawn(async move { agents::ask(&asked) }).await;
            let heard = stage.update(cx, |stage, cx| match people {
                Ok(people) => {
                    let target = target.place;
                    stage.flow.borrow_mut().on(Input::People { target, people });
                    cx.notify();
                }
                Err(why) => eprintln!("nark-linux: no list of agents: {why}"),
            });
            if heard.is_err() {
                return;
            }
            cx.background_executor().timer(ASK_AGAIN).await;
        }
    })
    .detach();
}

fn place(at: gpui::Point<Pixels>) -> Point {
    point(at.x.as_f32(), at.y.as_f32())
}

/// What a key is for the flow, if it was not for the words.
fn meant(event: &KeyDownEvent, writes: bool, chooses: bool) -> Option<Input> {
    let (key, with) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
    if with.control || with.alt || with.platform {
        return match key {
            "z" if with.control && with.shift => Some(Input::Redo),
            "z" if with.control => Some(Input::Undo),
            "c" if with.control && !writes => Some(Input::OnlyClipboard),
            _ => None,
        };
    }
    match key {
        "escape" => Some(Input::Escape),
        "enter" => Some(Input::Enter { held: event.is_held, at: Instant::now() }),
        "tab" => Some(Input::Else { back: with.shift }),
        "up" | "down" if chooses => Some(Input::Else { back: key == "up" }),
        "backspace" | "delete" if !writes => Some(Input::Backspace),
        _ => None,
    }
}
