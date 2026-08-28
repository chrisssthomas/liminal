use liminal_core::ValidationError;
use liminal_time::TimeError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error(transparent)]
    Time(#[from] TimeError),
    #[error("project I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("project JSON failed: {0}")]
    Json(#[from] serde_json::Error),
    #[error("pattern transform produced MIDI pitch outside 0..127")]
    TransformPitchOutOfRange,
    #[error(
        "maximum-leap transform cannot place pitch {pitch} within {maximum_semitones} semitones of {previous} while preserving its pitch class"
    )]
    TransformLeapConstraintUnsatisfied {
        previous: u8,
        pitch: u8,
        maximum_semitones: u8,
    },
    #[error("pattern transform timing offset overflowed")]
    TransformTimingOutOfRange,
    #[error("pattern transform parameter evaluated outside its valid range")]
    TransformParameterOutOfRange,
    #[error("pattern transform references an unavailable branch input")]
    InvalidTransformInput,
    #[error("cannot freeze missing track {0}")]
    MissingFreezeTrack(u64),
    #[error("cannot freeze missing active pattern {0}")]
    MissingFreezePattern(u64),
    #[error("reusable transform graph does not exist")]
    MissingReusableGraph,
    #[error("reusable transform nesting exceeds eight levels")]
    ReusableTransformDepthExceeded,
    #[error("tuning resolution or channel allocation failed: {0}")]
    Tuning(String),
    #[error("performance take range must be positive")]
    InvalidTakeRange,
    #[error("performance take contained an unmatched note-off")]
    UnmatchedTakeNoteOff,
    #[error("performance take timing offset overflowed while removing route latency")]
    TakeTimingOutOfRange,
    #[error("harmony generation failed: {0}")]
    Harmony(String),
    #[error("harmony lane {0} does not exist")]
    MissingHarmonyLane(u64),
    #[error("harmony lane target pattern does not exist")]
    MissingHarmonyPattern,
    #[error("harmony cycle cannot be negative")]
    InvalidHarmonyCycle,
    #[error("cross-track relationship evaluation failed: {0}")]
    Relationship(String),
    #[error("drum-role rhythm generation failed: {0}")]
    Rhythm(String),
    #[error("drum-role lane {0} does not exist")]
    MissingDrumRoleLane(u64),
    #[error("drum-role lane target pattern does not exist")]
    MissingDrumRolePattern,
    #[error("drum-role cycle cannot be negative")]
    InvalidDrumRoleCycle,
    #[error("motif generation failed: {0}")]
    Motif(String),
    #[error("motif lane {0} does not exist")]
    MissingMotifLane(u64),
    #[error("motif lane target pattern does not exist")]
    MissingMotifPattern,
    #[error("motif cycle cannot be negative")]
    InvalidMotifCycle,
}
