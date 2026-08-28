mod allocator;
mod model;
mod parser;
mod resolver;

pub use allocator::{ChannelAllocationError, ChannelAllocator};
pub use model::{KeyboardMapping, ScalaPitch, ScalaScale, TuningDefinition, TuningOutputMode};
pub use parser::{ScalaParseError, parse_kbm, parse_kbm_bytes, parse_scl, parse_scl_bytes};
pub use resolver::{PitchResolutionError, ResolvedPitch, resolve_pitch};

#[cfg(test)]
mod tests;
