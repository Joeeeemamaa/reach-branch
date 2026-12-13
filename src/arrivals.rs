//! New arrivals: the one-line clue on a sealed file, and how anomalies affect the room next door.

/// What the escort team wrote on the sealed file.
pub fn clue(id: &str) -> &'static str {
    match id {
        "8840" => "\"Keep the lamp lit. Do not swap the lamp.\"",
        "4418" => "\"The carrier is empty. It came anyway.\"",
        "3112" => "\"Two people to carry it. Neither of them alone.\"",
        "5167" => "\"Three of us loaded the truck. Four of us signed.\"",
        "0731" => "\"It rang the whole way here. We let it ring.\"",
        "3947" => "\"Do not let the truck's power cut out again.\"",
        "0466" => "\"A short drive. It took us all night.\"",
        "0494" => "\"Transported covered. Do not let the new one cry near it.\"",
        "2301" => "\"He was very polite. Say no thank you.\"",
        "6120" => "\"Check your hands for cuts before you open this.\"",
        "8512" => "\"The driver's relief was already in the cab.\"",
        "1120" => "\"Nobody slept in the van. Whoever dozed off is in the hospital.\"",
        "7312" => "\"Fan on at all times. We took turns blinking.\"",
        _ => "\"No notes.\"",
    }
}

pub struct Neighbour {
    pub from: &'static str,
    pub to: &'static str,
    /// Overnight mood change for `to`.
    pub effect: i8,
    pub text: &'static str,
}

const fn n(from: &'static str, to: &'static str, effect: i8, text: &'static str) -> Neighbour {
    Neighbour { from, to, effect, text }
}

/// Overnight effects between adjacent rooms (side by side, or one above the other).
pub static NEIGHBOURS: &[Neighbour] = &[
    n("8840", "3947", 1, "The moth pulls at the wing's power. Next door, the picture skips."),
    n("8840", "4418", -1, "The moth's lamp throws long shadows. The cat sleeps in all of them."),
    n("4418", "6120", -1, "The cat sits by the tanks all night. Nothing in them moves."),
    n("4418", "7312", -1, "Something alive is purring next door. The eyes stay low."),
    n("3947", "0731", 1, "The signal cuts, and the phone next door rings back."),
    n("0731", "0466", 1, "The phone is off the hook. The slow voice has found a second line."),
    n("0466", "8512", 1, "The night crew lost two hours. Somebody covered for them."),
    n("5167", "8512", -1, "The headcount is one over. There's no gap for the Second Shift."),
    n("8512", "2301", -1, "There's always someone on shift next door. He can't find anyone alone."),
    n("5167", "0494", 1, "The mirror shows the chair next door, and who is sitting in it."),
    n("0494", "0731", 1, "The reflection picks up the phone a second before it rings."),
    n("2301", "5167", -1, "Two cups, two seats. The Guest's chair stays empty tonight."),
    n("3112", "0466", 1, "The watch ticks through the wall. The voice slows down to match it."),
    n("6120", "4418", 1, "Scratching from the tanks. The cat's fur won't lie flat."),
    n("7312", "8840", 1, "The air next door is dead still. The moth's lamp burns straight up."),
    n("7312", "6120", -1, "The stillness spreads. The tanks go quiet."),
    n("0731", "1120", -1, "The phone next door rings all night. Nobody sleeps, and the prints stop."),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::KINDS;

    #[test]
    fn every_anomaly_has_a_clue_and_a_neighbour_effect() {
        for k in KINDS {
            assert_ne!(clue(k.id), clue("none"), "{}", k.name);
            assert!(clue(k.id).chars().count() <= 66);
            assert!(NEIGHBOURS.iter().any(|n| n.from == k.id || n.to == k.id), "{}", k.name);
        }
        for n in NEIGHBOURS {
            crate::data::kind(n.from);
            crate::data::kind(n.to);
            assert!(n.text.chars().count() <= 78, "{}", n.text);
        }
    }
}
