use rodio::{OutputStream, OutputStreamHandle, Sink};

pub fn init_audio() -> (Option<(OutputStream, OutputStreamHandle)>, Option<Sink>, Option<Sink>) {
    let audio_stream_result = OutputStream::try_default();
    let (audio_stream, stream_handle) = match audio_stream_result {
        Ok((stream, handle)) => (Some((stream, handle.clone())), Some(handle)),
        Err(_) => (None, None),
    };

    let mut track_sink = None;
    let mut ambient_sink = None;

    if let Some(handle) = &stream_handle {
        if let Ok(sink) = Sink::try_new(handle) {
            track_sink = Some(sink);
        }
        if let Ok(sink) = Sink::try_new(handle) {
            ambient_sink = Some(sink);
        }
    }

    (audio_stream, track_sink, ambient_sink)
}