//! What each anomaly does in the test chamber: how it takes six kinds of stimulus, what the
//! tests can uncover, and how it looks behind the glass.
//!
//! For anomalies from the B.A.C. compendium, reactions and findings follow the record.

/// Something you can try on an anomaly during a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stimulus {
    Light,
    Sound,
    Food,
    Object,
    Approach,
    Silence,
}

pub const STIMULI: [Stimulus; 6] =
    [Stimulus::Light, Stimulus::Sound, Stimulus::Food, Stimulus::Object, Stimulus::Approach, Stimulus::Silence];

impl Stimulus {
    pub fn index(self) -> usize {
        STIMULI.iter().position(|s| *s == self).unwrap()
    }
    pub fn name(self) -> &'static str {
        match self {
            Stimulus::Light => "Light",
            Stimulus::Sound => "Sound",
            Stimulus::Food => "Food",
            Stimulus::Object => "Object",
            Stimulus::Approach => "Approach",
            Stimulus::Silence => "Quiet",
        }
    }
    pub fn key(self) -> char {
        match self {
            Stimulus::Light => 'l',
            Stimulus::Sound => 's',
            Stimulus::Food => 'f',
            Stimulus::Object => 'o',
            Stimulus::Approach => 'a',
            Stimulus::Silence => 'q',
        }
    }
}

