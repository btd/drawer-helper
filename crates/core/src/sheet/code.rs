//! The text in the code of a page: the primer, and the paints in the order of their boxes.

use crate::swatches::PaintId;

const KIND: &str = "PH";
const VERSION: u32 = 1;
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

pub fn write(paints: &[PaintId]) -> String {
    let mut text = format!("{KIND}{VERSION}");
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

/// The paints as they are written in the code, in capital letters.
pub fn read(text: &str) -> Result<Vec<PaintId>, CodeProblem> {
    let rest = text.strip_prefix(KIND).ok_or(CodeProblem::Other)?;
    let (version, rest) = rest.split_once(PART).ok_or(CodeProblem::Other)?;
    let version: u32 = version.parse().map_err(|_| CodeProblem::Other)?;
    if version > VERSION {
        return Err(CodeProblem::Newer);
    }
    read_paints(rest).ok_or(CodeProblem::Damaged)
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
