#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("transition not allowed from the current state")]
pub struct IllegalTransition;
