//! The text in the code of a page: the primer, and the paints and mixes in the order of their boxes.

use std::fmt::Write as _;

use crate::{
    solver::{MAX_DROPS, MAX_PAINTS},
    swatches::{PaintId, Part},
};

const KIND: &str = "PH";
/// Of a page without mixes.
const PLAIN: u32 = 1;
const WITH_MIXES: u32 = 2;
/// Between the number of paints with a box and the mixes.
const MIX: char = '/';
const AND: char = '.';
/// Between drops and the number of the paint.
const OF: char = '-';
/// Between makers and their codes.
const PART: char = ':';
const NEXT: char = '+';
/// Before a code that does not continue the one before.
const WHOLE: char = '*';
const ESCAPE: char = '%';

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeProblem {
    /// It is no code of a swatch sheet.
    Other,
    Newer,
    Damaged,
}

/// What a page says about itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Printed {
    pub primer: PaintId,
    /// Those with a box.
    pub paints: Vec<PaintId>,
    /// Their boxes come after those of the paints.
    pub mixes: Vec<Vec<Part>>,
}

pub fn write(page: &Printed) -> String {
    let mut paints = vec![page.primer.clone()];
    paints.extend(page.paints.iter().cloned());
    if page.mixes.is_empty() {
        return format!("{KIND}{PLAIN}{}", write_paints(&paints));
    }
    let mut mixes = String::new();
    for parts in &page.mixes {
        for (index, part) in parts.iter().enumerate() {
            let is_it = |p: &PaintId| p.vendor == part.vendor && p.code == part.code;
            let number = paints.iter().position(is_it).unwrap_or_else(|| {
                paints.push(PaintId {
                    vendor: part.vendor.clone(),
                    code: part.code.clone(),
                });
                paints.len() - 1
            });
            let before = if index == 0 { MIX } else { AND };
            write!(mixes, "{before}{}{OF}{number}", part.drops).expect("writing to a string");
        }
    }
    let boxes = page.paints.len();
    format!(
        "{KIND}{WITH_MIXES}{PART}{boxes}{mixes}{}",
        write_paints(&paints)
    )
}

fn write_paints(paints: &[PaintId]) -> String {
    let mut text = String::new();
    let mut before: Option<(&str, Vec<char>)> = None;
    for paint in paints {
        // Capital letters need less room in the code.
        let code: Vec<char> = paint.code.to_ascii_uppercase().chars().collect();
        let same_maker = before.as_ref().filter(|(maker, _)| *maker == paint.vendor);
        if let Some((_, last)) = same_maker {
            text.push(NEXT);
            if code.len() == last.len() {
                let same = code.iter().zip(last).take_while(|(a, b)| a == b).count();
                escape(&code[same.min(code.len().saturating_sub(1))..], &mut text);
            } else {
                if code.len() < last.len() {
                    text.push(WHOLE);
                }
                escape(&code, &mut text);
            }
        } else {
            text.push(PART);
            let maker: Vec<char> = paint.vendor.to_ascii_uppercase().chars().collect();
            escape(&maker, &mut text);
            text.push(PART);
            escape(&code, &mut text);
        }
        before = Some((&paint.vendor, code));
    }
    text
}

fn escape(letters: &[char], text: &mut String) {
    for letter in letters {
        if [PART, NEXT, WHOLE, ESCAPE].contains(letter) {
            *text += &format!("{ESCAPE}{:02X}", u32::from(*letter));
        } else {
            text.push(*letter);
        }
    }
}

fn unescape(text: &str) -> Option<String> {
    let mut parts = text.split(ESCAPE);
    let mut plain = parts.next()?.to_owned();
    for part in parts {
        let letter = u8::from_str_radix(part.get(..2)?, 16).ok()?;
        plain.push(char::from(letter));
        plain += &part[2..];
    }
    Some(plain)
}

/// The page with makers and codes as they are written in the code, in capital letters.
pub fn read(text: &str) -> Result<Printed, CodeProblem> {
    let rest = text.strip_prefix(KIND).ok_or(CodeProblem::Other)?;
    let (version, rest) = rest.split_once(PART).ok_or(CodeProblem::Other)?;
    let version: u32 = version.parse().map_err(|_| CodeProblem::Other)?;
    let page = match version {
        0 | PLAIN => read_plain(rest),
        WITH_MIXES => read_with_mixes(rest),
        _ => return Err(CodeProblem::Newer),
    };
    page.ok_or(CodeProblem::Damaged)
}

fn read_plain(text: &str) -> Option<Printed> {
    let mut paints = read_paints(text)?.into_iter();
    Some(Printed {
        primer: paints.next()?,
        paints: paints.collect(),
        mixes: Vec::new(),
    })
}

fn read_with_mixes(text: &str) -> Option<Printed> {
    let (numbers, paints) = text.split_once(PART)?;
    let paints = read_paints(paints)?;
    let mut numbers = numbers.split(MIX);
    let boxes: usize = numbers.next()?.parse().ok()?;
    let mixes = numbers.map(|mix| read_mix(mix, &paints));
    let mixes: Vec<_> = mixes.collect::<Option<_>>()?;
    let (primer, others) = paints.split_first()?;
    (!mixes.is_empty()).then_some(())?;
    Some(Printed {
        primer: primer.clone(),
        paints: others.get(..boxes)?.to_vec(),
        mixes,
    })
}

fn read_mix(text: &str, paints: &[PaintId]) -> Option<Vec<Part>> {
    let mut used = Vec::new();
    let mut parts = Vec::new();
    let mut drops_in_all = 0_u32;
    for part in text.split(AND) {
        let (drops, number) = part.split_once(OF)?;
        let (drops, number): (u8, usize) = (drops.parse().ok()?, number.parse().ok()?);
        if drops == 0 || used.contains(&number) {
            return None;
        }
        drops_in_all += u32::from(drops);
        used.push(number);
        let paint = paints.get(number)?;
        parts.push(Part {
            vendor: paint.vendor.clone(),
            code: paint.code.clone(),
            drops,
        });
    }
    let is_right = (2..=MAX_PAINTS).contains(&parts.len()) && drops_in_all <= MAX_DROPS.into();
    is_right.then_some(parts)
}

fn read_paints(text: &str) -> Option<Vec<PaintId>> {
    let mut paints = Vec::new();
    let parts: Vec<&str> = text.split(PART).collect();
    for maker_and_codes in parts.chunks(2) {
        let [maker, codes] = maker_and_codes else {
            return None;
        };
        let vendor = unescape(maker).filter(|v| !v.is_empty())?;
        let mut last: Vec<char> = Vec::new();
        for code in codes.split(NEXT) {
            let whole = code.strip_prefix(WHOLE);
            let own: Vec<char> = unescape(whole.unwrap_or(code))?.chars().collect();
            if own.is_empty() {
                return None;
            }
            let kept = last.len().saturating_sub(own.len());
            let start = if whole.is_some() { 0 } else { kept };
            last.truncate(start);
            last.extend(own);
            paints.push(PaintId {
                vendor: vendor.clone(),
                code: last.iter().collect(),
            });
        }
    }
    Some(paints)
}
