use std::{
    sync::{Arc, LazyLock, atomic::{AtomicBool, Ordering}},
    thread,
    time::{Duration, Instant},
};

use futures::StreamExt as _;
use livekit::{
    PlatformAudio, Room, RoomEvent, RoomOptions,
    options::VideoCodec,
    prelude::{
        LocalAudioTrack, LocalTrack, LocalTrackPublication, LocalVideoTrack,
        RemoteTrack, TrackKind, TrackPublishOptions, TrackSource,
    },
    webrtc::{
        desktop_capturer::{DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions},
        native::yuv_helper,
        audio_frame::AudioFrame,
        audio_source::{AudioSourceOptions, RtcAudioSource, native::NativeAudioSource},
        video_frame::{I420Buffer, VideoBuffer, VideoFrame, VideoRotation},
        video_source::{RtcVideoSource, VideoResolution, native::NativeVideoSource},
        video_stream::native::NativeVideoStream,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallVideoSource {
    Camera,
    Screen,
}

#[derive(Clone, Debug)]
pub struct CallCaptureSource {
    pub id: u64,
    pub title: String,
}

#[derive(Clone, Debug)]
pub enum CallEvent {
    Connected,
    Participants(Vec<CallParticipant>),
    CaptureSources { capture_window: bool, sources: Vec<CallCaptureSource> },
    MicrophoneChanged(bool),
    DeafenedChanged(bool),
    CameraChanged(bool),
    ScreenShareChanged(bool),
    VideoFrame { identity: String, source: CallVideoSource, jpeg: Vec<u8> },
    VideoTrackRemoved { identity: String, source: CallVideoSource },
    Tick(u64),
    Notice(String),
    Failed(String),
    Disconnected,
}

#[derive(Clone, Debug)]
pub enum CallCommand {
    SetMicrophone(bool),
    SetDeafened(bool),
    ListCaptureSources(bool),
    SetCamera(bool),
    SetScreenShare { enabled: bool, quality: String, capture_window: bool, capture_source_id: Option<u64>, include_audio: bool },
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

    pub fn list_capture_sources(&self, capture_window: bool) {
        let _ = self.commands.send(CallCommand::ListCaptureSources(capture_window));
    }

    pub fn set_camera(&self, enabled: bool) {
        let _ = self.commands.send(CallCommand::SetCamera(enabled));
    }

    pub fn set_screen_share(
        &self,
        enabled: bool,
        quality: String,
        capture_window: bool,
        capture_source_id: Option<u64>,
        include_audio: bool,
    ) {
        let _ = self.commands.send(CallCommand::SetScreenShare {
            enabled,
            quality,
            capture_window,
            capture_source_id,
            include_audio,
        });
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
    let mut camera_capture: Option<VideoCaptureHandle> = None;
    let mut screen_capture: Option<VideoCaptureHandle> = None;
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
                    Some(CallCommand::ListCaptureSources(capture_window)) => {
                        let sources = enumerate_capture_sources(capture_window);
                        let _ = events.send(CallEvent::CaptureSources {
                            capture_window,
                            sources,
                        });
                    }
                    Some(CallCommand::SetCamera(enabled)) => {
                        if enabled && camera_capture.is_none() {
                            match start_camera_capture(&room, &display_name, events.clone()).await {
                                Ok(handle) => {
                                    camera_capture = Some(handle);
                                    let _ = events.send(CallEvent::CameraChanged(true));
                                    publish_participants(&room, &display_name, microphone_enabled, &events);
                                }
                                Err(error) => {
                                    let _ = events.send(CallEvent::Notice(error));
                                    let _ = events.send(CallEvent::CameraChanged(false));
                                }
                            }
                        } else if !enabled {
                            if let Some(handle) = camera_capture.take() {
                                handle.stop();
                                let _ = room.local_participant().unpublish_track(&handle.publication.sid()).await;
                                let _ = events.send(CallEvent::VideoTrackRemoved {
                                    identity: room.local_participant().identity().to_string(),
                                    source: CallVideoSource::Camera,
                                });
                            }
                            let _ = events.send(CallEvent::CameraChanged(false));
                            publish_participants(&room, &display_name, microphone_enabled, &events);
                        }
                    }
                    Some(CallCommand::SetScreenShare { enabled, quality, capture_window, capture_source_id, include_audio }) => {
                        if enabled && screen_capture.is_none() {
                            match start_screen_capture(&room, &quality, capture_window, capture_source_id, include_audio, &display_name, events.clone()).await {
                                Ok(handle) => {
                                    screen_capture = Some(handle);
                                    let _ = events.send(CallEvent::ScreenShareChanged(true));
                                    publish_participants(&room, &display_name, microphone_enabled, &events);
                                }
                                Err(error) => {
                                    let _ = events.send(CallEvent::Notice(error));
                                    let _ = events.send(CallEvent::ScreenShareChanged(false));
                                }
                            }
                        } else if !enabled {
                            if let Some(handle) = screen_capture.take() {
                                handle.stop();
                                let _ = room.local_participant().unpublish_track(&handle.publication.sid()).await;
                                if let Some(audio_publication) = handle.audio_publication.as_ref() {
                                    let _ = room.local_participant().unpublish_track(&audio_publication.sid()).await;
                                }
                                let _ = events.send(CallEvent::VideoTrackRemoved {
                                    identity: room.local_participant().identity().to_string(),
                                    source: CallVideoSource::Screen,
                                });
                            }
                            let _ = events.send(CallEvent::ScreenShareChanged(false));
                            publish_participants(&room, &display_name, microphone_enabled, &events);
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
                    Some(RoomEvent::TrackSubscribed { track, participant, .. }) => {
                        if let RemoteTrack::Video(video_track) = &track {
                            let source = if video_track.source() == TrackSource::Screenshare {
                                CallVideoSource::Screen
                            } else {
                                CallVideoSource::Camera
                            };
                            spawn_remote_video(
                                track,
                                participant.identity().to_string(),
                                source,
                                events.clone(),
                            );
                        }
                        if deafened {
                            set_remote_audio_enabled(&room, false);
                        }
                        publish_participants(&room, &display_name, microphone_enabled, &events);
                    }
                    Some(RoomEvent::TrackUnsubscribed { track, participant, .. }) => {
                        if let RemoteTrack::Video(video_track) = &track {
                            let source = if video_track.source() == TrackSource::Screenshare {
                                CallVideoSource::Screen
                            } else {
                                CallVideoSource::Camera
                            };
                            let _ = events.send(CallEvent::VideoTrackRemoved {
                                identity: participant.identity().to_string(),
                                source,
                            });
                        }
                        publish_participants(&room, &display_name, microphone_enabled, &events);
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

    if let Some(handle) = camera_capture.take() {
        handle.stop();
        let _ = room.local_participant().unpublish_track(&handle.publication.sid()).await;
    }
    if let Some(handle) = screen_capture.take() {
        handle.stop();
        let _ = room.local_participant().unpublish_track(&handle.publication.sid()).await;
        if let Some(audio_publication) = handle.audio_publication.as_ref() {
            let _ = room.local_participant().unpublish_track(&audio_publication.sid()).await;
        }
    }
    let _ = room.close().await;
    drop(platform_audio);
    let _ = events.send(CallEvent::CameraChanged(false));
    let _ = events.send(CallEvent::ScreenShareChanged(false));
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
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .https_only(true)
        .build()
        .map_err(|error| format!("Não foi possível preparar a conexão segura da chamada: {error}"))?;

    let response = http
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


struct VideoCaptureHandle {
    stop_signal: Arc<AtomicBool>,
    publication: LocalTrackPublication,
    audio_stop_signal: Option<Arc<AtomicBool>>,
    audio_publication: Option<LocalTrackPublication>,
}

impl VideoCaptureHandle {
    fn stop(&self) {
        self.stop_signal.store(true, Ordering::Release);
        if let Some(stop_signal) = self.audio_stop_signal.as_ref() {
            stop_signal.store(true, Ordering::Release);
        }
    }
}


#[cfg(target_os = "windows")]
struct SystemAudioCaptureHandle {
    stop_signal: Arc<AtomicBool>,
    publication: LocalTrackPublication,
}

#[cfg(target_os = "windows")]
async fn start_system_audio_capture(room: &Room) -> Result<SystemAudioCaptureHandle, String> {
    let audio_source = NativeAudioSource::new(
        AudioSourceOptions {
            echo_cancellation: false,
            noise_suppression: false,
            auto_gain_control: false,
        },
        48_000,
        2,
        100,
    );
    let local_track = LocalAudioTrack::create_audio_track(
        "playnory-system-audio",
        RtcAudioSource::Native(audio_source.clone()),
    );
    let publication = room.local_participant()
        .publish_track(
            LocalTrack::Audio(local_track),
            TrackPublishOptions {
                source: TrackSource::ScreenshareAudio,
                ..Default::default()
            },
        )
        .await
        .map_err(|error| format!("Não foi possível publicar o áudio do dispositivo: {error}"))?;

    let stop_signal = Arc::new(AtomicBool::new(false));
    let stop_thread = stop_signal.clone();
    let (frames_tx, mut frames_rx) = mpsc::unbounded_channel::<Vec<i16>>();
    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel::<Result<(), String>>();

    tokio::spawn(async move {
        while let Some(samples) = frames_rx.recv().await {
            let frame = AudioFrame {
                data: samples.into(),
                sample_rate: 48_000,
                num_channels: 2,
                samples_per_channel: 480,
            };
            if audio_source.capture_frame(&frame).await.is_err() {
                break;
            }
        }
    });

    thread::Builder::new()
        .name("playnory-system-audio".to_string())
        .spawn(move || {
            use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, initialize_mta};

            let _ = initialize_mta();
            let mut ready_tx = Some(ready_tx);
            let result = (|| -> Result<(), String> {
                let enumerator = DeviceEnumerator::new().map_err(|error| error.to_string())?;
                let device = enumerator.get_default_device(Direction::Render).map_err(|error| error.to_string())?;
                let mut audio_client = device.get_iaudioclient().map_err(|error| error.to_string())?;
                let format = audio_client.get_mixformat().map_err(|error| error.to_string())?;
                let sample_rate = format.get_samplespersec();
                let channels = format.get_nchannels() as usize;
                let bits = format.get_bitspersample();
                let block_align = format.get_blockalign() as usize;
                let sample_type = format.get_subformat().map_err(|error| error.to_string())?;
                if sample_rate == 0 || channels == 0 || block_align == 0 {
                    return Err("O formato de áudio do dispositivo não é compatível.".to_string());
                }
                if sample_type == SampleType::Float && bits != 32 {
                    return Err(format!("Formato Float de {bits} bits não suportado."));
                }
                if sample_type == SampleType::Int && !matches!(bits, 16 | 24 | 32) {
                    return Err(format!("Áudio PCM de {bits} bits não suportado."));
                }

                let (_, minimum_period) = audio_client.get_device_period().map_err(|error| error.to_string())?;
                let mode = StreamMode::EventsShared {
                    autoconvert: true,
                    buffer_duration_hns: minimum_period,
                };
                audio_client.initialize_client(&format, Direction::Capture, mode, None)
                    .map_err(|error| error.to_string())?;
                let event = audio_client.set_get_eventhandle().map_err(|error| error.to_string())?;
                let capture = audio_client.get_audiocaptureclient().map_err(|error| error.to_string())?;
                audio_client.start_stream().map_err(|error| error.to_string())?;
                if let Some(ready) = ready_tx.take() {
                    let _ = ready.send(Ok(()));
                }

                let input_frames = (sample_rate as usize / 100).max(1);
                let bytes_per_packet = input_frames * block_align;
                let mut queued = std::collections::VecDeque::<u8>::new();

                while !stop_thread.load(Ordering::Acquire) {
                    let _ = event.wait_for_event(50);
                    if capture.read_from_device_to_deque(&mut queued).is_err() {
                        continue;
                    }
                    while queued.len() >= bytes_per_packet {
                        let packet: Vec<u8> = queued.drain(..bytes_per_packet).collect();
                        let Some(samples) = convert_wasapi_packet(
                            &packet,
                            input_frames,
                            channels,
                            bits,
                            sample_type,
                            sample_rate,
                        ) else { continue; };
                        if frames_tx.send(samples).is_err() {
                            break;
                        }
                    }
                }
                let _ = audio_client.stop_stream();
                Ok(())
            })();

            if let Err(error) = result {
                if let Some(ready) = ready_tx.take() {
                    let _ = ready.send(Err(error));
                }
            }
        })
        .map_err(|error| format!("Não foi possível iniciar a captura de áudio do dispositivo: {error}"))?;

    match ready_rx.await {
        Ok(Ok(())) => Ok(SystemAudioCaptureHandle { stop_signal, publication }),
        Ok(Err(error)) => {
            stop_signal.store(true, Ordering::Release);
            let _ = room.local_participant().unpublish_track(&publication.sid()).await;
            Err(error)
        }
        Err(_) => {
            stop_signal.store(true, Ordering::Release);
            let _ = room.local_participant().unpublish_track(&publication.sid()).await;
            Err("A captura de áudio do dispositivo foi interrompida.".to_string())
        }
    }
}

#[cfg(target_os = "windows")]
fn convert_wasapi_packet(
    bytes: &[u8],
    input_frames: usize,
    channels: usize,
    bits: u16,
    sample_type: wasapi::SampleType,
    sample_rate: u32,
) -> Option<Vec<i16>> {
    let bytes_per_sample = (bits / 8) as usize;
    if channels == 0 || bytes_per_sample == 0 {
        return None;
    }

    let mut source = Vec::<[f32; 2]>::with_capacity(input_frames);
    for frame in 0..input_frames {
        let read_channel = |channel: usize| -> Option<f32> {
            let offset = (frame * channels + channel.min(channels - 1)) * bytes_per_sample;
            let slice = bytes.get(offset..offset + bytes_per_sample)?;
            let value = match (sample_type, bits) {
                (wasapi::SampleType::Float, 32) => f32::from_le_bytes(slice.try_into().ok()?),
                (wasapi::SampleType::Int, 16) => {
                    i16::from_le_bytes(slice.try_into().ok()?) as f32 / 32768.0
                }
                (wasapi::SampleType::Int, 24) => {
                    let raw = (slice[0] as i32) | ((slice[1] as i32) << 8) | ((slice[2] as i32) << 16);
                    let signed = if raw & 0x800000 != 0 { raw | !0xFFFFFF } else { raw };
                    signed as f32 / 8_388_608.0
                }
                (wasapi::SampleType::Int, 32) => {
                    i32::from_le_bytes(slice.try_into().ok()?) as f32 / 2_147_483_648.0
                }
                _ => return None,
            };
            Some(if value.is_finite() { value.clamp(-1.0, 1.0) } else { 0.0 })
        };
        source.push([read_channel(0)?, read_channel(if channels > 1 { 1 } else { 0 })?]);
    }

    let output_frames = 480usize;
    let mut output = Vec::with_capacity(output_frames * 2);
    for index in 0..output_frames {
        let position = index as f64 * sample_rate as f64 / 48_000.0;
        let first = (position.floor() as usize).min(source.len().saturating_sub(1));
        let second = (first + 1).min(source.len().saturating_sub(1));
        let fraction = (position - first as f64) as f32;
        for channel in 0..2 {
            let sample = source[first][channel] * (1.0 - fraction)
                + source[second][channel] * fraction;
            output.push((sample * 32767.0).round().clamp(-32768.0, 32767.0) as i16);
        }
    }
    Some(output)
}

#[cfg(not(target_os = "windows"))]
struct SystemAudioCaptureHandle {
    stop_signal: Arc<AtomicBool>,
    publication: LocalTrackPublication,
}

#[cfg(not(target_os = "windows"))]
async fn start_system_audio_capture(_room: &Room) -> Result<SystemAudioCaptureHandle, String> {
    Err("O áudio do dispositivo está disponível nesta versão para Windows.".to_string())
}

fn enumerate_capture_sources(capture_window: bool) -> Vec<CallCaptureSource> {
    let source_type = if capture_window {
        DesktopCaptureSourceType::Window
    } else {
        DesktopCaptureSourceType::Screen
    };
    let mut options = DesktopCapturerOptions::new(source_type);
    options.set_include_cursor(true);
    let Some(capturer) = DesktopCapturer::new(options) else {
        return Vec::new();
    };
    let mut sources = capturer.get_source_list().into_iter()
        .map(|source| CallCaptureSource {
            id: source.id(),
            title: source.title(),
        })
        .filter(|source| !source.title.trim().is_empty())
        .collect::<Vec<_>>();
    sources.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    sources
}

fn quality_resolution(quality: &str) -> (u32, u32, u64) {
    match quality {
        "4k120" => (3840, 2160, 120),
        "1080p60" => (1920, 1080, 60),
        "1080p30" => (1920, 1080, 30),
        "720p60" => (1280, 720, 60),
        "480p30" => (854, 480, 30),
        _ => (1280, 720, 30),
    }
}

async fn start_screen_capture(
    room: &Room,
    quality: &str,
    capture_window: bool,
    capture_source_id: Option<u64>,
    include_audio: bool,
    display_name: &str,
    events: mpsc::UnboundedSender<CallEvent>,
) -> Result<VideoCaptureHandle, String> {
    let (width, height, fps) = quality_resolution(quality);
    let source = NativeVideoSource::new(VideoResolution { width, height }, true);
    let track = LocalVideoTrack::create_video_track(
        "playnory-screen-share",
        RtcVideoSource::Native(source.clone()),
    );
    let publication = room.local_participant()
        .publish_track(
            LocalTrack::Video(track),
            TrackPublishOptions {
                source: TrackSource::Screenshare,
                video_codec: VideoCodec::VP9,
                simulcast: false,
                ..Default::default()
            },
        )
        .await
        .map_err(|error| format!("Não foi possível publicar a transmissão: {error}"))?;

    let stop_signal = Arc::new(AtomicBool::new(false));
    let stop_thread = stop_signal.clone();
    let preview_events = events.clone();
    let local_identity = room.local_participant().identity().to_string();
    let source_type = if capture_window {
        DesktopCaptureSourceType::Window
    } else {
        DesktopCaptureSourceType::Screen
    };
    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel::<Result<(), String>>();

    thread::Builder::new()
        .name("playnory-screen-capture".to_string())
        .spawn(move || {
            let mut options = DesktopCapturerOptions::new(source_type);
            options.set_include_cursor(true);
            let Some(mut capturer) = DesktopCapturer::new(options) else {
                let _ = ready_tx.send(Err("O Windows não conseguiu inicializar a captura de tela.".to_string()));
                return;
            };

            let sources = capturer.get_source_list();
            let selected_source = match capture_source_id {
                Some(source_id) => sources.into_iter().find(|source| source.id() == source_id),
                None => sources.into_iter().next(),
            };
            let Some(selected_source) = selected_source else {
                let _ = ready_tx.send(Err(if capture_window {
                    "A janela selecionada não está mais disponível. Atualize a lista e tente novamente.".to_string()
                } else {
                    "A tela selecionada não está mais disponível. Atualize a lista e tente novamente.".to_string()
                }));
                return;
            };

            let frame_source = source.clone();
            let mut last_preview = Instant::now() - Duration::from_secs(1);
            capturer.start_capture(Some(selected_source), move |result| {
                let Ok(frame) = result else { return; };
                let width = frame.width().max(1) as u32;
                let height = frame.height().max(1) as u32;
                let mut buffer = I420Buffer::new(width, height);
                let (stride_y, stride_u, stride_v) = buffer.strides();
                let (plane_y, plane_u, plane_v) = buffer.data_mut();
                yuv_helper::argb_to_i420(
                    frame.data(),
                    frame.stride(),
                    plane_y,
                    stride_y,
                    plane_u,
                    stride_u,
                    plane_v,
                    stride_v,
                    width as i32,
                    height as i32,
                );

                let mut output = if width != source.video_resolution().width || height != source.video_resolution().height {
                    buffer.scale(
                        source.video_resolution().width as i32,
                        source.video_resolution().height as i32,
                    )
                } else {
                    buffer
                };
                let preview = if last_preview.elapsed() >= Duration::from_millis(66) {
                    last_preview = Instant::now();
                    i420_to_jpeg(&output)
                } else {
                    None
                };
                let video_frame = VideoFrame {
                    rotation: VideoRotation::VideoRotation0,
                    timestamp_us: 0,
                    frame_metadata: None,
                    buffer: output,
                };
                frame_source.capture_frame(&video_frame);
                if let Some(jpeg) = preview {
                    let _ = preview_events.send(CallEvent::VideoFrame {
                        identity: local_identity.clone(),
                        source: CallVideoSource::Screen,
                        jpeg,
                    });
                }
            });

            let _ = ready_tx.send(Ok(()));
            let frame_interval = Duration::from_micros(1_000_000 / fps.max(1));
            while !stop_thread.load(Ordering::Acquire) {
                capturer.capture_frame();
                thread::sleep(frame_interval);
            }
        })
        .map_err(|error| format!("Não foi possível iniciar a captura: {error}"))?;

    match ready_rx.await {
        Ok(Ok(())) => {
            let audio = if include_audio {
                match start_system_audio_capture(room).await {
                    Ok(handle) => Some(handle),
                    Err(error) => {
                        let _ = events.send(CallEvent::Notice(format!(
                            "Tela compartilhada sem áudio do dispositivo: {error}"
                        )));
                        None
                    }
                }
            } else {
                None
            };
            let (audio_stop_signal, audio_publication) = audio
                .map(|handle| (Some(handle.stop_signal), Some(handle.publication)))
                .unwrap_or((None, None));
            let _ = display_name;
            Ok(VideoCaptureHandle {
                stop_signal,
                publication,
                audio_stop_signal,
                audio_publication,
            })
        }
        Ok(Err(error)) => {
            stop_signal.store(true, Ordering::Release);
            let _ = room.local_participant().unpublish_track(&publication.sid()).await;
            Err(error)
        }
        Err(_) => {
            stop_signal.store(true, Ordering::Release);
            let _ = room.local_participant().unpublish_track(&publication.sid()).await;
            Err("A captura de tela foi interrompida antes de iniciar.".to_string())
        }
    }
}

#[cfg(target_os = "windows")]
async fn start_camera_capture(
    room: &Room,
    _display_name: &str,
    events: mpsc::UnboundedSender<CallEvent>,
) -> Result<VideoCaptureHandle, String> {
    use nokhwa::{
        pixel_format::RgbFormat,
        utils::{CameraIndex, RequestedFormat, RequestedFormatType},
        Camera,
    };

    let source = NativeVideoSource::new(
        VideoResolution { width: 1280, height: 720 },
        false,
    );
    let track = LocalVideoTrack::create_video_track(
        "playnory-camera",
        RtcVideoSource::Native(source.clone()),
    );
    let publication = room.local_participant()
        .publish_track(
            LocalTrack::Video(track),
            TrackPublishOptions {
                source: TrackSource::Camera,
                ..Default::default()
            },
        )
        .await
        .map_err(|error| format!("Não foi possível publicar a câmera: {error}"))?;

    let stop_signal = Arc::new(AtomicBool::new(false));
    let stop_thread = stop_signal.clone();
    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel::<Result<(), String>>();
    let source_thread = source.clone();
    let preview_events = events.clone();
    let local_identity = room.local_participant().identity().to_string();

    thread::Builder::new()
        .name("playnory-camera-capture".to_string())
        .spawn(move || {
            let requested = RequestedFormat::new::<RgbFormat>(
                RequestedFormatType::AbsoluteHighestFrameRate,
            );
            let mut camera = match Camera::new(CameraIndex::Index(0), requested) {
                Ok(camera) => camera,
                Err(error) => {
                    let _ = ready_tx.send(Err(format!("Não foi possível acessar a câmera: {error}")));
                    return;
                }
            };
            if let Err(error) = camera.open_stream() {
                let _ = ready_tx.send(Err(format!("Não foi possível abrir a câmera: {error}")));
                return;
            }
            let camera_format = camera.camera_format();
            let input_width = camera_format.width();
            let input_height = camera_format.height();
            let _ = ready_tx.send(Ok(()));

            let mut last_preview = Instant::now() - Duration::from_secs(1);
            while !stop_thread.load(Ordering::Acquire) {
                match camera.frame() {
                    Ok(frame) => {
                        let raw = frame.buffer();
                        if let Some(buffer) = rgb24_to_i420(
                            raw.as_ref(),
                            input_width,
                            input_height,
                            1280,
                            720,
                        ) {
                            let preview = if last_preview.elapsed() >= Duration::from_millis(66) {
                                last_preview = Instant::now();
                                i420_to_jpeg(&buffer)
                            } else {
                                None
                            };
                            let video_frame = VideoFrame {
                                rotation: VideoRotation::VideoRotation0,
                                timestamp_us: 0,
                                frame_metadata: None,
                                buffer,
                            };
                            source_thread.capture_frame(&video_frame);
                            if let Some(jpeg) = preview {
                                let _ = preview_events.send(CallEvent::VideoFrame {
                                    identity: local_identity.clone(),
                                    source: CallVideoSource::Camera,
                                    jpeg,
                                });
                            }
                        }
                    }
                    Err(_) => thread::sleep(Duration::from_millis(30)),
                }
                thread::sleep(Duration::from_millis(20));
            }
        })
        .map_err(|error| format!("Não foi possível iniciar a câmera: {error}"))?;

    match ready_rx.await {
        Ok(Ok(())) => Ok(VideoCaptureHandle {
            stop_signal,
            publication,
            audio_stop_signal: None,
            audio_publication: None,
        }),
        Ok(Err(error)) => {
            stop_signal.store(true, Ordering::Release);
            let _ = room.local_participant().unpublish_track(&publication.sid()).await;
            Err(error)
        }
        Err(_) => {
            stop_signal.store(true, Ordering::Release);
            let _ = room.local_participant().unpublish_track(&publication.sid()).await;
            Err("A inicialização da câmera foi interrompida.".to_string())
        }
    }
}

#[cfg(not(target_os = "windows"))]
async fn start_camera_capture(
    _room: &Room,
    _display_name: &str,
    _events: mpsc::UnboundedSender<CallEvent>,
) -> Result<VideoCaptureHandle, String> {
    Err("A captura de câmera está disponível nesta versão para Windows.".to_string())
}

fn rgb24_to_i420(
    rgb: &[u8],
    input_width: u32,
    input_height: u32,
    width: u32,
    height: u32,
) -> Option<I420Buffer> {
    if input_width == 0 || input_height == 0 || width == 0 || height == 0
        || rgb.len() < (input_width * input_height * 3) as usize
    {
        return None;
    }

    let input = image::RgbImage::from_raw(input_width, input_height, rgb.to_vec())?;
    let resized = image::imageops::resize(&input, width, height, image::imageops::FilterType::Triangle);
    let rgb = resized.as_raw();
    let mut buffer = I420Buffer::new(width, height);
    let (stride_y, stride_u, stride_v) = buffer.strides();
    let (y_plane, u_plane, v_plane) = buffer.data_mut();

    for row in 0..height as usize {
        for col in 0..width as usize {
            let offset = (row * width as usize + col) * 3;
            let r = rgb[offset] as i32;
            let g = rgb[offset + 1] as i32;
            let b = rgb[offset + 2] as i32;
            let y = ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
            y_plane[row * stride_y as usize + col] = y.clamp(0, 255) as u8;
        }
    }

    for row in (0..height as usize).step_by(2) {
        for col in (0..width as usize).step_by(2) {
            let mut r = 0i32;
            let mut g = 0i32;
            let mut b = 0i32;
            let mut count = 0;
            for dy in 0..2 {
                for dx in 0..2 {
                    let y = row + dy;
                    let x = col + dx;
                    if y < height as usize && x < width as usize {
                        let offset = (y * width as usize + x) * 3;
                        r += rgb[offset] as i32;
                        g += rgb[offset + 1] as i32;
                        b += rgb[offset + 2] as i32;
                        count += 1;
                    }
                }
            }
            r /= count;
            g /= count;
            b /= count;
            let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
            let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
            let chroma_offset = (row / 2) * stride_u as usize + col / 2;
            if chroma_offset < u_plane.len() {
                u_plane[chroma_offset] = u.clamp(0, 255) as u8;
            }
            let chroma_offset_v = (row / 2) * stride_v as usize + col / 2;
            if chroma_offset_v < v_plane.len() {
                v_plane[chroma_offset_v] = v.clamp(0, 255) as u8;
            }
        }
    }

    Some(buffer)
}

fn spawn_remote_video(
    track: RemoteTrack,
    identity: String,
    source: CallVideoSource,
    events: mpsc::UnboundedSender<CallEvent>,
) {
    let RemoteTrack::Video(track) = track else { return; };
    let rtc_track = track.rtc_track();
    tokio::spawn(async move {
        let mut stream = NativeVideoStream::new(rtc_track);
        let mut last_frame = Instant::now() - Duration::from_secs(1);
        while let Some(frame) = stream.next().await {
            if last_frame.elapsed() < Duration::from_millis(66) {
                continue;
            }
            last_frame = Instant::now();
            let Some(buffer) = frame.buffer.as_i420() else { continue; };
            if let Some(jpeg) = i420_to_jpeg(buffer) {
                let _ = events.send(CallEvent::VideoFrame {
                    identity: identity.clone(),
                    source,
                    jpeg,
                });
            }
        }
        let _ = events.send(CallEvent::VideoTrackRemoved { identity, source });
    });
}

fn i420_to_jpeg(buffer: &I420Buffer) -> Option<Vec<u8>> {
    let width = buffer.width();
    let height = buffer.height();
    if width == 0 || height == 0 { return None; }
    let (y_plane, u_plane, v_plane) = buffer.data();
    let (stride_y, stride_u, stride_v) = buffer.strides();
    let mut rgb = vec![0u8; (width * height * 3) as usize];

    for row in 0..height as usize {
        for col in 0..width as usize {
            let y = y_plane[row * stride_y as usize + col] as i32 - 16;
            let u = u_plane[(row / 2) * stride_u as usize + col / 2] as i32 - 128;
            let v = v_plane[(row / 2) * stride_v as usize + col / 2] as i32 - 128;
            let c = y.max(0) * 298;
            let offset = (row * width as usize + col) * 3;
            rgb[offset] = ((c + 409 * v + 128) >> 8).clamp(0, 255) as u8;
            rgb[offset + 1] = ((c - 100 * u - 208 * v + 128) >> 8).clamp(0, 255) as u8;
            rgb[offset + 2] = ((c + 516 * u + 128) >> 8).clamp(0, 255) as u8;
        }
    }

    let image = image::RgbImage::from_raw(width, height, rgb)?;
    let image = image::imageops::thumbnail(&image, 960, 540);
    let mut jpeg = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut jpeg);
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut cursor, image::ImageFormat::Jpeg)
        .ok()?;
    Some(jpeg)
}
