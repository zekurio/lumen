//! Evidence for the FFmpeg/libmpv software path. It decodes to PCM and SDR
//! BGRA. Do not promise hardware decode, HDR output or audio passthrough.

use super::{Client, Error, Result};
use crate::i18n::tr;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Capabilities {
    allowed: Option<bool>,
    state: String,
    installation_id: String,
    protocol_versions: Vec<u8>,
    features: Vec<String>,
}

const FEATURES: &[&str] = &[
    "playback_plan_v3",
    "embedded_subtitles_v1",
    "seek_reanchor_v1",
    "playback_route_diagnostics",
    "subrip_sidecar_v1",
    "plan_source_duration_v1",
    "plan_active_quality_v1",
    "fixed_media_file_v1",
    "sequenced_progress_v1",
    "paused_timeout_v1",
];

const VIDEO: &[&str] = &[
    "h264",
    "hevc",
    "vp8",
    "vp9",
    "av1",
    "mpeg2video",
    "mpeg4",
    "vc1",
    "mpeg1video",
    "theora",
];
const AUDIO: &[&str] = &[
    "aac",
    "ac3",
    "eac3",
    "truehd",
    "dts",
    "flac",
    "opus",
    "vorbis",
    "mp3",
    "mp2",
    "alac",
    "pcm_s16le",
    "pcm_s24le",
    "pcm_s32le",
];
const CONTAINERS: &[&str] = &[
    "mkv", "mp4", "mov", "webm", "avi", "mpegts", "ts", "m4v", "flv", "mpeg", "asf", "ogg", "fmp4",
    "hls",
];

fn delivery(original: bool, embedded: bool) -> Value {
    let mut subtitles = json!({
        "embedded_text":original, "sidecar_text":true, "ass_styling":original,
        "embedded_bitmap":original,"sidecar_bitmap":false,"font_attachments":original,
    });
    if original && embedded {
        subtitles["native_embedded"] = json!([
            {"container":"mkv","track_identity":"ffmpeg_stream_index","ass_styling":true,"font_attachments":true,
             "codecs":["subrip","ass","ssa","hdmv_pgs_subtitle","dvd_subtitle","dvb_subtitle"]},
            {"container":"mp4","track_identity":"ffmpeg_stream_index","ass_styling":false,"font_attachments":false,
             "codecs":["mov_text"]},
        ]);
    }
    json!({
        "enabled":true, "supported_on_device":true,
        "containers":CONTAINERS, "video_codecs":VIDEO, "audio_decode_codecs":AUDIO,
        "audio_passthrough_codecs":[], "subtitles":subtitles, "features":[],
        "auth_header_refresh":false, "transformations":[],
        "validated_claims": if original {vec!["client_selected_audio_track_v1"]} else {vec![]},
    })
}

pub(super) fn negotiate(client: &Client) -> Result<Value> {
    let caps: Capabilities = client.get(&["playback", "capabilities"], &[])?;
    if caps.state != "available" || caps.allowed == Some(false) {
        return Err(Error::Message(
            tr("Playback is unavailable for this profile on this server.").into(),
        ));
    }
    let features: Vec<_> = FEATURES
        .iter()
        .copied()
        .filter(|f| caps.features.iter().any(|e| e == f))
        .collect();
    if caps.installation_id.is_empty()
        || !caps.protocol_versions.contains(&3)
        || !features.contains(&"playback_plan_v3")
    {
        return Err(Error::Message(
            tr("This server does not offer Silo playback protocol v3.").into(),
        ));
    }
    let embedded = features.contains(&"embedded_subtitles_v1");
    Ok(json!({
        "protocol_version":3, "installation_id":caps.installation_id,
        "client_features":features,
        "client_capabilities":{
            "video_evidence":"declared","audio_evidence":"declared",
            "codecs_video":VIDEO,"codecs_video_hardware":[], "codecs_audio":AUDIO,
            "containers":CONTAINERS, "max_resolution":"2160p", "hdr":false,
        },
        "client_playback_context":{
            "protocol_version":3, "form_factor":"desktop", "app_version":env!("CARGO_PKG_VERSION"),
            "device": {"platform":std::env::consts::OS,"model":std::env::consts::ARCH},
            "output":{"output_context_id":"desktop-sdr"},
            "deliveries":{
                "original_http":delivery(true,embedded),
                "progressive":delivery(false,false),
                "hls":delivery(false,false),
            },
        },
    }))
}
