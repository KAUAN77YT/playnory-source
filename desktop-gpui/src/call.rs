use std::{sync::LazyLock, time::{Duration, Instant}};

use livekit::{
    PlatformAudio, Room, RoomEvent, RoomOptions,
    prelude::{
        LocalAudioTrack, LocalTrack, RemoteTrack, TrackKind, TrackPublishOptions,
        TrackSource,
    },
};
use tokio::sync::mpsc;

static CALL_RUNTIME: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("playnory-livekit")
        .enable_all()
        .build()
        .expect("Não foi possível iniciar o runtime de chamadas da Playnory")
});

#[derive(Clone, Debug)]
pub struct CallParticipant {
    pub identity: String,
    pub name: String,
    pub is_local: bool,
    pub is_speaking: bool,
    pub microphone_muted: bool,
    pub camera_enabled: bool,
    pub sharing_screen: bool,
}

#[derive(Clone, Debug)]
pub enum CallEvent {
    Connected,
    Participants(Vec<CallParticipant>),
    MicrophoneChanged(bool),
    DeafenedChanged(bool),
    Tick(u64),
    Notice(String),
    Failed(String),
    Disconnected,
}

#[derive(Clone, Debug)]
pub enum CallCommand {
    SetMicrophone(bool),
    SetDeafened(bool),
    Leave,
}

#[derive(Clone)]
pub struct CallController {
    commands: mpsc::UnboundedSender<CallCommand>,
}

impl CallController {
    pub fn start(
        project_url: String,
        publishable_key: String,
        access_token: String,
        livekit_url: String,
        room_name: String,
        display_name: String,
    ) -> (Self, mpsc::UnboundedReceiver<CallEvent>) {
        let (command_tx, command_rx) = mpsc::unbounded_channel();
        let (event_tx, event_rx) = mpsc::unbounded_channel();

        CALL_RUNTIME.spawn(async move {
            run_call(
                project_url,
                publishable_key,
                access_token,
                livekit_url,
                room_name,
                display_name,
                command_rx,
                event_tx,
            )
            .await;
        });

        (Self { commands: command_tx }, event_rx)
    }

    pub fn set_microphone(&self, enabled: bool) {
        let _ = self.commands.send(CallCommand::SetMicrophone(enabled));
    }

    pub fn set_deafened(&self, deafened: bool) {
        let _ = self.commands.send(CallCommand::SetDeafened(deafened));
    }

    pub fn leave(&self) {
        let _ = self.commands.send(CallCommand::Leave);
    }
}

async fn run_call(
    project_url: String,
    publishable_key: String,
    access_token: String,
    livekit_url: String,
    room_name: String,
    display_name: String,
    mut commands: mpsc::UnboundedReceiver<CallCommand>,
    events: mpsc::UnboundedSender<CallEvent>,
) {
    let token = match request_room_token(
        &project_url,
        &publishable_key,
        &access_token,
        &room_name,
    )
    .await
    {
        Ok(token) => token,
        Err(error) => {
            let _ = events.send(CallEvent::Failed(error));
            return;
        }
    };

    let mut options = RoomOptions::default();
    options.adaptive_stream = true;
    options.dynacast = true;

    let (room, mut room_events) = match Room::connect(&livekit_url, &token, options).await {
        Ok(connection) => connection,
        Err(error) => {
            let _ = events.send(CallEvent::Failed(format!(
                "Não foi possível conectar ao LiveKit: {error}"
            )));
            return;
        }
    };

    let platform_audio = match PlatformAudio::new() {
        Ok(audio) => audio,
        Err(error) => {
            let _ = room.close().await;
            let _ = events.send(CallEvent::Failed(format!(
                "Não foi possível inicializar o áudio do Windows: {error}"
            )));
            return;
        }
    };

    let microphone = LocalAudioTrack::create_audio_track("playnory-microphone", platform_audio.rtc_source());
    let microphone_publication = match room
        .local_participant()
        .publish_track(
            LocalTrack::Audio(microphone),
            TrackPublishOptions {
                source: TrackSource::Microphone,
                ..Default::default()
            },
        )
        .await
    {
        Ok(publication) => publication,
        Err(error) => {
            let _ = room.close().await;
            let _ = events.send(CallEvent::Failed(format!(
                "A sala conectou, mas não foi possível preparar o microfone: {error}"
            )));
            return;
        }
    };

    // Igual ao comportamento original: entrar na sala não abre o microfone.
    microphone_publication.mute();
    let mut microphone_enabled = false;
    let mut deafened = false;
    let started_at = Instant::now();
    let _ = events.send(CallEvent::Connected);
    publish_participants(&room, &display_name, microphone_enabled, &events);

    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut disconnected_by_server = false;

    loop {
        tokio::select! {
            command = commands.recv() => {
                match command {
                    Some(CallCommand::SetMicrophone(enabled)) => {
                        if enabled != microphone_enabled {
                            if enabled {
                                microphone_publication.unmute();
                            } else {
                                microphone_publication.mute();
                            }
                            microphone_enabled = enabled;
                            let _ = events.send(CallEvent::MicrophoneChanged(enabled));
                            publish_participants(&room, &display_name, microphone_enabled, &events);
                        }
                    }
                    Some(CallCommand::SetDeafened(value)) => {
                        if value != deafened {
                            set_remote_audio_enabled(&room, !value);
                            deafened = value;
                            let _ = events.send(CallEvent::DeafenedChanged(value));
                        }
                    }
                    Some(CallCommand::Leave) | None => break,
                }
            }
            room_event = room_events.recv() => {
                match room_event {
                    Some(RoomEvent::Disconnected { .. }) => {
                        disconnected_by_server = true;
                        break;
                    }
                    Some(_) => {
                        publish_participants(&room, &display_name, microphone_enabled, &events);
                    }
                    None => {
                        disconnected_by_server = true;
                        break;
                    }
                }
            }
            _ = tick.tick() => {
                let _ = events.send(CallEvent::Tick(started_at.elapsed().as_secs()));
            }
        }
    }

    let _ = room.close().await;
    drop(platform_audio);
    let _ = events.send(CallEvent::Disconnected);
    if disconnected_by_server {
        let _ = events.send(CallEvent::Notice(
            "A conexão com a chamada foi encerrada.".to_string(),
        ));
    }
}