pub struct Profile {
    pub id: &'static str,
    /// In STIMULI order: mood change (negative calms, positive angers) and what happens.
    /// `{w}` is the first name of the person in the chamber.
    pub effects: [(i8, &'static str); 6],
    /// Learned from trying different stimuli, whatever its mood.
    pub common: [&'static str; 2],
    /// Only visible while it's angry.
    pub rare: [&'static str; 2],
    pub art: &'static [&'static str],
}

pub static PROFILES: &[Profile] = &[
    Profile {
        id: "8840",
        effects: [
            (-2, "{w} lights its lamp. The moth settles and folds its wings."),
            (1, "{w} rings a hand bell. The lamp dims, then burns too bright."),
            (0, "{w} leaves sugar water. It ignores the dish."),
            (2, "{w} moves the lamp a hand's width. Every bulb in the room whines."),
            (1, "{w} steps up to the glass. The wings open and stay open."),
            (-1, "{w} stands still. The wings slow to a breath."),
        ],
        common: ["It only settles on a lamp it has chosen itself.", "It doesn't eat. The lamp's fuel never goes down."],
        rare: ["Angry, it draws power from every lamp but its own.", "It always flies back to where the lamp first stood."],
        art: &["   .--.   .--.   ", "  ( oo \\_/ oo )  ", "   \\  ( | )  /   ", "    '-.\\|/.-'    ", "       [#]       "],
    },
    Profile {
        id: "4418",
        effects: [
            (2, "{w} turns a light on over its shadow. A hiss, from the floor."),
            (1, "{w} claps once. A cat-shaped stain crosses the ceiling."),
            (-2, "{w} chalks a saucer and fills it. The shadow of the food is eaten."),
            (-1, "{w} brings a warm lamp base. It sits on it at once."),
            (1, "{w} reaches out. It is suddenly on the other wall."),
            (-1, "{w} reads a file and ignores it. It comes closer, as cats do."),
        ],
        common: ["In shadow form it can only touch other shadows.", "Its shadow grows near a lamp and shrinks far from one."],
        rare: ["Upset, it always runs for the nearest shade. Leave it some.", "In flat, shadowless light it is only a cat, and knows it."],
        art: &["    /\\___/\\      ", "   (  o o  )     ", "   (  =^=  )     ", "    )     (   /  ", "   (_______)_/   "],
    },
    Profile {
        id: "3112",
        effects: [
            (-1, "A second person lights the case and reads the ledger. It ticks evenly."),
            (1, "{w} starts a metronome beside it. Now {w} is counting both."),
            (0, "{w} leaves a meal by the case. It goes cold at the normal speed."),
            (2, "{w} turns the crown one click. {w}'s tea is suddenly cold."),
            (1, "{w} picks it up alone. It feels warm, and very easy to wind."),
            (-1, "{w} clamps the crown and steps back. Tick. Tick."),
        ],
        common: ["It always shows the right time, whatever it has just done.", "Nothing happens unless someone turns the crown."],
        rare: ["The holder ages by every hour they live through.", "The last part of the turn must stay blocked. Keep the collar on."],
        art: &["       (o)       ", "     .-'\"'-.     ", "    /  12   \\    ", "   |    \\__  |   ", "    \\   6   /    ", "     '-...-'     "],
    },
    Profile {
        id: "5167",
        effects: [
            (0, "{w} lights the end of the table. It is still facing away."),
            (-2, "{w} counts the people in the room out loud. The chair looks emptier."),
            (1, "{w} sets a plate for it. Now it has a place here."),
            (-1, "{w} takes the spare chair away. There is one fewer to fill."),
            (2, "{w} sits down across from it and says: \"Yes. I think so too.\""),
            (1, "Nobody speaks. {w} feels that someone is waiting for an answer."),
        ],
        common: ["Nobody has ever seen it arrive.", "Its clothes belong to someone the witness knows. Nearly."],
        rare: ["The urge to answer it grows with the silence.", "It is always the one extra. An exact count leaves it no room."],
        art: &["      .---.      ", "     /     \\     ", "     \\     /     ", "    .-'---'-.    ", "    | |   | |    ", "    |_|___|_|    "],
    },
    Profile {
        id: "0731",
        effects: [
            (0, "{w} shines a lamp on the handset. No number on the display."),
            (2, "It rings. {w} picks up. \"Hello? Who is this?\" Then it says {w}'s name."),
            (-2, "{w} puts the handset in the bread bin. The ringing stops."),
            (1, "{w} lays out the phone bill: a three-minute call, to this very number."),
            (1, "{w} says their middle name near the phone. The line clicks."),
            (-1, "{w} lets it ring out. Eleven rings, then nothing."),
        ],
        common: ["The number never shows in the call history.", "Every call ends at exactly three minutes."],
        rare: ["The second time, it says: \"I am closer now.\"", "It repeats things {w} never told anyone. Never give it a name."],
        art: &["    .---------.  ", "   /  .-----.  \\ ", "  |__/  ___  \\__|", "     | (123) |   ", "     | (456) |   ", "     '-------'   "],
    },
    Profile {
        id: "3947",
        effects: [
            (2, "{w} flips the lights. The picture skips. He is closer."),
            (1, "{w} tunes a radio to 103.4. Something breathes in the noise."),
            (0, "{w} leaves food by the set. He doesn't look at it."),
            (-2, "{w} lays a cloth over the set. The hiss drops to nothing."),
            (0, "{w} walks up to the screen. He doesn't move. The picture is holding."),
            (-1, "{w} touches nothing. The signal holds, and so does he."),
        ],
        common: ["He only shows in true static, never in a clean picture.", "Recordings of the test show nothing but static."],
        rare: ["He moves on each cut or skip, and only then.", "Switching the set off is not a cut. A set coming back on is."],
        art: &["  .-------------.", "  |:.::.##.:::.:|", "  |.::.####.:.::|", "  |::.:.##.::.:.|", "  |.::######::.:|", "  '-------------'"],
    },
    Profile {
        id: "0466",
        effects: [
            (0, "{w} changes the lighting. The speaker goes on talking."),
            (2, "{w} speeds up the tape. It reads out tomorrow's schedule."),
            (0, "{w} eats lunch in there. Lunch takes four hours, by the log."),
            (-1, "{w} puts a pen down and looks at the desk, like in the school drill."),
            (1, "{w} leans in to listen. \"You... are... still... here...\""),
            (-2, "{w} cuts the speaker at the wall. A silence that holds."),
        ],
        common: ["Recordings play back as an ordinary schedule.", "It starts at a normal pace. Listening is what slows it."],
        rare: ["There is a second, lower voice under the first.", "Two minutes of listening is the limit. After that, hours go."],
        art: &["   ___________   ", "  |  .-----.  |  ", "  | /  ___  \\ |  ", "  | | (___) | |  ", "  | \\       / |  ", "  |__'-----'__|  "],
    },
    Profile {
        id: "0494",
        effects: [
            (1, "{w} turns the lights off. The mirror stays lit."),
            (1, "{w} speaks. The reflection says it too, a little late."),
            (0, "{w} leaves a tray by the mirror. In the mirror, it's empty."),
            (-2, "{w} covers the mirror with a sheet. The room feels larger."),
            (0, "{w} stands in front of her. \"Is this better?\""),
            (2, "{w} sits alone with her, saying nothing. The reflection smiles first."),
        ],
        common: ["She only shows once the reflection is out of step.", "The frame is warm, and has a ward lot number on the back."],
        rare: ["She goes to whoever is alone and upset.", "A clear refusal, out loud, ends it every time."],
        art: &["     .-----.     ", "    / .---. \\    ", "   | ( - - ) |   ", "   |  \\ ~ /  |   ", "   | /|+++|\\ |   ", "    \\_______/    "],
    },
    Profile {
        id: "2301",
        effects: [
            (-1, "{w} lights the room like a platform with a train due. He checks the time."),
            (-2, "A second voice joins {w} on the intercom. He only deals with people alone."),
            (0, "{w} brings their own flask. He nods at it politely."),
            (1, "{w} takes one of the cups to be analysed. He has two again."),
            (0, "{w} walks up to him. \"You look cold,\" he says, and holds out a cup."),
            (2, "{w} says nothing. He takes it for a yes, until the intercom says no."),
        ],
        common: ["He never drinks from his own cup.", "The cameras show the visitor alone in the room."],
        rare: ["To him, saying nothing is an answer. It means yes.", "He has never followed anyone who refused clearly."],
        art: &["      _____      ", "     |_____|     ", "    (  . .  )    ", "   .-'--v--'-.   ", "  u|    :    |u  ", "   |____:____|   "],
    },
    Profile {
        id: "6120",
        effects: [
            (0, "{w} lights the tanks. The legs fold in, all of them."),
            (2, "{w} taps the tank. It crosses the glass in jerks, all at once."),
            (-1, "{w} feeds it. It coils around the meat and stops moving."),
            (-2, "{w} changes a dressing in front of it. Nothing open, nothing to enter."),
            (1, "{w} lays a bare hand on the glass. It finds the scratch on the thumb."),
            (-1, "{w} keeps quiet and slow. It settles at the bottom."),
        ],
        common: ["Each one fits its last host, and has never shrunk since.", "It wants a body to live in, nothing more. There's no malice."],
        rare: ["It goes for open wounds first, then sleeping mouths.", "Noise sets it off. Stillness is what lets it rest."],
        art: &["  .------------. ", "  |  ,;,;,;,   | ", "  | (o=====,;  | ", "  |  ';';'=\\\\; | ", "  |    ;,==//; | ", "  '------------' "],
    },
    Profile {
        id: "8512",
        effects: [
            (0, "{w} lights its badge. The photo is still blurred."),
            (2, "{w} calls it by a name from the roster. It answers."),
            (-1, "{w} brings two coffees. It says thanks, and seems to mean it."),
            (-2, "{w} pins up tonight's roster, every post filled. It clocks out."),
            (1, "{w} reads the badge up close. The job title is {w}'s own."),
            (1, "{w} leaves a post empty to see. It's already standing there."),
        ],
        common: ["It knows the canteen menu, and who takes sugar.", "Its time card goes back further than the building."],
        rare: ["It can only take a post that's empty.", "A name from the roster is something it can keep."],
        art: &["      .---.      ", "     ( ~~~ )     ", "    .-'---'-.    ", "    |  [::] |    ", "    |       |    ", "    '-|---|-'    "],
    },
    Profile {
        id: "1120",
        effects: [
            (1, "{w} lights the floor. The prints turn away, toward the dark bunks."),
            (-2, "{w} rings the wake-up bell. The prints stop mid-step."),
            (0, "{w} leaves a tray by the door. The prints walk around it."),
            (-2, "{w} makes up an empty bunk and turns the blanket down. The prints climb in."),
            (1, "{w} stands in the prints. They're warm, and {w} feels very tired."),
            (2, "{w} sits still and lets their eyes close. The prints come straight over."),
        ],
        common: ["Bare feet, always the same size. Nobody has seen them being made.", "The water in them is warm, and tastes of salt."],
        rare: ["Restless at night, it goes to whoever is sleeping nearest.", "Anyone woken before it reaches them is no use to it."],
        art: &["        .oO      ", "       (   )     ", "        '-'  .oO ", "   .oO      (   )", "  (   )      '-' ", "   '-'           "],
    },
    Profile {
        id: "7312",
        effects: [
            (0, "{w} kills the lights. Two red points shine anyway."),
            (-2, "{w} runs an engine in the next room. The air moves. It sinks."),
            (0, "{w} throws in meat. In the morning it's still there."),
            (-1, "{w} sets a fan over the basin. The sand won't hold a shape."),
            (1, "{w} walks closer, and blinks. So has it."),
            (2, "{w} stops the fans. The air dies, and the eyes are nearer."),
        ],
        common: ["No camera has ever caught more than its eyes.", "It leaves spirals in the sand, made from below."],
        rare: ["It moves only when nobody is looking. A blink is enough.", "Two watchers, blinking in turn, can hold it all night."],
        art: &["                 ", "     *     *     ", "                 ", "  ~~.~~~~~~~.~~  ", " .~  ~.~~~.~  ~. ", "~  .~   ~   ~.  ~"],
    },
];

pub fn profile(id: &str) -> &'static Profile {
    PROFILES.iter().find(|p| p.id == id).expect("anomaly without a test profile")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::KINDS;

    #[test]
    fn every_anomaly_can_be_angered_and_calmed_in_two_ways() {
        for k in KINDS {
            let p = profile(k.id);
            // Approach is a test of nerve for these two: refusing calms them.
            let nerve = matches!(k.id, "0494" | "2301") as usize;
            assert!(p.effects.iter().filter(|e| e.0 > 0).count() >= 2, "{} can't be provoked", k.name);
            assert!(p.effects.iter().filter(|e| e.0 < 0).count() + nerve >= 2, "{} can't be calmed", k.name);
        }
    }

    #[test]
    fn texts_and_portraits_fit_the_screen() {
        for p in PROFILES {
            for (_, t) in &p.effects {
                assert!(t.chars().count() <= 84, "{}: {t}", p.id);
            }
            for t in p.common.iter().chain(&p.rare) {
                assert!(t.chars().count() <= 70, "{}: {t}", p.id);
            }
            assert!(p.art.len() <= 6);
            for l in p.art {
                assert_eq!(l.chars().count(), 17, "{}: {l:?}", p.id);
            }
        }
    }
}
