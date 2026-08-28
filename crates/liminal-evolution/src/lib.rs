mod operators;
mod state;

pub use state::{
    EvolutionRuntime, EvolutionSnapshot, EvolutionState, EvolutionValues, evaluate_at,
};

#[cfg(test)]
mod tests;
