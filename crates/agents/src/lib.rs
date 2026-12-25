//! Letters to the agents of this machine: who is there, send this letter, was it taken. How that is
//! done stands in a [`Target`] each, since every machine has other ways. What a letter is about is
//! none of this crate's business: it knows text and attachments.

mod apart;
mod letter;
mod people;
mod post;
mod settings;

pub use letter::{Attachment, Letter};
pub use people::Person;
pub use post::{Answer, ask, opened, send};
pub use settings::{Target, read};
