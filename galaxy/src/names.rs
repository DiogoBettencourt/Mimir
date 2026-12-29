//! Names for star systems, made from their addresses.
//!
//! Hundreds of billions of systems cannot all have a short name of their own, so a name can come
//! up again somewhere else. The address next to it is the only one.

use crate::{address::Address, exact::mix};

const START: [&str; 48] = [
    "Al", "An", "Ar", "Bel", "Bor", "Cal", "Car", "Cor", "Dar", "Del", "Dor", "El", "Er", "Fal",
    "Fen", "Gal", "Gor", "Hal", "Hes", "Il", "Ir", "Jor", "Kel", "Kor", "Lar", "Lor", "Mar", "Mel",
    "Mor", "Nar", "Nel", "Or", "Os", "Pel", "Per", "Quor", "Ral", "Ros", "Sar", "Sel", "Sor",
    "Tal", "Tor", "Ul", "Val", "Vor", "Wen", "Zel",
];
const MIDDLE: [&str; 24] = [
    "a", "e", "i", "o", "u", "ad", "am", "and", "av", "ed", "em", "end", "id", "il", "im", "in",
    "ob", "od", "om", "ov", "ul", "um", "un", "ur",
];
const END: [&str; 48] = [
    "a", "ae", "al", "an", "ane", "ar", "ara", "as", "ath", "e", "ea", "el", "en", "ena", "er",
    "era", "es", "eth", "ia", "iel", "ien", "in", "ion", "ir", "is", "ith", "o", "ola", "on",
    "ona", "or", "ora", "os", "oth", "um", "une", "ur", "us", "yn", "ys", "mar", "dun", "gate",
    "hold", "mere", "reach", "tide", "wick",
];

/// The name of a system.
pub fn system(address: Address) -> String {
    let random = mix(address.cell.seed() ^ mix(u64::from(address.index) + 3));
    let pick =
        |list: &[&'static str], shift: u32| list[(random >> shift & 0xFFFF) as usize % list.len()];
    let mut name = pick(&START, 0).to_owned();
    if random >> 60 < 11 {
        name += pick(&MIDDLE, 16);
        // Two vowels in a row are hard to say.
        if name.ends_with(['a', 'e', 'i', 'o', 'u']) {
            let letters = ["l", "n", "r", "s", "v", "d", "th", "m"];
            name += letters[(random >> 48 & 7) as usize];
        }
    }
    name += pick(&END, 32);
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::Cell;
    use std::collections::HashSet;

    #[test]
    fn names_are_short_and_rarely_the_same() {
        let names = (0..2000).map(|index| {
            system(Address {
                cell: Cell::ALL,
                index,
            })
        });
        let names: Vec<_> = names.collect();
        assert!(names.iter().all(|name| (3..=14).contains(&name.len())));
        let different: HashSet<_> = names.iter().collect();
        assert!(different.len() > 1800, "{}", different.len());
    }
}
