use std::sync::{mpsc as std_mpsc, Arc};
use tokio::sync::{mpsc, Mutex};

use crate::caption::CaptionStatus;

pub struct CaptionState {
    pub status: CaptionStatus,
    pub stop_tx: Option<mpsc::Sender<()>>,
    pub audio_stop_tx: Option<std_mpsc::Sender<()>>,
}

impl Default for CaptionState {
    fn default() -> Self {
        Self {
            status: CaptionStatus::Idle,
            stop_tx: None,
            audio_stop_tx: None,
        }
    }
}

pub type SharedCaptionState = Arc<Mutex<CaptionState>>;

pub fn new_shared_state() -> SharedCaptionState {
    Arc::new(Mutex::new(CaptionState::default()))
}
