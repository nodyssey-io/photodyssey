//! The gain map inside a `.v` file, the format of `vips`: its metadata is XML after the
//! pixels, where the map, a JPEG of its own, is written in base64. The `vips` command has no
//! operation that changes it.

const OPENING: &[u8] = b"name=\"gainmap-data\">";

fn find_last(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .rposition(|window| window == needle)
}

/// Where the encoded map is.
fn span(image: &[u8]) -> Option<(usize, usize)> {
    let start = find_last(image, OPENING)? + OPENING.len();
    let length = image[start..].iter().position(|&byte| byte == b'<')?;
    Some((start, start + length))
}

/// Decodes base64 that may be broken into lines.
#[must_use]
pub fn decode(encoded: &[u8]) -> Option<Vec<u8>> {
    let compact: Vec<u8> = encoded
        .iter()
        .copied()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    data_encoding::BASE64.decode(&compact).ok()
}

#[must_use]
pub fn extract(image: &[u8]) -> Option<Vec<u8>> {
    let (start, end) = span(image)?;
    decode(&image[start..end])
}

#[must_use]
pub fn replace(image: &[u8], map: &[u8]) -> Option<Vec<u8>> {
    let (start, end) = span(image)?;
    let encoded = data_encoding::BASE64.encode(map);
    Some([&image[..start], encoded.as_bytes(), &image[end..]].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_is_read_and_replaced() {
        let image = b"pixels<field type=\"VipsBlob\" name=\"gainmap-data\">YWJj</field></meta>";
        assert_eq!(extract(image).unwrap(), b"abc");
        let replaced = replace(image, b"longer map").unwrap();
        assert_eq!(extract(&replaced).unwrap(), b"longer map");
        assert!(replaced.ends_with(b"</field></meta>"));
        assert_eq!(extract(b"no map"), None);
    }
}
