mod mapper;

pub use mapper::{
    ControllerAction, ControllerMapper, ResolvedControllerAction, apply_resolved_action,
    learn_source, resolve_controller_action,
};

#[cfg(test)]
mod tests;
