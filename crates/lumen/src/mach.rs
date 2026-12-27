//! Room for a game in a program for the Mac.
//!
//! The Mac only runs what is signed, and only signs a program in which every byte belongs
//! to something: one with a game behind its end is refused. So the game becomes part of the
//! last thing in there, which is the names of its symbols. Nothing reads past the names it
//! knows of. The signature then goes behind the game.

/// How a program for a Mac of 64 bits begins. Those for others are left alone.
const MAGIC: u32 = 0xfeed_facf;
const HEADER: usize = 32;

const SYMBOLS: u32 = 0x2;
const SEGMENT: u32 = 0x19;
const SIGNATURE: u32 = 0x1d;
const SIGNATURE_SIZE: usize = 16;

/// A signature begins at a multiple of this.
pub const STEP: usize = 16;

/// A segment takes whole pages of memory. This is the larger of the two kinds.
const PAGE: u64 = 0x4000;

const STRANGE: &str = "this Lumen isn't put together as a program for the Mac should be";

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn put(bytes: &mut [u8], at: usize, number: &[u8]) {
    bytes[at..at + number.len()].copy_from_slice(number);
}

/// Whether this is a program for the Mac.
pub fn is(program: &[u8]) -> bool {
    number(program, 0) == Some(MAGIC)
}

/// How a file begins that has a program for each kind of Mac in it. Its numbers are written the
/// other way around.
const UNIVERSAL: [u8; 4] = [0xca, 0xfe, 0xba, 0xbe];
const PART: usize = 20;

/// The processor of a Mac: Apple's own, or one from Intel.
const OWN: u32 = if cfg!(target_arch = "aarch64") { 0x0100_000c } else { 0x0100_0007 };

/// Whether this is a program for every Mac.
pub fn is_universal(program: &[u8]) -> bool {
    // A program of Java begins the same, with its version where the count of parts is here.
    program.starts_with(&UNIVERSAL)
        && other(program, 4).is_some_and(|parts| (1..16).contains(&parts))
}

