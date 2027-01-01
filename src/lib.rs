//! Lift one NMEA 0183 VBW sentence into ground facts.
//!
//! The checksum is required. A rejected sentence yields no facts.
//! Water and ground speeds are integer thousandths of a knot.
//! Longitudinal, transverse, and status stay separate. Water speed is
//! not `sog_milliknots` and not VHW `water_kn_e3`.
//!
//! ```
//! use nmea_vbw::{lift_sentence, Arg, Lifted};
//!
//! let line = "$VDVBW,10.0,0.5,A,11.0,-0.6,A*7E";
//! match lift_sentence("nmea1", line) {
//!     Lifted::Facts(facts) => {
//!         let water = facts.iter().find(|fact| fact.pred == "vbw_water_long_e3").unwrap();
//!         assert_eq!(water.args[1], Arg::Int(10000));
//!     }
//!     Lifted::Rejected(reason) => panic!("{reason:?}"),
//! }
//! ```

#![forbid(unsafe_code)]

/// One ground fact, written so another crate can parse the text form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub pred: String,
    pub args: Vec<Arg>,
    pub source_id: String,
    pub sentence: String,
}

/// Fact argument. Integers stay integers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    Atom(String),
    Int(i64),
}

/// Why a sentence produced no facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reject {
    MissingDollar,
    MissingChecksum,
    BadChecksum { expected: u8, found: u8 },
    UnknownSentence(String),
    Malformed(String),
}

/// Result of lifting one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lifted {
    Facts(Vec<Fact>),
    Rejected(Reject),
}

/// VBW status letters accepted by this crate.
pub const VBW_STATUS_LETTERS: &str = "AV";

/// Lift every non-empty line. Ids are `nmea1`, `nmea2`, ... in acceptance order.
/// Rejected lines keep their line number and do not consume an id.
pub fn lift_log(text: &str) -> Vec<(usize, Lifted)> {
    let mut next = 1usize;
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let id = format!("nmea{next}");
        let lifted = lift_sentence(&id, line);
        if matches!(lifted, Lifted::Facts(_)) {
            next += 1;
        }
        out.push((index + 1, lifted));
    }
    out
}

/// Lift one sentence. `source_id` is copied onto every fact.
pub fn lift_sentence(source_id: &str, line: &str) -> Lifted {
    let line = line.trim();
    let Some(body) = line.strip_prefix('$') else {
        return Lifted::Rejected(Reject::MissingDollar);
    };
    let Some((payload, checksum_text)) = body.split_once('*') else {
        return Lifted::Rejected(Reject::MissingChecksum);
    };
    if checksum_text.len() != 2 || payload.contains('*') {
        return Lifted::Rejected(Reject::Malformed("checksum field".into()));
    }
    let Ok(found) = u8::from_str_radix(checksum_text, 16) else {
        return Lifted::Rejected(Reject::Malformed("checksum digits".into()));
    };
    let expected = xor_checksum(payload);
    if expected != found {
        return Lifted::Rejected(Reject::BadChecksum { expected, found });
    }
    let mut fields = payload.split(',');
    let Some(address) = fields.next() else {
        return Lifted::Rejected(Reject::Malformed("empty address".into()));
    };
    if address.len() != 5 || !address.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Lifted::Rejected(Reject::Malformed("address".into()));
    }
    let talker = &address[..2];
    let sentence = &address[2..];
    let fields: Vec<&str> = fields.collect();
    let parsed = match sentence {
        "VBW" => parse_vbw(source_id, line, talker, &fields),
        other => return Lifted::Rejected(Reject::UnknownSentence(other.to_string())),
    };
    match parsed {
        Ok(facts) => Lifted::Facts(facts),
        Err(reason) => Lifted::Rejected(Reject::Malformed(reason)),
    }
}

/// XOR of the payload bytes. The payload excludes `$` and `*hh`.
pub fn xor_checksum(payload: &str) -> u8 {
    payload.bytes().fold(0u8, |acc, byte| acc ^ byte)
}

/// Render facts as lines ending in `.` so a fact file can be loaded elsewhere.
pub fn facts_as_lines(facts: &[Fact]) -> String {
    let mut out = String::new();
    for fact in facts {
        out.push_str(&fact.pred);
        out.push('(');
        for (i, arg) in fact.args.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            match arg {
                Arg::Atom(text) => {
                    out.push('\'');
                    out.push_str(&text.replace('\'', "''"));
                    out.push('\'');
                }
                Arg::Int(value) => out.push_str(&value.to_string()),
            }
        }
        out.push_str(").\n");
    }
    out
}

fn fact(pred: &str, args: Vec<Arg>, source_id: &str, sentence: &str) -> Fact {
    Fact {
        pred: pred.to_string(),
        args,
        source_id: source_id.to_string(),
        sentence: sentence.to_string(),
    }
}

fn atom(text: &str) -> Arg {
    Arg::Atom(text.to_string())
}

fn field<'a>(fields: &'a [&str], index: usize) -> &'a str {
    fields.get(index).copied().unwrap_or("")
}

