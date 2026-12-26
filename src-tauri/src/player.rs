use crate::models::{PlayerLoadRequest, PlayerSnapshot};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use std::{
    fs::File,
    sync::{mpsc, Arc, Mutex},
    thread,
    time::Duration,
};

#[derive(Debug)]
enum AudioCommand {
    Load {
        request: PlayerLoadRequest,
        reply: mpsc::SyncSender<Result<PlayerSnapshot, String>>,
    },
    Play {
        reply: mpsc::SyncSender<Result<PlayerSnapshot, String>>,
    },
    Pause {
        reply: mpsc::SyncSender<Result<PlayerSnapshot, String>>,
    },
    Stop {
        reply: mpsc::SyncSender<Result<PlayerSnapshot, String>>,
    },
    Seek {
        seconds: f64,
        reply: mpsc::SyncSender<Result<PlayerSnapshot, String>>,
    },
    SetVolume {
        volume: f64,
        reply: mpsc::SyncSender<Result<PlayerSnapshot, String>>,
    },
}

#[derive(Clone)]
pub struct AudioHandle {
    tx: mpsc::Sender<AudioCommand>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
}

impl AudioHandle {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        let snapshot = Arc::new(Mutex::new(PlayerSnapshot {
            path: String::new(),
            playing: false,
            paused: false,
            position: 0.0,
            duration: 0.0,
            volume: 0.8,
            ended_seq: 0,
            error: String::new(),
        }));
        let thread_snapshot = snapshot.clone();
        thread::Builder::new()
            .name("melodeck-audio".into())
            .spawn(move || audio_thread(rx, thread_snapshot))
            .expect("spawn audio thread");
        Self { tx, snapshot }
    }

    fn reply(
        &self,
        build: impl FnOnce(mpsc::SyncSender<Result<PlayerSnapshot, String>>) -> AudioCommand,
    ) -> Result<PlayerSnapshot, String> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.tx
            .send(build(tx))
            .map_err(|_| "音频线程已停止".to_string())?;
        rx.recv_timeout(Duration::from_secs(8))
            .map_err(|_| "音频线程响应超时".to_string())?
    }

    pub fn load(&self, request: PlayerLoadRequest) -> Result<PlayerSnapshot, String> {
        self.reply(|reply| AudioCommand::Load { request, reply })
    }

    pub fn play(&self) -> Result<PlayerSnapshot, String> {
        self.reply(|reply| AudioCommand::Play { reply })
    }

    pub fn pause(&self) -> Result<PlayerSnapshot, String> {
        self.reply(|reply| AudioCommand::Pause { reply })
    }

    pub fn stop(&self) -> Result<PlayerSnapshot, String> {
        self.reply(|reply| AudioCommand::Stop { reply })
    }

    pub fn seek(&self, seconds: f64) -> Result<PlayerSnapshot, String> {
        self.reply(|reply| AudioCommand::Seek { seconds, reply })
    }

    pub fn set_volume(&self, volume: f64) -> Result<PlayerSnapshot, String> {
        self.reply(|reply| AudioCommand::SetVolume { volume, reply })
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        self.snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| PlayerSnapshot {
                path: String::new(),
                playing: false,
                paused: false,
                position: 0.0,
                duration: 0.0,
                volume: 0.8,
                ended_seq: 0,
                error: "播放器状态损坏".into(),
            })
    }
}

struct AudioState {
    output: Option<MixerDeviceSink>,
    player: Option<Player>,
    snapshot: PlayerSnapshot,
    ended_emitted: bool,
}

