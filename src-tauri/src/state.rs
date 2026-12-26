use crate::{
    downloads::TaskEntry,
    player::AudioHandle,
    settings::{self, Settings},
    sources::http_client,
};
use reqwest::Client;
use std::{
    collections::HashMap,
    sync::{Mutex, RwLock},
};

pub struct AppState {
    pub client: Client,
    pub settings: RwLock<Settings>,
    pub tasks: Mutex<HashMap<String, TaskEntry>>,
    pub player: AudioHandle,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            client: http_client(),
            settings: RwLock::new(settings::load()),
            tasks: Mutex::new(HashMap::new()),
            player: AudioHandle::start(),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
