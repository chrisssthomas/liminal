# ADR 0001: Rational musical time

Status: accepted.

Store nominal musical positions as normalized signed rational values. Do not
use floating-point beats or make PPQN the authoritative representation.
Conversion to ticks or wall-clock time occurs only at an adapter boundary.

This preserves tuplets, polymetric lengths and exact event ordering. Checked
arithmetic returns explicit overflow errors.