fn parse_vbw(
    source_id: &str,
    line: &str,
    talker: &str,
    fields: &[&str],
) -> Result<Vec<Fact>, String> {
    let water_status = field(fields, 2);
    let ground_status = field(fields, 5);
    check_status(water_status, "VBW water status")?;
    check_status(ground_status, "VBW ground status")?;

    let mut facts = vec![fact(
        "sentence",
        vec![atom(source_id), atom("vbw"), atom(talker)],
        source_id,
        line,
    )];
    push_speed(
        &mut facts,
        source_id,
        line,
        field(fields, 0),
        "vbw_water_long_e3",
        "VBW longitudinal water",
    )?;
    push_speed(
        &mut facts,
        source_id,
        line,
        field(fields, 1),
        "vbw_water_trans_e3",
        "VBW transverse water",
    )?;
    if !water_status.is_empty() {
        facts.push(fact(
            "vbw_water_status",
            vec![atom(source_id), atom(water_status)],
            source_id,
            line,
        ));
    }
    push_speed(
        &mut facts,
        source_id,
        line,
        field(fields, 3),
        "vbw_ground_long_e3",
        "VBW longitudinal ground",
    )?;
    push_speed(
        &mut facts,
        source_id,
        line,
        field(fields, 4),
        "vbw_ground_trans_e3",
        "VBW transverse ground",
    )?;
    if !ground_status.is_empty() {
        facts.push(fact(
            "vbw_ground_status",
            vec![atom(source_id), atom(ground_status)],
            source_id,
            line,
        ));
    }
    facts.push(fact(
        "lifted_from",
        vec![atom(source_id), atom(line)],
        source_id,
        line,
    ));
    Ok(facts)
}

fn check_status(status: &str, name: &str) -> Result<(), String> {
    if !status.is_empty() && status != "A" && status != "V" {
        return Err(name.into());
    }
    Ok(())
}

fn push_speed(
    facts: &mut Vec<Fact>,
    source_id: &str,
    line: &str,
    text: &str,
    pred: &str,
    name: &str,
) -> Result<(), String> {
    if text.is_empty() {
        return Ok(());
    }
    let thousandths = parse_signed_decimal_scaled(text, 3).map_err(|_| name.to_string())?;
    facts.push(fact(
        pred,
        vec![atom(source_id), Arg::Int(thousandths)],
        source_id,
        line,
    ));
    Ok(())
}

fn parse_signed_decimal_scaled(text: &str, scale: u32) -> Result<i64, ()> {
    if text.is_empty() {
        return Err(());
    }
    let (sign, digits) = if let Some(rest) = text.strip_prefix('-') {
        (-1i64, rest)
    } else {
        (1i64, text)
    };
    if digits.is_empty() || digits.starts_with('+') {
        return Err(());
    }
    let (whole, frac) = match digits.split_once('.') {
        Some((whole, frac)) => (whole, frac),
        None => (digits, ""),
    };
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    if !frac.bytes().all(|b| b.is_ascii_digit()) || frac.len() as u32 > scale {
        return Err(());
    }
    let mut value: i64 = whole.parse().map_err(|_| ())?;
    let mut frac_value: i64 = if frac.is_empty() {
        0
    } else {
        frac.parse().map_err(|_| ())?
    };
    for _ in frac.len() as u32..scale {
        frac_value *= 10;
    }
    for _ in 0..scale {
        value = value.checked_mul(10).ok_or(())?;
    }
    value = value.checked_add(frac_value).ok_or(())?;
    value.checked_mul(sign).ok_or(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_vbw_checksum_matches() {
        let line = "$VDVBW,10.0,0.5,A,11.0,-0.6,A*7E";
        match lift_sentence("nmea1", line) {
            Lifted::Facts(facts) => {
                let water = facts
                    .iter()
                    .find(|f| f.pred == "vbw_water_long_e3")
                    .unwrap();
                assert_eq!(water.args[1], Arg::Int(10000));
                let ground = facts
                    .iter()
                    .find(|f| f.pred == "vbw_ground_long_e3")
                    .unwrap();
                assert_eq!(ground.args[1], Arg::Int(11000));
                assert!(facts.iter().all(|f| f.pred != "sog_milliknots"));
                assert!(facts.iter().all(|f| f.pred != "water_kn_e3"));
                assert!(facts
                    .iter()
                    .all(|f| f.source_id == "nmea1" && f.sentence == line));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn missing_speed_is_not_zero() {
        match lift_sentence("nmea1", "$VDVBW,,0.5,A,11.0,-0.6,A*61") {
            Lifted::Facts(facts) => {
                assert!(facts.iter().all(|f| f.pred != "vbw_water_long_e3"));
                let trans = facts
                    .iter()
                    .find(|f| f.pred == "vbw_water_trans_e3")
                    .unwrap();
                assert_eq!(trans.args[1], Arg::Int(500));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn water_and_ground_status_stay_separate() {
        match lift_sentence("nmea1", "$VDVBW,10.0,0.5,V,11.0,-0.6,V*7E") {
            Lifted::Facts(facts) => {
                let water = facts.iter().find(|f| f.pred == "vbw_water_status").unwrap();
                let ground = facts
                    .iter()
                    .find(|f| f.pred == "vbw_ground_status")
                    .unwrap();
                assert_eq!(water.args[1], Arg::Atom("V".into()));
                assert_eq!(ground.args[1], Arg::Atom("V".into()));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn bad_checksum_emits_no_facts() {
        match lift_sentence("nmea1", "$VDVBW,10.0,0.5,A,11.0,-0.6,A*00") {
            Lifted::Rejected(Reject::BadChecksum { expected, found }) => {
                assert_eq!(found, 0);
                assert_eq!(expected, 0x7E);
            }
            other => panic!("{other:?}"),
        }
    }
}
