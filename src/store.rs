use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::profile::Profile;

/// The most recent request profiles, newest last, kept in memory.
#[derive(Debug, Clone)]
pub struct Store {
    profiles: Arc<Mutex<VecDeque<Arc<Profile>>>>,
    capacity: usize,
}

impl Store {
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);

        Self {
            profiles: Arc::new(Mutex::new(VecDeque::with_capacity(capacity))),
            capacity,
        }
    }

    pub fn push(&self, profile: Profile) {
        let mut profiles = self.lock();

        if profiles.len() == self.capacity {
            profiles.pop_front();
        }
        profiles.push_back(Arc::new(profile));
    }

    pub fn find(&self, id: &str) -> Option<Arc<Profile>> {
        self.lock().iter().rev().find(|profile| profile.id == id).cloned()
    }

    /// Up to `limit` profiles, newest first.
    pub fn latest(&self, limit: usize) -> Vec<Arc<Profile>> {
        self.lock().iter().rev().take(limit).cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.lock().len()
    }

    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    pub fn clear(&self) {
        self.lock().clear();
    }

    // A panic while holding the lock can't leave the queue half-updated, so a poisoned lock is still usable...
    fn lock(&self) -> MutexGuard<'_, VecDeque<Arc<Profile>>> {
        self.profiles.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
