//! How staff take the pressure: what happens when their Mind runs out, and what they say.

use crate::data::Trait;

/// How someone is after their Mind hit zero. The first time, they break; the second, they leave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strain {
    /// Sometimes refuses to go in.
    Paranoid,
    /// Sometimes does something other than what they were told.
    Reckless,
    /// Works, but reports nothing, and finds it hard to refuse an offer.
    Withdrawn,
    /// Held together when it counted: braver and tougher.
    Resolute,
}

pub const BREAKS: [Strain; 3] = [Strain::Paranoid, Strain::Reckless, Strain::Withdrawn];

impl Strain {
    pub fn name(self) -> &'static str {
        match self {
            Strain::Paranoid => "Paranoid",
            Strain::Reckless => "Reckless",
            Strain::Withdrawn => "Withdrawn",
            Strain::Resolute => "Resolute",
        }
    }
    /// The moment it happens. `{w}` is their first name.
    pub fn moment(self) -> &'static str {
        match self {
            Strain::Paranoid => "{w} has moved a desk against the door, and wants to know who else has a key.",
            Strain::Reckless => "{w} laughs for a little too long, then asks which room is the worst one.",
            Strain::Withdrawn => "{w} answers every question with a nod. Even the ones that aren't yes or no.",
            Strain::Resolute => "{w}'s hands stop shaking. \"Right,\" they say. \"Who's next?\"",
        }
    }
    pub fn effect(self) -> &'static str {
        match self {
            Strain::Paranoid => "May refuse to enter a room. Rest until their Mind is full to recover.",
            Strain::Reckless => "May ignore their orders. Rest until their Mind is full to recover.",
            Strain::Withdrawn => "Learns nothing from work. Rest until their Mind is full to recover.",
            Strain::Resolute => "Takes less harm, and refuses offers more easily.",
        }
    }
}

/// Things people say between shifts.
pub fn barks(trait_: Trait, strain: Option<Strain>) -> &'static [&'static str] {
    match (strain, trait_) {
        (Some(Strain::Paranoid), _) => &[
            "I counted the doors. There's one more than yesterday.",
            "Who signed the night log? That isn't anyone's handwriting.",
            "Don't say my name near the rooms.",
        ],
        (Some(Strain::Reckless), _) => &[
            "It only breached a little.",
            "Give me the worst one. I've got a good feeling.",
            "What's it going to do, hurt me?",
        ],
        (Some(Strain::Withdrawn), _) => &["...", "Fine. It's fine.", "I'll just do my shift."],
        (Some(Strain::Resolute), _) => &[
            "I've seen what it does. Now it can see what I do.",
            "Go get some sleep. I've got this floor.",
            "We all go home this time.",
        ],
        (None, Trait::Steady) => &[
            "One shift at a time.",
            "Say no, say it loud, close the door. That's the job.",
            "I've had worse neighbours.",
        ],
        (None, Trait::Careful) => &[
            "I wrote it all down. Twice.",
            "Who left the chamber light on?",
            "Read the file first. Then read it again.",
        ],
        (None, Trait::Tough) => &[
            "It's just a scratch. Mostly mine.",
            "The coffee here will kill me before they do.",
            "I'll hold the door. I always hold the door.",
        ],
        (None, Trait::Curious) => &[
            "What if we tried it with the lights off?",
            "It blinked at me. I think it blinked at me.",
            "Nobody's ever asked it nicely, have they?",
        ],
    }
}

/// Between friends. `{f}` is the friend's first name.
pub const FRIEND_BARKS: [&str; 4] = [
    "{f} saved me a seat. First good thing today.",
    "If {f} is on shift, I'm on shift.",
    "{f} still owes me a coffee from day one.",
    "When this is over, {f} and I are going somewhere with no basements.",
];