fn other(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// Leaves of a program for every Mac the one for this kind.
pub fn keep_own(program: &mut Vec<u8>) {
    if !is_universal(program) {
        return;
    }
    let parts = other(program, 4).unwrap_or(0) as usize;
    let own = (0..parts).map(|part| 8 + part * PART).find(|at| other(program, *at) == Some(OWN));
    let place = own.and_then(|at| {
        let start = other(program, at + 8)? as usize;
        let end = start.checked_add(other(program, at + 12)? as usize)?;
        (end <= program.len()).then_some((start, end))
    });
    if let Some((start, end)) = place {
        program.truncate(end);
        program.drain(..start);
    }
}

/// How much of a program has to be read for what is asked here, given how it begins.
pub fn head(start: &[u8]) -> usize {
    let size = number(start, 20).filter(|_| is(start));
    size.map_or(0, |size| HEADER + size as usize)
}

/// Where in the program the commands are that tell a Mac how to load it, and which they are.
fn commands(program: &[u8]) -> Vec<(usize, u32)> {
    let mut found = Vec::new();
    let mut at = HEADER;
    let count = number(program, 16).filter(|_| is(program)).unwrap_or(0);
    for _ in 0..count {
        let (Some(kind), Some(size)) = (number(program, at), number(program, at + 4)) else {
            break;
        };
        // One of no size would be read forever.
        if size < 8 {
            break;
        }
        found.push((at, kind));
        at += size as usize;
    }
    found
}

fn find(program: &[u8], kind: u32) -> Option<usize> {
    commands(program).iter().find(|(_, found)| *found == kind).map(|(at, _)| *at)
}

/// Where the signature begins, if there is one. Only the head of the program is needed.
pub fn signature(program: &[u8]) -> Option<usize> {
    number(program, find(program, SIGNATURE)? + 8).map(|at| at as usize)
}

/// Takes the signature out.
pub fn unsign(program: &mut Vec<u8>) -> Result<(), String> {
    let Some(start) = signature(program) else { return Ok(()) };
    let found = commands(program);
    // It is always last, both of the commands and in the file.
    let Some((at, SIGNATURE)) = found.last().copied() else { return Err(STRANGE.to_owned()) };
    if start > program.len() || head(program) != at + SIGNATURE_SIZE {
        return Err(STRANGE.to_owned());
    }
    program[at..at + SIGNATURE_SIZE].fill(0);
    let size = at - HEADER;
    put(program, 16, &(found.len() as u32 - 1).to_le_bytes());
    put(program, 20, &(size as u32).to_le_bytes());
    program.truncate(start);
    Ok(())
}

/// Makes everything behind the end of an unsigned program a part of it.
pub fn cover(program: &mut [u8]) -> Result<(), String> {
    let strange = || STRANGE.to_owned();
    let size = program.len();
    let symbols = find(program, SYMBOLS).ok_or_else(strange)?;
    let names = number(program, symbols + 16).ok_or_else(strange)? as usize;
    let last = commands(program)
        .into_iter()
        .find(|(at, kind)| *kind == SEGMENT && program[at + 8..].starts_with(b"__LINKEDIT\0"))
        .ok_or_else(strange)?
        .0;
    let start = program.get(last + 40..last + 48).ok_or_else(strange)?;
    let start = u64::from_le_bytes(start.try_into().expect("it is eight bytes"));
    let names = u32::try_from(size.checked_sub(names).ok_or_else(strange)?)
        .map_err(|_| "the game is too large to be in a program; use `lumen package`".to_owned())?;
    let linked = (size as u64).checked_sub(start).ok_or_else(strange)?;
    put(program, symbols + 20, &names.to_le_bytes());
    put(program, last + 32, &linked.next_multiple_of(PAGE).to_le_bytes());
    put(program, last + 48, &linked.to_le_bytes());
    Ok(())
}

/// The tests of `archive` use these programs too.
#[cfg(test)]
pub mod tests {
    use super::*;

    /// A program with nothing in it but what is changed here, signed or not.
    pub fn program(is_signed: bool) -> Vec<u8> {
        let numbers = |numbers: &[u32]| -> Vec<u8> {
            numbers.iter().flat_map(|number| number.to_le_bytes()).collect()
        };
        let mut commands = numbers(&[SEGMENT, 72]);
        commands.extend(b"__LINKEDIT\0\0\0\0\0\0");
        for number in [0x1_0000_0000_u64, 0x4000, 512, 64] {
            commands.extend(number.to_le_bytes());
        }
        commands.extend(numbers(&[1, 1, 0, 0]));
        // Two names' worth of symbols, and the names in the last 32 bytes.
        commands.extend(numbers(&[SYMBOLS, 24, 512, 2, 544, 32]));
        let mut count = 2;
        if is_signed {
            commands.extend(numbers(&[SIGNATURE, 16, 576, 100]));
            count += 1;
        }
        let size = commands.len() as u32;
        let mut program = numbers(&[MAGIC, 0x0100_000c, 0, 2, count, size, 0, 0]);
        program.extend(commands);
        program.resize(576, 7);
        if is_signed {
            program.resize(676, 9);
        }
        program
    }

    /// Puts something behind an unsigned program that stands for its signature.
    pub fn sign(program: &mut Vec<u8>) {
        let end = head(program);
        let start = program.len() as u32;
        for (at, number) in [SIGNATURE, 16, start, 100].into_iter().enumerate() {
            put(program, end + at * 4, &number.to_le_bytes());
        }
        let count = number(program, 16).unwrap() + 1;
        put(program, 16, &count.to_le_bytes());
        put(program, 20, &((end + SIGNATURE_SIZE - HEADER) as u32).to_le_bytes());
        program.resize(program.len() + 100, 9);
    }

    #[test]
    fn one_for_every_mac_is_taken_apart() {
        let own = program(true);
        let mut both = UNIVERSAL.to_vec();
        let other = OWN ^ 0xb;
        for number in [2, other, 0, 64, 9, 0, OWN, 3, 128, own.len() as u32, 0] {
            both.extend(number.to_be_bytes());
        }
        both.resize(128, 5);
        both.extend(&own);
        both.push(1);
        assert!(is_universal(&both) && !is_universal(&own) && !is(&both));
        // One that is cut off stays as it is.
        let mut cut = both[..300].to_vec();
        keep_own(&mut cut);
        assert_eq!(cut, both[..300]);
        keep_own(&mut both);
        assert_eq!(both, own);
        keep_own(&mut both);
        assert_eq!(both, own);
    }

    #[test]
    fn a_signature_is_taken_out_whole() {
        let mut signed = program(true);
        assert_eq!(signature(&signed), Some(576));
        assert_eq!(signature(&signed[..head(&signed)]), Some(576));
        unsign(&mut signed).unwrap();
        assert_eq!(signed.len(), 576);
        assert_eq!(signature(&signed), None);
        assert_eq!(head(&signed), head(&program(false)));
        // Without one there is nothing to do.
        let before = signed.clone();
        unsign(&mut signed).unwrap();
        assert_eq!(signed, before);
    }

    #[test]
    fn what_is_added_belongs_to_the_program() {
        let mut program = program(false);
        program.resize(40_000, 1);
        cover(&mut program).unwrap();
        let symbols = find(&program, SYMBOLS).unwrap();
        assert_eq!(number(&program, symbols + 16), Some(544));
        assert_eq!(number(&program, symbols + 20), Some(40_000 - 544));
        let segment = find(&program, SEGMENT).unwrap();
        assert_eq!(number(&program, segment + 32), Some(0xc000));
        assert_eq!(number(&program, segment + 48), Some(40_000 - 512));
    }

    #[test]
    fn other_programs_and_damaged_ones_are_left_alone() {
        assert!(!is(b"\x7fELF") && !is(b"") && head(b"MZ") == 0);
        assert_eq!(signature(b"\x7fELF and more"), None);
        for size in 0..program(true).len() {
            let mut cut = program(true)[..size].to_vec();
            _ = signature(&cut);
            _ = unsign(&mut cut);
            _ = cover(&mut cut);
        }
    }
}
