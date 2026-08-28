//! Deterministic, inspectable musical-coherence algorithms.

mod harmony;
mod motif;
mod rhythm;
mod tension;

pub use harmony::{
    HarmonyCandidateDiagnostic, HarmonyCycle, HarmonyError, HarmonyRuntime, HarmonyStep,
};
pub use motif::{
    MotifAttack, MotifCandidateDiagnostic, MotifCycle, MotifError, MotifRuntime,
    evaluate_motif_variation,
};
pub use rhythm::{
    DrumCandidateDiagnostic, DrumHit, DrumRoleCycle, RhythmError, evaluate_drum_role_cycle,
};
pub use tension::{
    TensionAnalysisInput, TensionAttack, TensionFeature, TensionFeatureReport, TensionInputError,
    TensionMaterial, TensionReport, analyze_tension_material,
};

#[cfg(test)]
mod tests;
