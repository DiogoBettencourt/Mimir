//! A name of its own for every system, worked out from its address, and back.
//!
//! [`ranks`] numbers all systems. A few rounds of sums scramble the number, so that neighbours have
//! nothing in common, and the syllables of a [`Sound`] write it down. Each step can be undone, so
//! two systems never have the same name, and a name leads straight to its system. There is no list
//! of names anywhere. The systems that can be seen from far away have the shortest ones.

use crate::{
    address::{Address, Cell},
    exact::mix,
    ranks::{self, Class},
    sounds::{ENDINGS, MIDDLES, ONSETS, Sound, VOWELS},
};

/// Names of two syllables, and the two parts of those with three.
const SHORT: u64 = (ONSETS * VOWELS * MIDDLES * ENDINGS) as u64;
const HEAD: u64 = (ONSETS * VOWELS) as u64;
const TAIL: u64 = (MIDDLES * ENDINGS) as u64;
const LONG_HEAD: u64 = HEAD * (MIDDLES * VOWELS) as u64;

/// How many rounds the numbers are scrambled for.
const ROUNDS: u64 = 4;

/// Texts that no name may have in it, in English and Portuguese. They are written backwards, so
/// that nobody has to read them.
const RUDE: &str = "suna esra hctib kcoc anoc tnuc muc kcid ekyd gaf adof edof kcuf koog noog ltih wej \
    iffak ekik adrem rgen gin izan ikap sinep ssip nrop ebup atup otup reeuq apar epar \
    ipar rater nemes xes tihs knaks gals tuls cips drat drut tawt igav knaw rohw gow pow \
    diy larac renob boob parc traf acef omoh tsecni odep vrep ssup tums nopmat ynnart \
    timov lana nooc xulk oluc knihc ogad spyg zzij gnom sisi halla susej natas";
/// What stands for a vowel in a name that would have one of those texts.
const MARKED: [(char, char); 6] = [
    ('a', 'î'),
    ('e', 'ô'),
    ('i', 'ö'),
    ('o', 'ü'),
    ('u', 'â'),
    ('y', 'ê'),
];

/// Two numbers whose product is how many names a class has. It has fewer systems than that.
fn sides(class: Class) -> (u64, u64) {
    match class {
        Class::Great => (HEAD, TAIL),
        Class::Bright => (LONG_HEAD, TAIL),
        Class::Faint => (SHORT, SHORT),
    }
}

/// Another number for each number, up to the product of `a` and `b`.
#[inline(always)]
fn scramble(number: u64, (a, b): (u64, u64)) -> u64 {
    let (mut high, mut low) = (number / b, number % b);
    for round in 0..ROUNDS / 2 {
        high = (high + mix((low << 8) | (round * 2 + 1)) % a) % a;
        low = (low + mix((high << 8) | (round * 2 + 2)) % b) % b;
    }
    high * b + low
}

fn unscramble(number: u64, (a, b): (u64, u64)) -> u64 {
    let (mut high, mut low) = (number / b, number % b);
    for round in (0..ROUNDS / 2).rev() {
        low = (low + b - mix((high << 8) | (round * 2 + 2)) % b) % b;
        high = (high + a - mix((low << 8) | (round * 2 + 1)) % a) % a;
    }
    high * b + low
}

/// The lists that the syllables of a word come from, in order.
fn parts(sound: Sound, long: bool) -> Vec<&'static [&'static str]> {
    let one = sound.syllables();
    let mut parts: Vec<&[&str]> = vec![&one.onsets, &one.vowels, &one.middles];
    if long {
        parts.extend([&one.vowels[..], &one.middles]);
    }
    parts.push(&one.endings);
    parts
}

