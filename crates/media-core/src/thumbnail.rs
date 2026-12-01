use base64::{engine::general_purpose::STANDARD, Engine};
use windows::core::Result as WinResult;
use windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties as MediaProperties;
use windows::Storage::Streams::DataReader;

/// Lee la carátula de la sesión y la devuelve como data URL.
pub fn read(props: &MediaProperties) -> WinResult<Option<String>> {
    let Ok(reference) = props.Thumbnail() else {
        return Ok(None);
    };
    let stream = reference.OpenReadAsync()?.get()?;
    let size = stream.Size()? as u32;
    if size == 0 {
        return Ok(None);
    }

    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(size)?.get()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf)?;

    let mime = stream
        .ContentType()
        .map(|h| h.to_string())
        .ok()
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| "image/png".into());
    Ok(Some(format!("data:{mime};base64,{}", STANDARD.encode(buf))))
}
