//! Display name of a camera, from its make and model.

/// Legal forms and descriptions that manufacturers add to their brand.
const SUFFIXES: [&str; 14] = [
    "corporation",
    "corp.",
    "corp",
    "co.,ltd.",
    "co.,ltd",
    "co.",
    "company",
    "ltd.",
    "ltd",
    "inc.",
    "inc",
    "imaging",
    "optical",
    "gmbh",
];

/// `SONY` is written `Sony`; short acronyms such as `LG` or `HTC` stay.
fn capitalised(word: &str) -> String {
    let shouting = word.len() > 3 && !word.chars().any(char::is_lowercase);
    if !shouting {
        return word.to_owned();
    }
    let mut characters = word.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_string() + &characters.as_str().to_lowercase()
    })
}

fn brand(make: &str) -> String {
    let mut words: Vec<&str> = make.split_whitespace().collect();
    while words.len() > 1
        && words.last().is_some_and(|word| {
            let word = word.trim_end_matches(',').to_lowercase();
            SUFFIXES.contains(&word.as_str())
        })
    {
        words.pop();
    }
    words
        .iter()
        .map(|word| capitalised(word.trim_end_matches(',')))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Make plus model, without repeating the brand.
#[must_use]
pub fn camera_name(make: Option<&str>, model: Option<&str>) -> Option<String> {
    let clean = |text: Option<&str>| {
        text.map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|text| !text.is_empty())
    };
    let make = clean(make).map(|make| brand(&make));
    match (make, clean(model)) {
        (make, None) => make,
        (None, model) => model,
        (Some(make), Some(model)) => {
            let first = make.split(' ').next().unwrap_or_default();
            let mut words = model.split(' ');
            let repeated = words
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case(first));
            if repeated {
                let rest: Vec<&str> = words.collect();
                Some(
                    std::iter::once(first)
                        .chain(rest)
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            } else {
                Some(format!("{make} {model}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brand_is_not_repeated() {
        for (make, model, expected) in [
            ("Xiaomi", "Xiaomi 14", "Xiaomi 14"),
            ("SONY", "ILCE-7M4", "Sony ILCE-7M4"),
            ("NIKON CORPORATION", "NIKON D850", "Nikon D850"),
            ("Canon", "Canon EOS R5", "Canon EOS R5"),
            ("Apple", "iPhone 15", "Apple iPhone 15"),
            ("OLYMPUS IMAGING CORP.", "E-M5", "Olympus E-M5"),
            ("LG", "G8", "LG G8"),
        ] {
            assert_eq!(camera_name(Some(make), Some(model)).unwrap(), expected);
        }
        assert_eq!(camera_name(None, Some(" X100 ")).unwrap(), "X100");
        assert_eq!(camera_name(Some(""), Some("")), None);
    }
}
