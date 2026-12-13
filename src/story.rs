//! The words around the game: briefings, the daily memos, endings, the guide and the credits.

use crate::game::{Ending, Side};

pub const TAGLINE: &str = "A containment facility beneath the Ashen Reach, Veridion.";

/// What the player reads on the side-selection screen.
pub struct Job {
    pub side: Side,
    pub title: &'static str,
    pub place: &'static str,
    pub pitch: &'static str,
    pub facts: [&'static str; 3],
    pub difficulty: &'static str,
}

pub const JOBS: [Job; 2] = [
    Job {
        side: Side::Bureau,
        title: "Branch director",
        place: "B.A.C. Sable Annex",
        pitch: "Contain them. Study them. Keep it quiet. The Patrons pay for what you learn.",
        facts: ["Safe work and tests earn Data", "Every finding is a bonus", "The quota climbs fast"],
        difficulty: "Standard",
    },
    Job {
        side: Side::Collector,
        title: "Site lead",
        place: "Skarn Works Site 9",
        pitch: "The anomalies give off energy if you hurt them the right way. The board wants more.",
        facts: ["Only Extract earns Energy", "Extracting angers them", "Findings sell for funds"],
        difficulty: "Hard",
    },
];

pub struct Page {
    pub title: &'static str,
    pub text: &'static [&'static str],
}

/// Read once, before day 1.
pub fn briefing(side: Side) -> &'static [Page] {
    match side {
        Side::Bureau => &[
            Page {
                title: "TRANSFER ORDER",
                text: &[
                    "To the incoming director.",
                    "You have been assigned to Sable Annex, a B.A.C. branch under the Ashen Reach. The previous director's rotation has ended.",
                    "Their coat is still in the office. You can use the hook next to it.",
                ],
            },
            Page {
                title: "WHAT WE DO",
                text: &[
                    "Some things don't follow the rules that everything else follows. Each one has rules of its own. People die finding out what they are.",
                    "Our job is to find out first, and write it down.",
                    "There are three of them in the building. More will come.",
                ],
            },
            Page {
                title: "WHAT WE ASK",
                text: &[
                    "Data, every day. The Patrons fund this branch for what it learns. Miss three quotas and they stop.",
                    "Quiet. If the Reach finds out what is under it, the branch is closed and moved.",
                    "Your people, back on the lift when the shift ends. That one isn't in the contract.",
                    "Ten days.",
                ],
            },
        ],
        Side::Collector => &[
            Page {
                title: "WELCOME TO SITE 9",
                text: &[
                    "Congratulations on your appointment as site lead!",
                    "Skarn Works runs Site 9 under the Ashen Reach. There is no state out here, so there is no permit to renew.",
                    "Please don't ask about Site 8.",
                ],
            },
            Page {
                title: "THE PRODUCT",
                text: &[
                    "Our assets give something off when they are handled a certain way. The engineers have a long name for it. The board likes the word energy.",
                    "Only extraction produces it. Extraction upsets the assets.",
                    "You will be told that this isn't your problem. It is.",
                ],
            },
            Page {
                title: "YOUR TARGETS",
                text: &[
                    "The quota goes up every day. Miss three and the site is written off, with everything in it.",
                    "Anything your staff find out can be sold. Bring us all of it.",
                    "B.A.C. inspectors pass through town. Be polite. Be boring.",
                    "Ten days. Make us proud.",
                ],
            },
        ],
    }
}

/// Who the daily memos come from.
pub fn memo_from(side: Side) -> &'static str {
    match side {
        Side::Bureau => "In the desk drawer: the last director's notes",
        Side::Collector => "From: Skarn Works, Site Operations",
    }
}

/// The note waiting on the desk each morning, days 2 to 10.
pub fn memo(side: Side, day: u8) -> &'static str {
    let notes: [&str; 9] = match side {
        Side::Bureau => [
            "If you're reading this, they gave you my office. The heater sticks. Kick it on the left. Write down what calms each one before you need it. You won't have time to look it up.",
            "Files come to the gate three at a time, and you have to take one. I asked where the other two go. They said another branch. I have never met anyone from another branch.",
            "Somebody was crying in the stairwell today. I let them finish. Then I gave them the day off. It cost us the quota. I'd do it again.",
            "I counted the staff at breakfast. I was sure I had it right. I counted again at dinner, with the list. Use the list.",
            "The Patrons sent a letter. They're pleased with the data. They ask how many people we have left. In that order.",
            "Don't put it next to something it hates because that room is closer to the lift. I know why you want to. I did it.",
            "The night shift is quieter if you talk to them. The staff, I mean. I haven't been home this week. I think I said I would be.",
            "I looked up the director before me. Ten days. And the one before that. Ten days. Nobody's notes say what comes after.",
            "Last page. I left my coat so the next one would know somebody was here. Leave something. It helps. You're doing better than I did.",
        ],
        Side::Collector => [
            "Day one is complete. The board has seen your numbers. The board sees all numbers. A fruit basket is on its way. Please sign for the fruit basket.",
            "New assets are at your gate. Choose the one with the most potential. Potential is printed on the file, next to the word Threat.",
            "Staff are reminded not to name the assets. Staff are reminded not to thank the assets. One of the people you reminded is not staff.",
            "We've been asked what the energy is used for. The answer is: product. If you are asked what the product is, the answer is: energy.",
            "Halfway! Some site leads start to feel sorry for the assets around now. This is covered by your health plan. You have three sessions.",
            "The fruit basket has come back to us. It was signed for. We don't recognise the name. Please do a headcount.",
            "Site 8 has started sending reports again. Site 8 has been closed for a year. Please don't reply to Site 8.",
            "The board would like to remind you that the quota is a minimum. The board would like to remind you that the exit is upstairs.",
            "Final day. Your replacement has arrived early and is waiting at reception. Reception says you look alike. Please finish your shift.",
        ],
    };
    notes[(day.clamp(2, 10) - 2) as usize]
}

