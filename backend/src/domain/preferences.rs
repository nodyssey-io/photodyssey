#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    French,
    English,
}

impl Language {
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::French => "fr",
            Self::English => "en",
        }
    }

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        [Self::French, Self::English]
            .into_iter()
            .find(|language| language.code() == code)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstDayOfWeek {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl FirstDayOfWeek {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Monday => "monday",
            Self::Tuesday => "tuesday",
            Self::Wednesday => "wednesday",
            Self::Thursday => "thursday",
            Self::Friday => "friday",
            Self::Saturday => "saturday",
            Self::Sunday => "sunday",
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::Monday,
            Self::Tuesday,
            Self::Wednesday,
            Self::Thursday,
            Self::Friday,
            Self::Saturday,
            Self::Sunday,
        ]
        .into_iter()
        .find(|day| day.name() == name)
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("not a BCP 47 language tag")]
pub struct InvalidRegionalFormat;

/// A syntactically well-formed BCP 47 language tag, such as `fr-FR`.
/// The browser interprets it, so the subtags are not checked against the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionalFormat(String);

impl RegionalFormat {
    pub fn new(tag: &str) -> Result<Self, InvalidRegionalFormat> {
        if is_well_formed(tag) {
            Ok(Self(tag.to_owned()))
        } else {
            Err(InvalidRegionalFormat)
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_well_formed(tag: &str) -> bool {
    let alphabetic = |part: &str| part.bytes().all(|byte| byte.is_ascii_alphabetic());
    let numeric = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let alphanumeric = |part: &str| part.bytes().all(|byte| byte.is_ascii_alphanumeric());

    let mut parts = tag.split('-').peekable();
    let language = parts.next().unwrap_or_default();
    if tag.len() > 64 || !(matches!(language.len(), 2 | 3 | 5..=8) && alphabetic(language)) {
        return false;
    }
    // Script, region, then variants.
    parts.next_if(|part| part.len() == 4 && alphabetic(part));
    parts.next_if(|part| {
        (part.len() == 2 && alphabetic(part)) || (part.len() == 3 && numeric(part))
    });
    while parts
        .next_if(|part| {
            alphanumeric(part)
                && (matches!(part.len(), 5..=8)
                    || (part.len() == 4 && part.starts_with(|c: char| c.is_ascii_digit())))
        })
        .is_some()
    {}
    // Extensions and private use: a singleton followed by at least one subtag.
    while let Some(singleton) = parts.next() {
        if singleton.len() != 1 || !alphanumeric(singleton) {
            return false;
        }
        let private_use = singleton.eq_ignore_ascii_case("x");
        let minimum_length = if private_use { 1 } else { 2 };
        let mut subtags = 0;
        while parts
            .next_if(|part| (minimum_length..=8).contains(&part.len()) && alphanumeric(part))
            .is_some()
        {
            subtags += 1;
        }
        if subtags == 0 {
            return false;
        }
    }
    true
}

/// `None` means "follow the browser", or the regional format for the first day of the week.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preferences {
    pub language: Option<Language>,
    pub regional_format: Option<RegionalFormat>,
    pub first_day_of_week: Option<FirstDayOfWeek>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regional_formats_must_be_well_formed() {
        for tag in [
            "fr",
            "fr-FR",
            "en-US",
            "zh-Hant-TW",
            "es-419",
            "de-DE-u-co-phonebk",
            "en-x-a",
        ] {
            assert!(RegionalFormat::new(tag).is_ok(), "{tag}");
        }
        for tag in [
            "",
            "f",
            "fr_FR",
            "fr-",
            "french language",
            "fr-FRANCE123",
            "en-u",
            "123",
        ] {
            assert!(RegionalFormat::new(tag).is_err(), "{tag}");
        }
    }
}
