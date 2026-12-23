//! Which colour space generated images use. The profile of an original is never kept: it
//! names makers and software. Images are converted to one of two profiles built into `vips`.

/// How far outside sRGB a primary may be and still count as inside.
const TOLERANCE: f64 = 0.005;

/// The primaries of sRGB, as chromaticities of the colorants that ICC profiles store.
const SRGB_PRIMARIES: [(f64, f64); 3] = [(0.6484, 0.3309), (0.3212, 0.5979), (0.1559, 0.0660)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputProfile {
    Srgb,
    /// Display P3, for originals with a wider gamut than sRGB.
    DisplayP3,
}

impl OutputProfile {
    /// The name of the built-in profile of `vips`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Srgb => "srgb",
            Self::DisplayP3 => "p3",
        }
    }

    /// The profile to convert an image with the ICC profile `source` to.
    #[must_use]
    pub fn for_source(source: &[u8]) -> Self {
        match source.get(16..20) {
            Some(b"GRAY") | None => Self::Srgb,
            Some(b"RGB ") => match primaries(source) {
                Some(primaries) if primaries.iter().all(|point| inside_srgb(*point)) => Self::Srgb,
                // Wider, or described by tables that tell no gamut: lose nothing.
                _ => Self::DisplayP3,
            },
            // Print and other colour spaces reach beyond sRGB.
            Some(_) => Self::DisplayP3,
        }
    }
}

fn number(profile: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        profile
            .get(offset..offset.checked_add(4)?)?
            .try_into()
            .ok()?,
    ))
}

/// The chromaticity of the colorant stored under `tag`.
fn colorant(profile: &[u8], tag: [u8; 4]) -> Option<(f64, f64)> {
    let count = usize::try_from(number(profile, 128)?).ok()?.min(1000);
    let entry = (0..count)
        .map(|index| 132 + index * 12)
        .find(|entry| profile.get(*entry..entry + 4) == Some(&tag[..]))?;
    let offset = usize::try_from(number(profile, entry + 4)?).ok()?;
    if profile.get(offset..offset.checked_add(4)?)? != b"XYZ " {
        return None;
    }
    // Three signed numbers with sixteen binary places.
    let value = |index: usize| {
        let raw = number(profile, offset.checked_add(8 + index * 4)?)?;
        Some(f64::from(raw.cast_signed()) / 65536.0)
    };
    let (x, y, z) = (value(0)?, value(1)?, value(2)?);
    let sum = x + y + z;
    (sum > 0.0).then(|| (x / sum, y / sum))
}

fn primaries(profile: &[u8]) -> Option<[(f64, f64); 3]> {
    Some([
        colorant(profile, *b"rXYZ")?,
        colorant(profile, *b"gXYZ")?,
        colorant(profile, *b"bXYZ")?,
    ])
}

fn inside_srgb((x, y): (f64, f64)) -> bool {
    (0..3).all(|index| {
        let (from, to) = (SRGB_PRIMARIES[index], SRGB_PRIMARIES[(index + 1) % 3]);
        let (width, height) = (to.0 - from.0, to.1 - from.1);
        // Signed distance to the edge, positive inside: the corners turn anticlockwise.
        let distance = (width * (y - from.1) - height * (x - from.0)) / width.hypot(height);
        distance >= -TOLERANCE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A matrix profile with these colorants.
    fn profile(space: [u8; 4], colorants: &[[f64; 3]]) -> Vec<u8> {
        let mut bytes = vec![0; 128];
        bytes[16..20].copy_from_slice(&space);
        let tags: Vec<&[u8; 4]> = [b"rXYZ", b"gXYZ", b"bXYZ"][..colorants.len()].to_vec();
        bytes.extend(u32::try_from(tags.len()).unwrap().to_be_bytes());
        let start = 132 + tags.len() * 12;
        for (index, tag) in tags.iter().enumerate() {
            bytes.extend(*tag);
            bytes.extend(u32::try_from(start + index * 20).unwrap().to_be_bytes());
            bytes.extend(20_u32.to_be_bytes());
        }
        for colorant in colorants {
            bytes.extend(b"XYZ \0\0\0\0");
            for value in colorant {
                #[allow(clippy::cast_possible_truncation)]
                bytes.extend(((value * 65536.0) as i32).to_be_bytes());
            }
        }
        bytes
    }

    #[test]
    fn only_a_wider_gamut_gets_the_wider_profile() {
        let srgb = [
            [0.4361, 0.2225, 0.0139],
            [0.3851, 0.7169, 0.0971],
            [0.1431, 0.0606, 0.7141],
        ];
        let p3 = [
            [0.5151, 0.2412, -0.0011],
            [0.2920, 0.6922, 0.0419],
            [0.1571, 0.0666, 0.7841],
        ];
        let adobe = [
            [0.6097, 0.3111, 0.0195],
            [0.2053, 0.6257, 0.0609],
            [0.1492, 0.0632, 0.7446],
        ];
        let choose = |space: &[u8; 4], colorants: &[[f64; 3]]| {
            OutputProfile::for_source(&profile(*space, colorants))
        };
        assert_eq!(choose(b"RGB ", &srgb), OutputProfile::Srgb);
        assert_eq!(choose(b"RGB ", &p3), OutputProfile::DisplayP3);
        assert_eq!(choose(b"RGB ", &adobe), OutputProfile::DisplayP3);
        assert_eq!(choose(b"RGB ", &[]), OutputProfile::DisplayP3);
        assert_eq!(choose(b"CMYK", &[]), OutputProfile::DisplayP3);
        assert_eq!(choose(b"GRAY", &[]), OutputProfile::Srgb);
        assert_eq!(OutputProfile::for_source(b""), OutputProfile::Srgb);
    }
}