fn audio_thread(rx: mpsc::Receiver<AudioCommand>, shared: Arc<Mutex<PlayerSnapshot>>) {
    let output = DeviceSinkBuilder::open_default_sink().ok();
    let mut state = AudioState {
        output,
        player: None,
        snapshot: PlayerSnapshot {
            path: String::new(),
            playing: false,
            paused: false,
            position: 0.0,
            duration: 0.0,
            volume: 0.8,
            ended_seq: 0,
            error: String::new(),
        },
        ended_emitted: false,
    };
    loop {
        let command = rx.recv_timeout(Duration::from_millis(55));
        match command {
            Ok(AudioCommand::Load { request, reply }) => {
                let result = load_track(&mut state, request);
                publish(&state, &shared);
                let _ = reply.send(result);
            }
            Ok(AudioCommand::Play { reply }) => {
                let result = if let Some(player) = &state.player {
                    player.play();
                    state.snapshot.playing = true;
                    state.snapshot.paused = false;
                    state.ended_emitted = false;
                    Ok(state.snapshot.clone())
                } else {
                    Err("当前没有已加载的歌曲".into())
                };
                publish(&state, &shared);
                let _ = reply.send(result);
            }
            Ok(AudioCommand::Pause { reply }) => {
                let result = if let Some(player) = &state.player {
                    player.pause();
                    state.snapshot.playing = false;
                    state.snapshot.paused = true;
                    Ok(state.snapshot.clone())
                } else {
                    Err("当前没有已加载的歌曲".into())
                };
                publish(&state, &shared);
                let _ = reply.send(result);
            }
            Ok(AudioCommand::Stop { reply }) => {
                if let Some(player) = &state.player {
                    player.clear();
                }
                state.player = None;
                state.snapshot.path.clear();
                state.snapshot.playing = false;
                state.snapshot.paused = false;
                state.snapshot.position = 0.0;
                state.snapshot.duration = 0.0;
                state.ended_emitted = false;
                let result = Ok(state.snapshot.clone());
                publish(&state, &shared);
                let _ = reply.send(result);
            }
            Ok(AudioCommand::Seek { seconds, reply }) => {
                let result = if let Some(player) = &state.player {
                    let target = seconds.max(0.0).min(state.snapshot.duration.max(0.0));
                    match player.try_seek(Duration::from_secs_f64(target)) {
                        Ok(()) => {
                            player.play();
                            state.snapshot.position = target;
                            state.snapshot.playing = true;
                            state.snapshot.paused = false;
                            state.ended_emitted = false;
                            Ok(state.snapshot.clone())
                        }
                        Err(err) => Err(format!("无法跳转到此位置：{err}")),
                    }
                } else {
                    Err("当前没有已加载的歌曲".into())
                };
                publish(&state, &shared);
                let _ = reply.send(result);
            }
            Ok(AudioCommand::SetVolume { volume, reply }) => {
                let volume = volume.clamp(0.0, 1.0);
                state.snapshot.volume = volume;
                if let Some(player) = &state.player {
                    player.set_volume(volume as f32);
                }
                let result = Ok(state.snapshot.clone());
                publish(&state, &shared);
                let _ = reply.send(result);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                update_position(&mut state);
                publish(&state, &shared);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn load_track(
    state: &mut AudioState,
    request: PlayerLoadRequest,
) -> Result<PlayerSnapshot, String> {
    let Some(output) = state.output.as_ref() else {
        let error = "没有可用的系统音频输出设备".to_string();
        state.snapshot.error = error.clone();
        state.snapshot.path = request.path;
        return Err(error);
    };
    if let Some(player) = &state.player {
        player.clear();
    }
    let file = File::open(&request.path).map_err(|e| format!("无法打开音频文件：{e}"))?;
    let decoder = Decoder::try_from(file).map_err(|e| format!("无法解码音频：{e}"))?;
    let duration = decoder
        .total_duration()
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let player = Player::connect_new(output.mixer());
    player.set_volume(state.snapshot.volume as f32);
    player.append(decoder);
    let start = request.start_pos.unwrap_or(0.0).max(0.0);
    if start > 0.0 {
        let _ = player.try_seek(Duration::from_secs_f64(start));
    }
    if request.autoplay {
        player.play();
    } else {
        player.pause();
    }
    state.snapshot = PlayerSnapshot {
        path: request.path,
        playing: request.autoplay,
        paused: !request.autoplay,
        position: start,
        duration,
        volume: state.snapshot.volume,
        ended_seq: state.snapshot.ended_seq,
        error: String::new(),
    };
    state.player = Some(player);
    state.ended_emitted = false;
    Ok(state.snapshot.clone())
}

fn update_position(state: &mut AudioState) {
    let Some(player) = &state.player else {
        return;
    };
    if state.snapshot.playing && !state.snapshot.paused {
        if player.empty() {
            state.snapshot.playing = false;
            state.snapshot.position = state.snapshot.duration;
            if !state.ended_emitted {
                state.snapshot.ended_seq = state.snapshot.ended_seq.wrapping_add(1);
                state.ended_emitted = true;
            }
        } else {
            let pos = player.get_pos().as_secs_f64();
            state.snapshot.position = if state.snapshot.duration > 0.0 {
                pos.min(state.snapshot.duration)
            } else {
                pos
            };
        }
    }
}

fn publish(state: &AudioState, shared: &Arc<Mutex<PlayerSnapshot>>) {
    if let Ok(mut guard) = shared.lock() {
        *guard = state.snapshot.clone();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn snapshot_contract_is_serializable() {
        let snapshot = crate::models::PlayerSnapshot {
            path: "a.mp3".into(),
            playing: true,
            paused: false,
            position: 1.0,
            duration: 2.0,
            volume: 0.8,
            ended_seq: 0,
            error: String::new(),
        };
        let value = serde_json::to_value(snapshot).unwrap();
        assert_eq!(value["endedSeq"], 0);
    }
}
