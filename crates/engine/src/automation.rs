//! Reserved boundary for a future demonstrated background-control provider.
//! No menu input, process hooks, placeholder feature switch or RLBot dependency.
#[allow(dead_code)]
pub(crate) trait BackgroundGameControl: Send + Sync {
    fn capability(&self) -> bool;
}
