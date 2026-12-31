//! Local artwork paths relative to the scene directory.
use super::{Node, Parsed};
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};

const URL_PATH: &AsciiSet = &CONTROLS.add(b' ').add(b'%').add(b'#').add(b'?')
    .add(b'"').add(b'<').add(b'>').add(b'`').add(b'{').add(b'}');

pub(super) fn safe(path: &str) -> bool {
    crate::media::valid_path(path) && crate::media::is_media(std::path::Path::new(path))
        && !path.contains(['\\', ':', ')']) && !path.contains(char::is_control)
}

pub(super) fn src(path: &str) -> String {
    format!("../../{}", utf8_percent_encode(path, URL_PATH))
}

pub(super) fn path(node: Node<'_, '_>) -> Parsed<String> {
    let raw = node.attribute("src").ok_or("missing image source")?;
    let relative = raw.strip_prefix("../../").ok_or("expected a local manuscript image in ../../media/")?;
    let decoded = percent_decode_str(relative).decode_utf8().map_err(|_| "invalid image path")?;
    if !safe(&decoded) || src(&decoded) != raw {
        return Err("expected a URL-encoded project media path".into());
    }
    Ok(decoded.into_owned())
}
