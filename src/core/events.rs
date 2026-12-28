use serde_json::Value;
use tokio::sync::broadcast;

pub struct EventHub {
    tx: broadcast::Sender<String>,
}

impl EventHub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self { tx }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<String> {
        self.tx.subscribe()
    }

    pub fn broadcast(&self, payload: &Value) {
        if let Ok(text) = serde_json::to_string(payload) {
            let _ = self.tx.send(text);
        }
    }
}

impl Default for EventHub {
    fn default() -> Self {
        Self::new()
    }
}
