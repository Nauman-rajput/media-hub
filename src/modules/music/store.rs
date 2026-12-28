use crate::core::config::{atomic_replace, write_private_file};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_PLAYLISTS: usize = 200;
const MAX_PLAYLIST_TRACKS: usize = 2000;
const MAX_HISTORY: usize = 1000;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub track_ids: Vec<String>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    #[serde(default)]
    pub position: f64,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct StoreData {
    #[serde(default)]
    favorites: Vec<String>,
    #[serde(default)]
    playlists: Vec<Playlist>,
    #[serde(default)]
    history: HashMap<String, HistoryEntry>,
}

pub struct MusicStore {
    file_path: PathBuf,
    data: Mutex<StoreData>,
}

impl MusicStore {
    pub fn new(base_dir: &Path) -> Self {
        let file_path = base_dir.join("music-store.json");
        let data = Self::load(&file_path);
        Self {
            file_path,
            data: Mutex::new(data),
        }
    }

    fn load(file_path: &Path) -> StoreData {
        let Ok(raw) = fs::read_to_string(file_path) else {
            return StoreData::default();
        };
        serde_json::from_str::<StoreData>(raw.trim_start_matches('\u{feff}')).unwrap_or_default()
    }

    fn save_locked(&self, data: &StoreData) {
        if let Ok(json) = serde_json::to_string_pretty(data) {
            let tmp = self.file_path.with_extension(format!("json.{}.{}.tmp", std::process::id(), now_ms()));
            if write_private_file(&tmp, json.as_bytes()).is_ok() {
                let _ = atomic_replace(&tmp, &self.file_path);
            }
        }
    }

    pub fn get_favorites(&self) -> Vec<String> {
        self.data.lock().unwrap().favorites.clone()
    }

    pub fn set_favorite(&self, track_id: &str, action: &str) -> Result<Vec<String>, String> {
        let id = track_id.trim();
        if id.is_empty() || id.len() > 64 {
            return Err("Invalid trackId.".to_string());
        }
        let mut data = self.data.lock().unwrap();
        match action {
            "add" => {
                if !data.favorites.iter().any(|x| x == id) {
                    data.favorites.push(id.to_string());
                }
            }
            "remove" => {
                data.favorites.retain(|x| x != id);
            }
            _ => return Err("Action must be \"add\" or \"remove\".".to_string()),
        }
        self.save_locked(&data);
        Ok(data.favorites.clone())
    }

    pub fn get_playlists(&self) -> Vec<Playlist> {
        self.data.lock().unwrap().playlists.clone()
    }

    pub fn create_playlist(&self, name: &str, track_ids: &[String]) -> Result<Playlist, String> {
        let clean: String = name.trim().chars().take(80).collect();
        if clean.is_empty() {
            return Err("Playlist name is required.".to_string());
        }
        let mut data = self.data.lock().unwrap();
        if data.playlists.len() >= MAX_PLAYLISTS {
            return Err("Playlist limit reached.".to_string());
        }
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        for x in track_ids {
            let t = x.trim();
            if !t.is_empty() && seen.insert(t.to_string()) {
                ids.push(t.to_string());
                if ids.len() >= MAX_PLAYLIST_TRACKS {
                    break;
                }
            }
        }
        let mut rng = rand::rngs::OsRng;
        let mut bytes = [0u8; 6];
        rng.fill(&mut bytes);
        let now = now_ms();
        let pl = Playlist {
            id: format!("pl_{}", hex::encode(bytes)),
            name: clean,
            track_ids: ids,
            created_at: now,
            updated_at: now,
        };
        data.playlists.insert(0, pl.clone());
        self.save_locked(&data);
        Ok(pl)
    }

    pub fn update_playlist(&self, id: &str, patch: &Value) -> Result<Playlist, (u16, String)> {
        let mut data = self.data.lock().unwrap();
        let Some(pl) = data.playlists.iter_mut().find(|p| p.id == id) else {
            return Err((404, "Playlist not found.".to_string()));
        };

        if let Some(name) = patch.get("name").and_then(|v| v.as_str()) {
            let clean: String = name.trim().chars().take(80).collect();
            if clean.is_empty() {
                return Err((400, "Playlist name cannot be empty.".to_string()));
            }
            pl.name = clean;
        }
        if let Some(arr) = patch.get("trackIds").and_then(|v| v.as_array()) {
            let mut seen = HashSet::new();
            let mut ids = Vec::new();
            for item in arr {
                if let Some(s) = item.as_str() {
                    let t = s.trim();
                    if !t.is_empty() && seen.insert(t.to_string()) {
                        ids.push(t.to_string());
                        if ids.len() >= MAX_PLAYLIST_TRACKS {
                            break;
                        }
                    }
                }
            }
            pl.track_ids = ids;
        }
        if let Some(add_id) = patch.get("addTrackId").and_then(|v| v.as_str()) {
            let tid: String = add_id.trim().chars().take(64).collect();
            if !tid.is_empty() && !pl.track_ids.contains(&tid) && pl.track_ids.len() < MAX_PLAYLIST_TRACKS {
                pl.track_ids.push(tid);
            }
        }
        if let Some(rem_id) = patch.get("removeTrackId").and_then(|v| v.as_str()) {
            let tid = rem_id.trim();
            if !tid.is_empty() {
                pl.track_ids.retain(|x| x != tid);
            }
        }
        pl.updated_at = now_ms();
        let out = pl.clone();
        self.save_locked(&data);
        Ok(out)
    }

    pub fn delete_playlist(&self, id: &str) -> Result<(), (u16, String)> {
        let mut data = self.data.lock().unwrap();
        let Some(idx) = data.playlists.iter().position(|p| p.id == id) else {
            return Err((404, "Playlist not found.".to_string()));
        };
        data.playlists.remove(idx);
        self.save_locked(&data);
        Ok(())
    }

    pub fn get_history(&self) -> HashMap<String, HistoryEntry> {
        self.data.lock().unwrap().history.clone()
    }

    pub fn record_history(&self, track_id: &str, position: f64, completed: bool) -> Result<HistoryEntry, String> {
        let id = track_id.trim();
        if id.is_empty() || id.len() > 64 {
            return Err("Invalid trackId.".to_string());
        }
        let pos = if position.is_finite() && position > 0.0 {
            (position * 10.0).round() / 10.0
        } else {
            0.0
        };
        let entry = HistoryEntry {
            position: if completed { 0.0 } else { pos },
            completed,
            updated_at: now_ms(),
        };
        let mut data = self.data.lock().unwrap();
        data.history.insert(id.to_string(), entry.clone());
        if data.history.len() > MAX_HISTORY {
            let mut pairs: Vec<(String, u64)> = data
                .history
                .iter()
                .map(|(k, v)| (k.clone(), v.updated_at))
                .collect();
            pairs.sort_by_key(|(_, ts)| *ts);
            let remove_count = data.history.len() - MAX_HISTORY;
            for (k, _) in pairs.into_iter().take(remove_count) {
                data.history.remove(&k);
            }
        }
        self.save_locked(&data);
        Ok(entry)
    }
}
