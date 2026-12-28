use chrono::{Local, Utc};
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_SIZE: u64 = 256 * 1024;

pub struct AuditLogger {
    file: PathBuf,
    recent: Mutex<VecDeque<String>>,
}

impl AuditLogger {
    pub fn new(base_dir: &Path) -> Self {
        Self {
            file: base_dir.join("audit.log"),
            recent: Mutex::new(VecDeque::with_capacity(100)),
        }
    }

    pub fn log(&self, action: &str, subject: &str) {
        let ts = Local::now().format("%H:%M:%S").to_string();
        let subj = if subject.is_empty() { "localhost" } else { subject };
        let safe_subject: String = subj
            .chars()
            .map(|c| if c == '\r' || c == '\n' { ' ' } else { c })
            .take(80)
            .collect();
        let line = format!("{}  {:16}  {}", ts, action, safe_subject);
        if let Ok(mut recent) = self.recent.lock() {
            recent.push_front(line);
            while recent.len() > 100 {
                recent.pop_back();
            }
        }

        if let Ok(meta) = fs::metadata(&self.file) {
            if meta.len() > MAX_SIZE {
                let mut rotated = self.file.clone();
                rotated.set_file_name("audit.log.1");
                let _ = fs::rename(&self.file, rotated);
            }
        }

        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.file) {
            let iso = Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ");
            let _ = writeln!(f, "{}  {}  {}", iso, action, safe_subject);
        }
    }

    pub fn list(&self, limit: usize) -> Vec<String> {
        if let Ok(recent) = self.recent.lock() {
            if !recent.is_empty() {
                return recent.iter().take(limit).cloned().collect();
            }
        }
        let Ok(content) = fs::read_to_string(&self.file) else {
            return Vec::new();
        };
        let re = regex::Regex::new(r"^\d{4}-\d{2}-\d{2}T(\d{2}:\d{2}:\d{2})\.\d+Z").unwrap();
        let lines: Vec<&str> = content
            .trim()
            .lines()
            .filter(|l| !l.is_empty())
            .collect();
        lines
            .into_iter()
            .rev()
            .take(limit)
            .map(|l| re.replace(l, "$1").to_string())
            .collect()
    }
}
