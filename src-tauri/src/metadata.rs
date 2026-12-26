use lofty::{
    config::WriteOptions,
    file::{AudioFile, TaggedFileExt},
    picture::{MimeType, Picture, PictureType},
    tag::{Accessor, ItemKey, ItemValue, Tag, TagType},
};
use std::path::Path;

pub fn detect_image_mime(bytes: &[u8]) -> Option<MimeType> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(MimeType::Jpeg)
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(MimeType::Png)
    } else {
        None
    }
}

pub fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    match detect_image_mime(bytes)? {
        MimeType::Jpeg => Some("jpg"),
        MimeType::Png => Some("png"),
        _ => None,
    }
}

pub fn embed_tags(
    path: &Path,
    title: Option<&str>,
    artist: Option<&str>,
    album: Option<&str>,
    cover: Option<&[u8]>,
    lyric: Option<&str>,
) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let tag_type = match ext.as_str() {
        "mp3" => TagType::Id3v2,
        "flac" => TagType::VorbisComments,
        _ => return Ok(()),
    };
    let mut tagged_file =
        lofty::read_from_path(path).map_err(|e| format!("读取音频标签失败：{e}"))?;
    let mut tag = tagged_file
        .primary_tag()
        .filter(|tag| tag.tag_type() == tag_type)
        .cloned()
        .unwrap_or_else(|| Tag::new(tag_type));
    if let Some(title) = title.filter(|v| !v.trim().is_empty()) {
        tag.set_title(title.to_string());
    }
    if let Some(artist) = artist.filter(|v| !v.trim().is_empty()) {
        tag.set_artist(artist.to_string());
    }
    if let Some(album) = album.filter(|v| !v.trim().is_empty()) {
        tag.set_album(album.to_string());
    }
    if let Some(bytes) = cover {
        if let Some(mime) = detect_image_mime(bytes) {
            let picture =
                Picture::new_unchecked(PictureType::CoverFront, Some(mime), None, bytes.to_vec());
            tag.set_picture(0, picture);
        }
    }
    if let Some(lyric) = lyric.filter(|v| !v.trim().is_empty()) {
        let lyric = lyric.trim_start_matches('\u{feff}').to_string();
        if !tag.insert(lofty::tag::TagItem::new(
            ItemKey::Lyrics,
            ItemValue::Text(lyric),
        )) {
            let _ = tag.insert(lofty::tag::TagItem::new(
                ItemKey::Comment,
                ItemValue::Text("Lyrics embedded by Melodeck".to_string()),
            ));
        }
    }
    tagged_file.insert_tag(tag);
    tagged_file
        .save_to_path(path, WriteOptions::default())
        .map_err(|e| format!("写入音频标签失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_jpeg_and_png_only() {
        assert_eq!(image_extension(&[0xFF, 0xD8, 0xFF, 0]), Some("jpg"));
        assert_eq!(image_extension(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(image_extension(b"GIF89a"), None);
    }
}
