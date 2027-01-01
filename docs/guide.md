# nmea-vbw guide

## Sentence

```text
$--VBW,x.x,x.x,A,x.x,x.x,A*hh
```

Fields are longitudinal water speed, transverse water speed, water status, longitudinal ground speed, transverse ground speed, and ground status. Speeds are knots.

## Integer storage

Speeds are thousandths of a knot:

| Predicate | Field |
|---|---|
| `vbw_water_long_e3` | longitudinal water |
| `vbw_water_trans_e3` | transverse water |
| `vbw_water_status` | water status `A` or `V` |
| `vbw_ground_long_e3` | longitudinal ground |
| `vbw_ground_trans_e3` | transverse ground |
| `vbw_ground_status` | ground status `A` or `V` |

`10.0` knots is `10000`. Extra fractional digits are `Malformed`.

## Distinct from other speed predicates

`nmea-lift` and `nmea-course` emit `sog_milliknots`. `nmea-vhw` emits `water_kn_e3`. VBW water speed uses `vbw_water_long_e3`. Equal integers do not make those predicates the same speed.

## Missing fields

An empty speed field emits no speed fact. That absence is not zero. An empty status field emits no status fact.

## Community parse

`nmea-0183-rs` 0.9.16 stores optional `f32` water and ground speeds plus status letters. This crate requires the checksum and keeps integers.
