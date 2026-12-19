//! OCR con el motor nativo de Windows (sin descargar modelos).
use windows::{
    Graphics::Imaging::BitmapDecoder,
    Media::Ocr::OcrEngine,
    Storage::{FileAccessMode, StorageFile},
    core::HSTRING,
};

/// Lee una imagen (ruta absoluta) y devuelve las líneas de texto reconocidas.
pub fn read_lines(path: &str) -> windows::core::Result<Vec<String>> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.get()?;
    let stream = file.OpenAsync(FileAccessMode::Read)?.get()?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
    let bitmap = decoder.GetSoftwareBitmapAsync()?.get()?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let result = engine.RecognizeAsync(&bitmap)?.get()?;
    let mut out = Vec::new();
    for line in result.Lines()? {
        out.push(line.Text()?.to_string());
    }
    Ok(out)
}
