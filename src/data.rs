//! Anomalies, work types and staff names.
//!
//! Anomalies marked `record: true` come from the B.A.C. compendium (bac/records in the Veil project):
//! their rules here follow each record's Behaviour and Countermeasures. The others were written for this game.

/// The five kinds of work a staff member can do in a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Observe,
    Tend,
    Talk,
    Seal,
    Extract,
}

pub const WORKS: [Work; 5] = [Work::Observe, Work::Tend, Work::Talk, Work::Seal, Work::Extract];

impl Work {
    pub fn index(self) -> usize {
        WORKS.iter().position(|w| *w == self).unwrap()
    }
    pub fn name(self) -> &'static str {
        match self {
            Work::Observe => "Observe",
            Work::Tend => "Tend",
            Work::Talk => "Talk",
            Work::Seal => "Seal",
            Work::Extract => "Extract",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Work::Observe => "Obs",
            Work::Tend => "Tend",
            Work::Talk => "Talk",
            Work::Seal => "Seal",
            Work::Extract => "Extr",
        }
    }
    pub fn key(self) -> char {
        match self {
            Work::Observe => 'o',
            Work::Tend => 't',
            Work::Talk => 'k',
            Work::Seal => 's',
            Work::Extract => 'x',
        }
    }
    pub fn help(self) -> &'static str {
        match self {
            Work::Observe => "watch, record, take notes",
            Work::Tend => "keep its cell the way it needs",
            Work::Talk => "interview it, answer it, engage",
            Work::Seal => "isolate: cover, unplug, darken",
            Work::Extract => "harvest it for energy (collectors)",
        }
    }
}

/// How an anomaly reacts to a kind of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum React {
    Good,
    Neutral,
    Bad,
    /// Good if the worker's Mind holds (they refuse out loud), terrible if it doesn't.
    Refuse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contain {
    Easy,
    Managed,
    Hard,
}

impl Contain {
    pub fn symbol(self) -> char {
        match self {
            Contain::Easy => '●',
            Contain::Managed => '◐',
            Contain::Hard => '○',
        }
    }
    /// Unrest a cell can hold before it breaches.
    pub fn limit(self) -> u8 {
        match self {
            Contain::Easy => 6,
            Contain::Managed => 5,
            Contain::Hard => 4,
        }
    }
}

/// What a bad turn costs the worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harm {
    Body,
    Mind,
}

/// Rules that don't fit the reaction table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    None,
    /// Power flickers at night push it closer (Static Man).
    Flicker,
    /// A bad shift costs the worker their next shift: hours they can't account for.
    LostHours,
    /// Answering twice takes the worker.
    NoSecondCall,
    /// Extracting ages the worker for good (Body limit −1).
    Aging,
    /// Calm by nature: its unrest doesn't drift on its own.
    Gentle,
    /// A worker who drops to 0 Body here survives as a host.
    Host,
    /// Losing staff anywhere stirs it.
    Roster,
    /// Angry at night, it reaches someone who rested that shift: they wake with a fever.
    Fever,
}

#[derive(Debug)]
pub struct Kind {
    pub id: &'static str,
    pub name: &'static str,
    pub threat: u8,
    pub contain: Contain,
    pub harm: Harm,
    /// Worse at night: Neutral work becomes Bad on the night shift.
    pub nocturnal: bool,
    /// Reactions in WORKS order: Observe, Tend, Talk, Seal, Extract.
    pub react: [React; 5],
    pub special: Special,
    pub blurb: &'static str,
    /// The containment rule, revealed by research.
    pub rule: &'static str,
    /// What a breach looks like.
    pub breach: &'static str,
    /// From bac/records, or written for the game.
    pub record: bool,
}

use React::*;

