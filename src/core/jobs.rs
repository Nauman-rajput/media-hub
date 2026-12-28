use std::sync::Mutex;

#[derive(Debug, Clone, Copy)]
pub struct JobLimits {
    pub streams: usize,
    pub downloads: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct JobStats {
    pub active_streams: usize,
    pub max_streams: usize,
    pub active_downloads: usize,
    pub max_downloads: usize,
    pub max_total: usize,
}

struct Inner {
    active_streams: usize,
    active_downloads: usize,
}

pub struct JobLimiter {
    inner: Mutex<Inner>,
}

impl JobLimiter {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                active_streams: 0,
                active_downloads: 0,
            }),
        }
    }

    pub fn acquire_stream(&self, limits: JobLimits) -> bool {
        let mut g = self.inner.lock().unwrap();
        if g.active_streams >= limits.streams
            || (g.active_streams + g.active_downloads) >= limits.total
        {
            return false;
        }
        g.active_streams += 1;
        true
    }

    pub fn release_stream(&self) {
        let mut g = self.inner.lock().unwrap();
        g.active_streams = g.active_streams.saturating_sub(1);
    }

    pub fn set_active_downloads(&self, count: usize) {
        let mut g = self.inner.lock().unwrap();
        g.active_downloads = count;
    }

    pub fn stats(&self, limits: JobLimits) -> JobStats {
        let g = self.inner.lock().unwrap();
        JobStats {
            active_streams: g.active_streams,
            max_streams: limits.streams,
            active_downloads: g.active_downloads,
            max_downloads: limits.downloads,
            max_total: limits.total,
        }
    }
}

impl Default for JobLimiter {
    fn default() -> Self {
        Self::new()
    }
}
