//! NoCarrier without its window. A way in (qwk.rs is the first) turns what a board sends into a `Delivery`, and `Letter`s
//! into what that board takes back. Nothing past this file knows which way a message came.

use serde::Serialize;

pub mod ansi;
pub mod calls;
pub mod charset;
pub mod ftp;
pub mod line;
pub mod qwk;
pub mod store;
pub mod text;
pub mod thread;
pub mod unzip;

/// What went wrong, in words for the member.
#[derive(Debug, Clone, PartialEq)]
pub struct Error(pub String);

pub type Result<T> = std::result::Result<T, Error>;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub(crate) fn wrong<T>(why: impl Into<String>) -> Result<T> {
    Err(Error(why.into()))
}

/// Everything one packet brought.
#[derive(Debug, Clone, Default)]
pub struct Delivery {
    pub board: Board,
    pub areas: Vec<Area>,
    pub messages: Vec<Message>,
    pub pages: Vec<Page>,
    /// The packet was damaged: these are the messages before that place.
    pub damaged: bool,
}

/// Something from the board itself: its welcome, news, bulletins, the files that are new. `name` tells a new one from
/// one that takes the place of the last.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub name: String,
    pub title: String,
    /// As a message's body.
    pub body: String,
}

/// A board, and who its member is there. `code` is its own short name for itself. Nobody keeps a list of those, so two boards
/// can have the same one.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Board {
    pub code: String,
    pub name: String,
    pub location: String,
    pub sysop: String,
    pub member: String,
    /// It takes names and subjects of any length, not only the first 25 letters.
    pub long_names: bool,
    /// Where one message is on its web site, with {id} for the message's code. Empty when it did not say.
    pub post: String,
}

/// What may be written in an area.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Posts {
    Private,
    /// Private, where numbers of the messages in other areas say nothing.
    Mail,
    Public,
    Either,
    /// The board did not say.
    #[default]
    Unsaid,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Area {
    pub code: String,
    pub name: String,
    pub posts: Posts,
    /// The member may write here.
    pub writes: bool,
    /// Messages here may be answered here.
    pub answers: bool,
    /// Its text is Latin-1, not the PC's letters.
    pub latin: bool,
    /// Where it is in the board's tree: the titles above it from the top down, then its own. Empty when the board did not say.
    pub path: Vec<String>,
    /// Its place in the order of that tree.
    pub place: usize,
    /// Its page on the board's web site, or empty.
    pub web: String,
}

/// `code` and `reply_to` are the board's own names for messages; `reply_to` is empty when it answers none.
/// `net_id` and `net_reply` are the same from the network it came over, where the packet has them: they hold on every board.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Message {
    pub area: String,
    pub code: String,
    pub reply_to: String,
    pub net_id: String,
    pub net_reply: String,
    pub from: String,
    pub to: String,
    pub subject: String,
    /// YYYY-MM-DD HH:MM by the board's clock, or empty.
    pub written: String,
    pub private: bool,
    /// It is to the member this packet is for.
    pub to_member: bool,
    /// The board says the member has read it there, or wrote it.
    pub read: bool,
    /// Lines ended by \n. It may hold ANSI codes (ansi.rs draws them), and no other control characters.
    pub body: String,
}

/// A message going back to a board.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Letter {
    pub area: String,
    pub reply_to: String,
    pub from: String,
    pub to: String,
    pub subject: String,
    pub written: String,
    pub private: bool,
    pub latin: bool,
    pub body: String,
}
