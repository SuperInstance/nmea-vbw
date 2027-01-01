# nmea-vbw

`nmea-vbw` lifts one checksum-checked NMEA 0183 VBW sentence into integer water and ground speeds. Longitudinal, transverse, and status stay separate. Water speed is not `sog_milliknots` and not VHW `water_kn_e3`.

Community `nmea-0183-rs` 0.9.16 stores optional `f32` speeds. This crate keeps integers and requires the checksum.

This crate does not open a serial port. Source identity stays on every fact.

This is an independent crate. The library has no dependencies.

## Install

The library name is `nmea_vbw`.

```rust
use nmea_vbw::{lift_sentence, Arg, Lifted};

match lift_sentence("nmea1", "$VDVBW,10.0,0.5,A,11.0,-0.6,A*7E") {
    Lifted::Facts(facts) => {
        let water = facts.iter().find(|fact| fact.pred == "vbw_water_long_e3").unwrap();
        assert_eq!(water.args[1], Arg::Int(10000));
    }
    Lifted::Rejected(reason) => println!("rejected: {reason:?}"),
}
```

## Level 1 — checksum required

A missing or bad checksum emits no facts.

## Level 2 — four speeds and two status letters

Speeds are thousandths of a knot. Longitudinal water `10.0` is `10000`. Ground speed stays a different predicate.

## Level 3 — water speed is not SOG and not VHW water

This crate never emits `sog_milliknots` or `water_kn_e3`. A later `speed-kind` call can refuse a mix.

## Level 4 — what a successful lift does not prove

A good checksum does not prove the log. Water speed is not speed over ground. A missing speed is not zero.

## For agents

1. Require the checksum.
2. Keep speeds as integers.
3. Keep water and ground, longitudinal and transverse, and both status letters separate.
4. Do not rename water speed to `sog_milliknots` or `water_kn_e3`.
5. Read [docs/guide.md](docs/guide.md) and [docs/agents.md](docs/agents.md).

## License

MIT OR Apache-2.0.
