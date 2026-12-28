//! The app's own interface: painted by the app itself, without a web engine.
pub mod anim;
pub mod answer;
pub mod draw;
pub mod field;
pub mod host;
pub mod popup;
pub mod reader;
pub mod settings;
pub mod text;
pub mod theme;
pub mod view;

use crate::{past, protocol::Item, setup, update};

pub const NAME: &str = "Sagestone";

/// How this computer likes things to move.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Feel {
    pub still: bool, // animations are turned off in Windows
    pub blink: f64,  // how long the caret shows, 0 for always
}

/// What the app tells its windows.
#[derive(Clone, Debug)]
pub enum Say {
    Room(f64),
    Show { summoned: bool, empty: bool },
    Hide,
    Question { text: String, item: Option<Item>, fresh: bool, again: bool, model: String, effort: String },
    Searching,
    Partial(String),
    /// `saved` is how long ago, for an answer that was given before.
    Answer { text: String, failed: bool, saved: Option<String> },
    /// The list of past chats, to be shown.
    Past(Vec<past::Brief>),
    /// A past chat, to go on with.
    Open(Vec<past::Turn>),
    Newer(Option<String>),
    Notice(String),
    Status(Box<Status>),
    /// The question that was typed is on its way.
    Sent,
}

/// What the windows ask of the app.
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    Engage,
    Closing,
    Faded,
    Typed(String),
    Again,
    NewChat,
    Past,
    OpenPast(u64),
    Forget(Option<u64>), // one past chat, or all
    Settings,
    /// The popup's top edge was taken, at this place in the popup.
    Drag(f64, f64),
    Copy(String),
    Paste,
    Choose(Choice),
    Claude(ClaudeStep),
    ChooseWow,
    OpenPlace,
    OpenSite,
    Relocate,
    TryPopup,
    CheckUpdate,
    InstallUpdate,
    Versions, // get the list of them
    InstallVersion(String),
}

/// Something you picked in the popup or the settings.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    Model(&'static str),
    Effort(&'static str),
    Theme(&'static str),
    Beta(bool),
    Paused(bool),
    Startup(bool),
    UsualSpot, // the popup's place, after it was moved
    Keys((u32, u32)),
    NoKeys, // while new ones are being chosen
}

/// What to do about Claude Code.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ClaudeStep {
    Install,
    SignIn,
    Test,
}

/// The settings and everything around them, as the windows show it.
#[derive(Clone, Default, Debug)]
pub struct Status {
    pub version: String,
    pub model: String,
    pub effort: String,
    pub theme: &'static str,
    pub beta: bool,
    pub stay: bool, // on an older version that was picked
    pub keys: (u32, u32),
    pub moved: bool,
    pub paused: bool,
    pub startup: bool,
    pub addon: setup::Addon,
    pub update: Option<update::Update>,
    pub shortcut_taken: bool,
    pub updating: bool,
    pub place: String, // the folder the app is in
}