async fn request_room_token(
    project_url: &str,
    publishable_key: &str,
    access_token: &str,
    room_name: &str,
) -> Result<String, String> {
    let endpoint = format!(
        "{}/functions/v1/livekit-token",
        project_url.trim_end_matches('/')
    );
    let response = reqwest::Client::new()
        .post(endpoint)
        .header("apikey", publishable_key)
        .bearer_auth(access_token)
        .json(&serde_json::json!({ "roomName": room_name }))
        .send()
        .await
        .map_err(|error| format!("Não foi possível solicitar acesso à chamada: {error}"))?;

    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    let payload = serde_json::from_str::<serde_json::Value>(&body).unwrap_or_default();

    if !status.is_success() {
        let message = payload
            .get("error")
            .and_then(serde_json::Value::as_str)
            .or_else(|| payload.get("message").and_then(serde_json::Value::as_str))
            .unwrap_or("O servidor recusou a entrada na chamada.");
        return Err(message.to_string());
    }

    payload
        .get("token")
        .and_then(serde_json::Value::as_str)
        .filter(|token| !token.trim().is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            payload
                .get("error")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("O servidor não retornou um token válido para a chamada.")
                .to_string()
        })
}

fn set_remote_audio_enabled(room: &Room, enabled: bool) {
    for participant in room.remote_participants().values() {
        for publication in participant.track_publications().values() {
            if let Some(RemoteTrack::Audio(track)) = publication.track() {
                if enabled {
                    track.enable();
                } else {
                    track.disable();
                }
            }
        }
    }
}

fn publish_participants(
    room: &Room,
    display_name: &str,
    microphone_enabled: bool,
    events: &mpsc::UnboundedSender<CallEvent>,
) {
    let local = room.local_participant();
    let mut participants = Vec::new();

    let local_publications = local.track_publications();
    participants.push(CallParticipant {
        identity: local.identity().to_string(),
        name: if local.name().trim().is_empty() {
            display_name.to_string()
        } else {
            local.name()
        },
        is_local: true,
        is_speaking: local.is_speaking(),
        microphone_muted: !microphone_enabled,
        camera_enabled: local_publications
            .values()
            .any(|publication| publication.source() == TrackSource::Camera && !publication.is_muted()),
        sharing_screen: local_publications
            .values()
            .any(|publication| publication.source() == TrackSource::Screenshare && !publication.is_muted()),
    });

    for participant in room.remote_participants().values() {
        let publications = participant.track_publications();
        let microphone_muted = publications
            .values()
            .find(|publication| publication.kind() == TrackKind::Audio && publication.source() == TrackSource::Microphone)
            .map(|publication| publication.is_muted())
            .unwrap_or(true);
        participants.push(CallParticipant {
            identity: participant.identity().to_string(),
            name: if participant.name().trim().is_empty() {
                participant.identity().to_string()
            } else {
                participant.name()
            },
            is_local: false,
            is_speaking: participant.is_speaking(),
            microphone_muted,
            camera_enabled: publications
                .values()
                .any(|publication| publication.source() == TrackSource::Camera && !publication.is_muted()),
            sharing_screen: publications
                .values()
                .any(|publication| publication.source() == TrackSource::Screenshare && !publication.is_muted()),
        });
    }

    participants.sort_by(|a, b| {
        b.is_local.cmp(&a.is_local).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let _ = events.send(CallEvent::Participants(participants));
}