fn word(mut number: u64, sound: Sound, long: bool) -> String {
    let parts = parts(sound, long);
    let mut picked = Vec::with_capacity(parts.len());
    for part in parts.iter().rev() {
        let count = part.len() as u64;
        picked.push(part[(number % count) as usize]);
        number /= count;
    }
    let word: String = picked.into_iter().rev().collect();
    capital(&clean(word))
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// Marks a vowel in each text that should not be there. No syllable has these letters, so the
/// name still belongs to one system only.
fn clean(mut word: String) -> String {
    for rude in RUDE.split(' ') {
        // Backwards, like the texts.
        while word.len() >= rude.len()
            && let Some(start) = (0..=word.len() - rude.len()).find(|start| {
                let part = &word.as_bytes()[*start..start + rude.len()];
                part.iter().rev().eq(rude.as_bytes())
            })
        {
            word = marked(&word, start);
        }
    }
    word
}

/// The word with the first vowel after a place marked.
fn marked(word: &str, start: usize) -> String {
    let mut done = false;
    let letters = word.char_indices().map(|(place, letter)| {
        let mark = MARKED.iter().find(|(plain, _)| *plain == letter);
        match mark {
            Some((_, mark)) if place >= start && !done => {
                done = true;
                *mark
            }
            _ => letter,
        }
    });
    letters.collect()
}

/// Small letters without marks, as names are compared.
pub fn plain(name: &str) -> String {
    let letters = name.trim().chars().flat_map(char::to_lowercase);
    let letters = letters.map(|letter| {
        let mark = MARKED.iter().find(|(_, mark)| *mark == letter);
        mark.map_or(letter, |(plain, _)| *plain)
    });
    letters.collect()
}

/// The name for a system whose own name belongs to something else already.
pub fn other(name: &str) -> String {
    capital(&marked(&name.to_lowercase(), 0))
}

/// The name of a system in a part of the galaxy with this sound.
pub fn system(address: Address, sound: Sound) -> String {
    let (class, first) = ranks::first(address.cell);
    let number = scramble(first + u64::from(address.index), sides(class));
    match class {
        Class::Great => word(number, sound, false),
        Class::Bright => word(number, sound, true),
        Class::Faint => {
            let [first, second] = [number / SHORT, number % SHORT];
            word(first, sound, false) + " " + &word(second, sound, false)
        }
    }
}

/// The system that has a name if the sound around it is the right one. It may not have a star.
pub fn find(name: &str) -> Option<(Address, Sound)> {
    let name = plain(name);
    Sound::ALL.into_iter().find_map(|sound| {
        let number = |word: &str, long| {
            let mut found = Vec::new();
            fitting(&parts(sound, long), word, true, 0, &mut found);
            found.first().map(|(number, _)| *number)
        };
        let (class, number) = match name.split_once(' ') {
            Some((first, second)) => {
                let number = number(first, false)? * SHORT + number(second, false)?;
                (Class::Faint, number)
            }
            None => match number(&name, false) {
                Some(number) => (Class::Great, number),
                None => (Class::Bright, number(&name, true)?),
            },
        };
        let address = ranks::address(class, unscramble(number, sides(class)))?;
        Some((address, sound))
    })
}

/// Collects the numbers of all words that begin with a text, or are the `whole` text, as the first
/// of each run and the one after its last.
fn fitting(parts: &[&[&str]], text: &str, whole: bool, first: u64, found: &mut Vec<(u64, u64)>) {
    let Some((part, rest)) = parts.split_first() else {
        if text.is_empty() {
            found.push((first, first + 1));
        }
        return;
    };
    let below: u64 = rest.iter().map(|part| part.len() as u64).product();
    if text.is_empty() && !whole {
        found.push((first, first + below * part.len() as u64));
        return;
    }
    for (one, first) in part.iter().zip((0..).map(|place| first + place * below)) {
        if let Some(text) = text.strip_prefix(one) {
            fitting(rest, text, whole, first, found);
        } else if !whole && one.starts_with(text) {
            found.push((first, first + below));
        }
    }
}

/// Every system whose first word is exactly the one and whose second word begins with the other,
/// anywhere in the galaxy. Some of them may not have a star.
pub fn with_words(
    first: &str,
    second: &str,
    sound: Sound,
) -> impl Iterator<Item = Address> + use<> {
    let numbers = |text: &str, whole| {
        let mut found = Vec::new();
        fitting(&parts(sound, false), &plain(text), whole, 0, &mut found);
        found.into_iter().flat_map(|(first, end)| first..end)
    };
    let seconds: Vec<_> = numbers(second, false).collect();
    let both = numbers(first, true).flat_map(move |first| {
        seconds
            .clone()
            .into_iter()
            .map(move |second| first * SHORT + second)
    });
    both.filter_map(|number| ranks::address(Class::Faint, unscramble(number, (SHORT, SHORT))))
}

/// Which names have a word that begins with what someone is looking for. All that is worked out
/// once, so that checking a system needs no text at all.
pub struct Fitting {
    /// One bit for each word of two syllables.
    short: Vec<u64>,
    /// Runs of words of three syllables.
    long: Vec<(u64, u64)>,
}

impl Fitting {
    pub fn new(text: &str, sound: Sound) -> Self {
        let text = plain(text);
        let (mut found, mut long) = (Vec::new(), Vec::new());
        fitting(&parts(sound, false), &text, false, 0, &mut found);
        fitting(&parts(sound, true), &text, false, 0, &mut long);
        let mut short = vec![0; SHORT.div_ceil(64) as usize];
        for number in found.into_iter().flat_map(|(first, end)| first..end) {
            short[(number / 64) as usize] |= 1 << (number % 64);
        }
        Self { short, long }
    }

    /// Whether any name fits.
    pub fn any(&self) -> bool {
        !self.long.is_empty() || self.short.iter().any(|one| *one != 0)
    }

    /// Checks the systems of one cube by their place in it.
    #[inline(always)]
    pub fn of(&self, cell: Cell) -> impl Fn(u16) -> bool {
        let has = |word: u64| self.short[(word / 64) as usize] >> (word % 64) & 1 == 1;
        let (class, first) = ranks::first(cell);
        move |index| {
            let number = first + u64::from(index);
            match class {
                Class::Faint => {
                    let number = scramble(number, (SHORT, SHORT));
                    has(number / SHORT) || has(number % SHORT)
                }
                Class::Bright => {
                    let number = scramble(number, (LONG_HEAD, TAIL));
                    let after = self.long.partition_point(|(first, _)| *first <= number);
                    after > 0 && number < self.long[after - 1].1
                }
                Class::Great => has(scramble(number, (HEAD, TAIL))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{address::DEEPEST, shape::Shape, stars::stars};
    use glam::DVec3;
    use std::collections::{HashMap, HashSet};

    /// Systems of all levels, around a few places.
    fn systems() -> Vec<Address> {
        let shape = Shape::new();
        let mut all = Vec::new();
        for place in [
            DVec3::new(900.0, 40.0, -300.0),
            DVec3::new(-24_100.0, -12.0, 8_000.0),
            DVec3::new(30_000.0, 60.0, 21_000.0),
        ] {
            for level in 0..=DEEPEST {
                let step = if level < 4 {
                    0.0
                } else {
                    131_072.0 / f64::from(1_u32 << level)
                };
                for next in 0..12 {
                    let place = place + DVec3::X * step * f64::from(next);
                    let Some(cell) = Cell::around(level, place) else {
                        continue;
                    };
                    stars(&shape, cell, |index, _| all.push(Address { cell, index }));
                }
            }
        }
        all.sort_unstable();
        all.dedup();
        all
    }

    #[test]
    fn a_name_leads_back_to_its_system() {
        let systems = systems();
        assert!(systems.len() > 50_000, "{}", systems.len());
        for (address, sound) in systems.iter().zip(Sound::ALL.into_iter().cycle()) {
            let name = system(*address, sound);
            assert_eq!(find(&name), Some((*address, sound)), "{name}");
            assert_eq!(find(&plain(&name)), Some((*address, sound)), "{name}");
        }
        for nothing in ["", " ", "Vesper Hold Three", "xyzzy", "123", "\u{e9}"] {
            assert_eq!(find(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn no_two_names_are_the_same() {
        let mut names = HashMap::new();
        let systems = systems();
        for sound in Sound::ALL {
            for address in systems.iter().step_by(3) {
                let before = names.insert(plain(&system(*address, sound)), (*address, sound));
                assert_eq!(before, None);
            }
        }
        let count = names
            .values()
            .map(|(address, _)| address)
            .collect::<HashSet<_>>();
        assert_eq!(names.len(), count.len() * 6);
    }

    #[test]
    fn there_are_enough_names() {
        for class in [Class::Great, Class::Bright, Class::Faint] {
            let (a, b) = sides(class);
            assert!(ranks::count(class) <= a * b, "{class:?}");
            for number in (0..a * b).step_by((a * b / 5000) as usize) {
                assert_eq!(unscramble(scramble(number, (a, b)), (a, b)), number);
            }
        }
    }

    /// One in 41 of everything that can be said with these syllables.
    #[test]
    fn no_word_is_rude_or_hard_to_read() {
        let rude: Vec<String> = RUDE
            .split(' ')
            .map(|one| one.chars().rev().collect())
            .collect();
        for sound in Sound::ALL {
            let mut marked = 0;
            for number in (0..SHORT).step_by(41) {
                let word = word(number, sound, false).to_lowercase();
                assert!(!rude.iter().any(|rude| word.contains(rude)), "{word}");
                assert!((2..=13).contains(&word.chars().count()), "{word}");
                marked += u32::from(!word.is_ascii());
                let letters = word.as_bytes();
                assert!(
                    !letters
                        .windows(3)
                        .any(|three| three.iter().all(|one| *one == three[0]))
                );
            }
            assert!(marked < SHORT as u32 / 41 / 30, "{sound:?}: {marked}");
        }
    }

    #[test]
    fn brighter_systems_have_shorter_names() {
        let mut length = [(0, 0); 3];
        for address in systems() {
            let class = ranks::first(address.cell).0 as usize;
            let name = system(address, Sound::Plain);
            assert_eq!(name.contains(' '), class == 2);
            length[class].0 += name.chars().count();
            length[class].1 += 1;
        }
        let [great, bright, faint] = length.map(|(sum, count)| sum as f32 / count as f32);
        assert!(
            great < 8.0 && bright < 11.0 && faint < 16.0,
            "{great} {bright} {faint}"
        );
    }

    #[test]
    fn names_fit_without_being_written() {
        let systems = systems();
        for sound in [Sound::Plain, Sound::Clipped] {
            let known = system(systems[systems.len() - 9], sound);
            let (first, second) = known.split_once(' ').unwrap();
            let two = with_words(first, &second[..2], sound).collect::<Vec<_>>();
            assert!(two.contains(&systems[systems.len() - 9]));
            let begins = |one: &Address| system(*one, sound).starts_with(&known[..first.len() + 3]);
            assert!(two.iter().all(begins));
            for text in ["ma", "vor", "keldo", first] {
                let fitting = Fitting::new(text, sound);
                let mut count = 0;
                for address in &systems {
                    let name = plain(&system(*address, sound));
                    let text = plain(text);
                    let expected = name.split(' ').any(|word| word.starts_with(&text));
                    count += u32::from(expected);
                    assert_eq!(
                        fitting.of(address.cell)(address.index),
                        expected,
                        "{name}, {text}"
                    );
                }
                assert!(count > 0 || text == "vor" || text == "keldo", "{text}");
                assert!(fitting.any());
            }
        }
        assert!(!Fitting::new("xyzzy", Sound::Plain).any());
    }

    /// Players write these down, so they stay as they are.
    #[test]
    fn names_are_still_the_same() {
        let sum = systems().into_iter().step_by(7).fold(0, |sum, address| {
            let name = system(address, Sound::ALL[usize::from(address.index) % 6]);
            name.bytes()
                .fold(sum, |sum, byte| mix(sum ^ u64::from(byte)))
        });
        assert_eq!(sum, 11_873_572_711_089_467_152);
    }
}
