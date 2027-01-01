use nmea_vbw::{facts_as_lines, lift_log, lift_sentence, xor_checksum, Arg, Lifted, Reject};

fn sentence(payload: &str) -> String {
    format!("${payload}*{:02X}", xor_checksum(payload))
}

fn int_pred(facts: &[nmea_vbw::Fact], pred: &str) -> i64 {
    match facts.iter().find(|f| f.pred == pred).map(|f| &f.args[1]) {
        Some(Arg::Int(value)) => *value,
        other => panic!("{pred}: {other:?}"),
    }
}

fn atom_pred<'a>(facts: &'a [nmea_vbw::Fact], pred: &str) -> &'a str {
    match facts.iter().find(|f| f.pred == pred).map(|f| &f.args[1]) {
        Some(Arg::Atom(value)) => value,
        other => panic!("{pred}: {other:?}"),
    }
}

fn assert_source(facts: &[nmea_vbw::Fact], source_id: &str, line: &str) {
    assert!(facts
        .iter()
        .all(|f| f.source_id == source_id && f.sentence == line));
}

fn assert_no_pred(facts: &[nmea_vbw::Fact], pred: &str) {
    assert!(facts.iter().all(|f| f.pred != pred), "unexpected {pred}");
}

#[test]
fn water_and_ground_speeds_store_integer_thousandths() {
    let line = "$VDVBW,10.0,0.5,A,11.0,-0.6,A*7E";
    match lift_sentence("nmea1", line) {
        Lifted::Facts(facts) => {
            assert_eq!(int_pred(&facts, "vbw_water_long_e3"), 10000);
            assert_eq!(int_pred(&facts, "vbw_water_trans_e3"), 500);
            assert_eq!(int_pred(&facts, "vbw_ground_long_e3"), 11000);
            assert_eq!(int_pred(&facts, "vbw_ground_trans_e3"), -600);
            assert_eq!(atom_pred(&facts, "vbw_water_status"), "A");
            assert_eq!(atom_pred(&facts, "vbw_ground_status"), "A");
            assert_source(&facts, "nmea1", line);
        }
        other => panic!("{other:?}"),
    }
}

