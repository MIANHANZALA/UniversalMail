use std::sync::atomic::{AtomicBool, Ordering};

pub struct NetworkMonitor {
    online: AtomicBool,
}

impl NetworkMonitor {
    pub fn new() -> Self {
        Self {
            online: AtomicBool::new(true),
        }
    }

    pub fn is_online(&self) -> bool {
        self.online.load(Ordering::Relaxed)
    }

    pub fn set_online(&self, state: bool) {
        self.online.store(state, Ordering::Relaxed);
    }
}
