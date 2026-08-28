# ADR 0002: Deterministic snapshot rendering

Status: accepted.

The renderer is a pure function of project snapshot, render range and engine
version. Hierarchical seeds are derived using BLAKE3 from a root seed and
length-delimited scope components. No musical code may use ambient randomness.

Side effects are isolated behind output destinations. Canonical rendered
events are serializable for golden tests.