/// First falsifier: water speed stays distinct from `sog_milliknots` and `water_kn_e3`.
#[test]
fn water_speed_is_not_sog_or_vhw_water() {
    match lift_sentence("nmea1", "$VDVBW,10.0,0.5,A,11.0,-0.6,A*7E") {
        Lifted::Facts(facts) => {
            assert_no_pred(&facts, "sog_milliknots");
            assert_no_pred(&facts, "water_kn_e3");
            assert_no_pred(&facts, "water_kmh_e3");
            assert_eq!(int_pred(&facts, "vbw_water_long_e3"), 10000);
            assert_ne!(
                int_pred(&facts, "vbw_water_long_e3"),
                int_pred(&facts, "vbw_ground_long_e3")
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_longitudinal_water_is_not_zero() {
    match lift_sentence("nmea1", "$VDVBW,,0.5,A,11.0,-0.6,A*61") {
        Lifted::Facts(facts) => {
            assert_no_pred(&facts, "vbw_water_long_e3");
            assert_eq!(int_pred(&facts, "vbw_water_trans_e3"), 500);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn longitudinal_transverse_and_status_stay_separate() {
    match lift_sentence("nmea1", "$VDVBW,10.0,0.5,V,11.0,-0.6,A*69") {
        Lifted::Facts(facts) => {
            assert_eq!(atom_pred(&facts, "vbw_water_status"), "V");
            assert_eq!(atom_pred(&facts, "vbw_ground_status"), "A");
            assert_eq!(int_pred(&facts, "vbw_water_long_e3"), 10000);
            assert_eq!(int_pred(&facts, "vbw_water_trans_e3"), 500);
            assert_eq!(int_pred(&facts, "vbw_ground_long_e3"), 11000);
            assert_eq!(int_pred(&facts, "vbw_ground_trans_e3"), -600);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_status_stays_absent() {
    match lift_sentence("nmea1", "$VDVBW,10.5,,,10.5,,*51") {
        Lifted::Facts(facts) => {
            assert_eq!(int_pred(&facts, "vbw_water_long_e3"), 10500);
            assert_eq!(int_pred(&facts, "vbw_ground_long_e3"), 10500);
            assert_no_pred(&facts, "vbw_water_status");
            assert_no_pred(&facts, "vbw_ground_status");
            assert_no_pred(&facts, "vbw_water_trans_e3");
            assert_no_pred(&facts, "vbw_ground_trans_e3");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn equal_water_and_ground_integers_stay_different_predicates() {
    match lift_sentence("nmea1", "$VDVBW,10.5,,,10.5,,*51") {
        Lifted::Facts(facts) => {
            assert_eq!(
                int_pred(&facts, "vbw_water_long_e3"),
                int_pred(&facts, "vbw_ground_long_e3")
            );
            assert!(facts.iter().any(|f| f.pred == "vbw_water_long_e3"));
            assert!(facts.iter().any(|f| f.pred == "vbw_ground_long_e3"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn bad_checksum_emits_no_facts() {
    match lift_sentence("nmea1", "$VDVBW,10.0,0.5,A,11.0,-0.6,A*00") {
        Lifted::Rejected(Reject::BadChecksum { expected, found }) => {
            assert_eq!(expected, 0x7E);
            assert_eq!(found, 0x00);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_checksum_emits_no_facts() {
    match lift_sentence("nmea1", "$VDVBW,10.0,0.5,A,11.0,-0.6,A") {
        Lifted::Rejected(Reject::MissingChecksum) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn unknown_sentence_is_rejected() {
    match lift_sentence(
        "nmea1",
        "$GPVHW,100.5,T,105.5,M,10.5,N,19.4,K*4F",
    ) {
        Lifted::Rejected(Reject::UnknownSentence(id)) => assert_eq!(id, "VHW"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn extra_fractional_digit_is_malformed() {
    match lift_sentence("nmea1", &sentence("VDVBW,10.0001,0.5,A,11.0,-0.6,A")) {
        Lifted::Rejected(Reject::Malformed(_)) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn facts_as_lines_quotes_atoms() {
    let line = "$VDVBW,10.0,0.5,A,11.0,-0.6,A*7E";
    match lift_sentence("nmea1", line) {
        Lifted::Facts(facts) => {
            let text = facts_as_lines(&facts);
            assert!(text.contains("sentence('nmea1', 'vbw', 'VD')."));
            assert!(text.contains("vbw_water_long_e3('nmea1', 10000)."));
            assert!(text.contains("vbw_ground_trans_e3('nmea1', -600)."));
            assert!(!text.contains("sog_milliknots"));
            assert!(!text.contains("water_kn_e3"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn rejected_lines_do_not_consume_ids() {
    let log = "$VDVBW,10.0,0.5,A,11.0,-0.6,A*7E\n$VDVBW,10.0,0.5,A,11.0,-0.6,A*00\n$VDVBW,,0.5,A,11.0,-0.6,A*61\n";
    let lifted = lift_log(log);
    let ids: Vec<_> = lifted
        .iter()
        .filter_map(|(_, item)| match item {
            Lifted::Facts(facts) => Some(facts[0].source_id.clone()),
            Lifted::Rejected(_) => None,
        })
        .collect();
    assert_eq!(ids, vec!["nmea1", "nmea2"]);
}

#[test]
fn every_single_bit_checksum_flip_is_rejected() {
    let good = "$VDVBW,10.0,0.5,A,11.0,-0.6,A*7E";
    let Lifted::Facts(_) = lift_sentence("nmea1", good) else {
        panic!("fixture");
    };
    let (payload, _) = good[1..].split_once('*').unwrap();
    for bit in 0..8 {
        let bad = format!("${payload}*{:02X}", xor_checksum(payload) ^ (1 << bit));
        match lift_sentence("nmea1", &bad) {
            Lifted::Rejected(Reject::BadChecksum { .. }) => {}
            other => panic!("bit {bit}: {other:?}"),
        }
    }
}