/// Title and last words of a run.
pub fn ending(side: Side, end: &Ending) -> (&'static str, &'static str) {
    match (end, side) {
        (Ending::Won, Side::Bureau) => (
            "THE BRANCH HOLDS",
            "Ten days, and the Reach never heard a thing. You write a note for the next director and put it in the desk drawer. You leave your coat on the hook, next to the other one.",
        ),
        (Ending::Won, Side::Collector) => (
            "TARGETS MET",
            "Ten days. The board sends a second fruit basket. Your replacement shakes your hand at reception. They have the same scar on their thumb. You don't ask.",
        ),
        (Ending::Exposed, Side::Bureau) => (
            "EXPOSED",
            "Too many people saw too much. By morning the branch is empty rooms and fresh paint. The files are moved at night. Nobody tells you where.",
        ),
        (Ending::Exposed, Side::Collector) => (
            "EXPOSED",
            "There are photographs. Skarn Works has never heard of Site 9, and has never heard of you. Both statements are printed on very good paper.",
        ),
        (Ending::Defunded, Side::Bureau) => (
            "DEFUNDED",
            "Three missed quotas. The Patrons send a polite letter. Your badge stops working at the gate, and the light in your office is already off.",
        ),
        (Ending::Defunded, Side::Collector) => (
            "WRITTEN OFF",
            "Three missed targets. Site 9 goes down as a loss. So do the assets, the furniture, and everyone still downstairs.",
        ),
        (Ending::Empty, Side::Bureau) => (
            "NO ONE LEFT",
            "You do the last headcount yourself. It doesn't take long. The rooms are still full. Something down there has started calling out names, and getting them right.",
        ),
        (Ending::Empty, Side::Collector) => (
            "NO ONE LEFT",
            "There is nobody left to send down. The board asks if you have considered going yourself. The lift is already open.",
        ),
    }
}

/// How to play, one subject a page. A line starting with a symbol and a tab is drawn as a list entry.
pub const GUIDE: &[Page] = &[
    Page {
        title: "The job",
        text: &[
            "You run a branch for ten days, three shifts a day. Keep the anomalies in their rooms, meet the daily quota, and keep your people alive.",
            "✕\tMiss a quota: one strike. Three strikes end the run.",
            "▰\tExposure: how much the outside has noticed. At 10, it's over.",
            "☺\tNobody left on the roster ends it too.",
            "To begin with, put someone in every room and see what each anomaly likes. You start out knowing nothing.",
        ],
    },
    Page {
        title: "Rooms and work",
        text: &[
            "Pick a room with the arrows and press Enter to choose who goes in and what they do: Observe, Tend, Talk, Seal, or Extract (Skarn Works only). Space runs the shift.",
            "✓\tSafe. Calms it, and pays.",
            "·\tHarmless.",
            "✗\tDangerous. Angers it, and somebody gets hurt.",
            "!\tA test of nerve. It makes an offer, and they have to refuse.",
            "☾\tNocturnal. Worse on the night shift.",
            "Rooms nobody calmed get worse overnight. Some neighbours upset each other, and some help.",
        ],
    },
    Page {
        title: "Tests",
        text: &[
            "Once a shift, press t on a room to send one person in. Try light, sound, food, an object, coming close, or staying quiet.",
            "Some of it calms the anomaly and some of it angers it. Repeating what calms it stops working.",
            "◆\tTwo of its four findings show up just by testing.",
            "◆\tThe other two only show while it's angry, close to a breach.",
            "Find all four to learn its rule: it stops getting worse overnight, and its work pays more. Findings stay in the archive for your next runs.",
        ],
    },
    Page {
        title: "Breaches",
        text: &[
            "When the bar in a room is full, the anomaly gets out. It moves one room a turn towards the exit, and you get one action a turn.",
            "▼\tUse what calms it. Your tests told you what that is.",
            "▲\tWhat angers it will hurt whoever tried.",
            "h\tHold the door. It stays where it is, and someone gets hurt.",
            "Nobody can act twice in a row, and nothing works twice in a row. A breach costs 1 Exposure. If it gets outside, it costs a lot more.",
        ],
    },
    Page {
        title: "Your people",
        text: &[
            "Everyone has a Body and a Mind. Resting in the break room heals both. Between days, funds buy new staff, treatment and stronger rooms.",
            "B\tAt 0 Body, they die.",
            "M\tAt 0 Mind, they crack, or find their nerve. The second time, they quit.",
            "♥\tFriends rest better together, and take a loss hard.",
            "A cracked person may refuse to go in, or ignore orders. Rest them until their Mind is full.",
        ],
    },
    Page {
        title: "Keys",
        text: &[
            "←↑↓→\tMove between rooms and choices",
            "Enter\tChoose, or assign someone to the room",
            "Space\tRun the shift (any key skips the animation)",
            "t\tTest the anomaly in this room",
            "d\tOpen its file",
            "Tab\tStaff roster (r: rest)",
            "l\tLog",
            "?\tThis guide",
            "Esc\tBack, or the pause menu",
        ],
    },
];

pub const CREDITS: &[&str] = &[
    "Reach Branch",
    "A game by Joeeeemamaa",
    "",
    "Set in Veridion, the world of VeilNet.",
    "The anomalies come from the B.A.C. compendium.",
    "",
    "Written in Rust, with no libraries.",
    "One program for the terminal and the browser.",
    "",
    "Inspired by containment-management games.",
    "All anomalies, names and art are original.",
    "",
    "Thank you for playing. Please sign for the fruit basket.",
];