pub static KINDS: &[Kind] = &[
    Kind {
        id: "8840", name: "The Lantern Moth", threat: 1, contain: Contain::Easy, harm: Harm::Body, nocturnal: false,
        react: [Good, Good, Neutral, Neutral, Good], special: Special::Gentle,
        blurb: "A grey moth the size of a hand. A lamp it settles on burns for a week without power.",
        rule: "Give it one lamp it is allowed to love, and never move that lamp.",
        breach: "The moth leaves its lamp. Every light in the wing burns white-hot for an hour.",
        record: false,
    },
    Kind {
        id: "4418", name: "The Archive Cat", threat: 1, contain: Contain::Hard, harm: Harm::Body, nocturnal: false,
        react: [Good, Good, Neutral, Bad, Bad], special: Special::Gentle,
        blurb: "A black cat that can become its own shadow. In shadow form it only touches shadows.",
        rule: "Don't corner it, and never switch on a light over the shadow it's in. Chalk it a saucer.",
        breach: "Cornered, the cat comes out of a shadow all at once, claws first.",
        record: true,
    },
    Kind {
        id: "3112", name: "The Borrowed-Time Watch", threat: 3, contain: Contain::Easy, harm: Harm::Body, nocturnal: false,
        react: [Neutral, Good, Neutral, Good, Good], special: Special::Aging,
        blurb: "A watch whose crown speeds the holder's mind or slows the world around them. They pay in years.",
        rule: "Don't turn the crown. Count the holder's grey hairs, not their results. Keep the stop collar on.",
        breach: "Someone wound it. The whole shift felt like a minute; the clocks say otherwise.",
        record: true,
    },
    Kind {
        id: "5167", name: "The Hollow Guest", threat: 2, contain: Contain::Hard, harm: Harm::Mind, nocturnal: false,
        react: [Good, Neutral, Bad, Neutral, Bad], special: Special::None,
        blurb: "Something that sits in the empty chair at the end of the table. Every headcount is one too many.",
        rule: "Count the people in the room out loud. Don't answer it.",
        breach: "The canteen headcount is one over all day. Two staff are found answering questions nobody asked.",
        record: true,
    },
    Kind {
        id: "0731", name: "The Wrong Number", threat: 2, contain: Contain::Hard, harm: Harm::Mind, nocturnal: true,
        react: [Neutral, Neutral, Bad, Good, Neutral], special: Special::NoSecondCall,
        blurb: "A call from a normal-looking number that says your name and knows what you never said.",
        rule: "Don't answer twice. The handset sleeps in the bread bin.",
        breach: "Every phone in the branch rings at once. Each call lasts exactly three minutes.",
        record: true,
    },
    Kind {
        id: "3947", name: "The Static Man", threat: 3, contain: Contain::Hard, harm: Harm::Mind, nocturnal: false,
        react: [Neutral, Good, Bad, Neutral, Bad], special: Special::Flicker,
        blurb: "A man standing in screen static. He is closer every time the picture skips.",
        rule: "He advances on each cut or skip. Keep the signal stable; switching a set off is not a cut.",
        breach: "Every monitor in the branch shows static, and he is standing in all of them.",
        record: true,
    },
    Kind {
        id: "0466", name: "The Man Who Talks Too Slow", threat: 3, contain: Contain::Hard, harm: Harm::Mind, nocturnal: false,
        react: [Bad, Neutral, Bad, Good, Neutral], special: Special::LostHours,
        blurb: "A voice on the speakers that slows the longer you listen. Listeners lose hours.",
        rule: "Don't listen for long, don't speed up the tapes. Silence is the only containment that holds.",
        breach: "The intercom starts speaking. By the time it finishes a sentence, the shift is over.",
        record: true,
    },
    Kind {
        id: "0494", name: "The Mirror Nurse", threat: 3, contain: Contain::Managed, harm: Harm::Mind, nocturnal: true,
        react: [Neutral, Neutral, Refuse, Good, Bad], special: Special::None,
        blurb: "A nurse in out-of-sync reflections who offers the upset a better face.",
        rule: "Refuse her out loud. Cover the mirrors at night.",
        breach: "Every mirror in the branch is uncovered. Someone's reflection asks: \"Is this better?\"",
        record: true,
    },
    Kind {
        id: "2301", name: "The Drink", threat: 3, contain: Contain::Managed, harm: Harm::Mind, nocturnal: true,
        react: [Bad, Neutral, Refuse, Neutral, Bad], special: Special::None,
        blurb: "A man in a black suit with two cups who offers the lonely a warm drink.",
        rule: "Refuse clearly, out loud. Silence counts as yes. Never go to him alone.",
        breach: "Two cups on the break-room table, one still warm. Nobody remembers making them.",
        record: true,
    },
    Kind {
        id: "6120", name: "The Menders", threat: 3, contain: Contain::Hard, harm: Harm::Body, nocturnal: false,
        react: [Neutral, Good, Neutral, Bad, Good], special: Special::Host,
        blurb: "Pale centipedes that stop a host dying from loss. No one has removed one from a living host.",
        rule: "Keep every wound dressed. Never sleep near the tanks.",
        breach: "The tanks are open. Somewhere in the branch, a cut has stopped bleeding.",
        record: true,
    },
    Kind {
        id: "8512", name: "The Second Shift", threat: 3, contain: Contain::Managed, harm: Harm::Mind, nocturnal: true,
        react: [Neutral, Neutral, Bad, Good, Bad], special: Special::Roster,
        blurb: "A coworker who clocks in whenever someone is missing. Their badge photo is always blurred.",
        rule: "Keep the roster full. Never call it by a name from the roster.",
        breach: "The roster has one name too many, and everybody agrees it was always there.",
        record: false,
    },
    Kind {
        id: "1120", name: "The Wet Footprints", threat: 2, contain: Contain::Easy, harm: Harm::Body, nocturnal: true,
        react: [Good, Good, Neutral, Bad, Bad], special: Special::Fever,
        blurb: "Bare wet footprints that cross the floor at night and stop beside whoever is asleep. They wake with a fever.",
        rule: "Keep one bunk made up and empty for it. If the prints reach a sleeper, wake them.",
        breach: "Wet prints down every corridor, one set to each bunk. The sick bay is full by morning.",
        record: false,
    },
    Kind {
        id: "7312", name: "The Red-Eyed Sleeper", threat: 4, contain: Contain::Hard, harm: Harm::Mind, nocturnal: true,
        react: [Good, Good, Neutral, Bad, Bad], special: Special::None,
        blurb: "Eyes in the dark of a still basin. It moves the moment you look away.",
        rule: "Don't look away first. Keep the air moving; stillness and sleep draw it closer.",
        breach: "The fans stop. In the morning there are spirals in the dust of the corridor floor.",
        record: true,
    },
];

