# nmea-vbw agent contract

## Call

- `lift_sentence(source_id, line) -> Lifted`
- `lift_log(text) -> Vec<(line_number, Lifted)>`
- `facts_as_lines(facts) -> String`
- `xor_checksum(payload) -> u8`
- `VBW_STATUS_LETTERS` is `AV`

## Success

`Lifted::Facts` is a non-empty vector. Every fact has the same `source_id` and the same original `sentence`. Predicates are only `sentence`, `vbw_water_long_e3`, `vbw_water_trans_e3`, `vbw_water_status`, `vbw_ground_long_e3`, `vbw_ground_trans_e3`, `vbw_ground_status`, and `lifted_from`.

This crate does not emit `sog_milliknots` or `water_kn_e3`.

## Failure

`Lifted::Rejected` means emit nothing for that line. Do not retry by stripping the checksum.

## Invariants

- Integers stay integers.
- Longitudinal, transverse, and status stay separate.
- Water speed stays distinct from ground speed.
- Water speed stays distinct from `sog_milliknots` and `water_kn_e3`.
- A missing speed is not zero.
- Source identity stays on every fact.
- Status `V` is a later `nmea-void` input if the caller passes the status fact.

## Out of scope

Serial I/O, framing, VHW, RMC, VTG, converting knots, mixing water speed with speed over ground, and classifying VOID.

## Does not prove

A successful lift does not prove that the speed log is certified.

VBW water speed does not prove speed over ground.

VBW water speed does not prove VHW `water_kn_e3`.

A missing speed does not prove speed `0`.
