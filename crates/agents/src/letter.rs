//! What a letter is, whoever writes it.

use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letter {
    pub text: String,
    pub attachments: Vec<Attachment>,
}

/// A file that goes along. It stays where it is. What is in it says the media type, and a reader
/// who does not know that type still has the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub name: String,
    pub media_type: String,
    pub path: PathBuf,
}

impl Letter {
    /// The mail carries only text, so the text ends with where the attachments lie.
    pub(crate) fn as_text(&self) -> String {
        let mut text = self.text.trim_end().to_owned();
        for (i, a) in self.attachments.iter().enumerate() {
            text += if i == 0 { "\n\n" } else { "\n" };
            text += &format!("Attachment {} ({}): {}", a.name, a.media_type, a.path.display());
        }
        text
    }
}