pub fn kind(id: &str) -> &'static Kind {
    KINDS.iter().find(|k| k.id == id).expect("unknown anomaly id")
}

pub const FIRST_NAMES: &[&str] = &[
    "Iven", "Mara", "Tobin", "Elsa", "Corrin", "Hale", "Nadia", "Ossian", "Petra", "Rook", "Sefa", "Tamsin",
    "Ulric", "Vesna", "Wren", "Yara", "Bastien", "Clio", "Dorian", "Fenna", "Gideon", "Ilse", "Joss", "Lior",
];
pub const LAST_NAMES: &[&str] = &[
    "Marr", "Calder", "Voss", "Thale", "Brennick", "Orly", "Sable", "Quell", "Harrow", "Dunmore", "Fallow",
    "Kestrel", "Lisle", "Morrow", "Pell", "Renshaw", "Strand", "Tarrant", "Vey", "Wick",
];

/// Staff traits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trait {
    /// +1 to the Mind check when refusing.
    Steady,
    /// +1 research from any work.
    Careful,
    /// Takes 1 less harm.
    Tough,
    /// +2 research when observing, but harmed more by talking.
    Curious,
}

pub const TRAITS: [Trait; 4] = [Trait::Steady, Trait::Careful, Trait::Tough, Trait::Curious];

impl Trait {
    pub fn name(self) -> &'static str {
        match self {
            Trait::Steady => "Steady",
            Trait::Careful => "Careful",
            Trait::Tough => "Tough",
            Trait::Curious => "Curious",
        }
    }
}

/// The symbol drawn in an anomaly's room on the facility map.
pub fn icon(id: &str) -> char {
    match id {
        "8840" => '✶', // the Lantern Moth
        "4418" => '≈', // the Archive Cat, a shadow on the floor
        "3112" => '◷', // the Borrowed-Time Watch
        "5167" => '♙', // the Hollow Guest's chair
        "0731" => '☎', // the Wrong Number
        "3947" => '▒', // the Static Man
        "0466" => '♪', // the Man Who Talks Too Slow
        "0494" => '◫', // the Mirror Nurse
        "2301" => '♨', // the Drink
        "6120" => '§', // the Menders
        "8512" => '☗', // the Second Shift's badge
        "1120" => '¶', // the Wet Footprints
        "7312" => '◉', // the Red-Eyed Sleeper
        _ => '?',
    }
}
