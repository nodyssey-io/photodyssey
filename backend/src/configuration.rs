//! Settings read from the environment, validated before anything starts.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use axum::http::{HeaderName, Uri};

use crate::authentication::ProviderKind;
use crate::imaging::ToolSettings;

pub const LISTEN_ADDRESS: &str = "PHOTODYSSEY_LISTEN_ADDRESS";
pub const DATA_DIRECTORY: &str = "PHOTODYSSEY_DATA_DIRECTORY";
pub const ADMIN_BASE_URL: &str = "PHOTODYSSEY_ADMIN_BASE_URL";
pub const SHARE_BASE_URL: &str = "PHOTODYSSEY_SHARE_BASE_URL";
pub const FRONTEND_DIRECTORY: &str = "PHOTODYSSEY_FRONTEND_DIRECTORY";
pub const CLIENT_ADDRESS_HEADER: &str = "PHOTODYSSEY_CLIENT_ADDRESS_HEADER";
pub const INSECURE_COOKIES: &str = "PHOTODYSSEY_INSECURE_COOKIES";
pub const IDENTITY_PROVIDERS: &str = "PHOTODYSSEY_IDENTITY_PROVIDERS";

pub const SOURCE_ROOTS: &str = "PHOTODYSSEY_SOURCE_ROOTS";
pub const SCAN_INTERVAL_MINUTES: &str = "PHOTODYSSEY_SCAN_INTERVAL_MINUTES";
pub const SETTLE_DELAY_SECONDS: &str = "PHOTODYSSEY_SETTLE_DELAY_SECONDS";
pub const INDEXING_WORKERS: &str = "PHOTODYSSEY_INDEXING_WORKERS";
pub const FULL_IMAGE_CACHE_MEGABYTES: &str = "PHOTODYSSEY_FULL_IMAGE_CACHE_MEGABYTES";
pub const VIDEO_CACHE_MEGABYTES: &str = "PHOTODYSSEY_VIDEO_CACHE_MEGABYTES";
pub const TOOL_TIMEOUT_SECONDS: &str = "PHOTODYSSEY_TOOL_TIMEOUT_SECONDS";
pub const TOOL_MEMORY_MEGABYTES: &str = "PHOTODYSSEY_TOOL_MEMORY_MEGABYTES";
pub const VIPS_PATH: &str = "PHOTODYSSEY_VIPS_PATH";
pub const VIPSHEADER_PATH: &str = "PHOTODYSSEY_VIPSHEADER_PATH";
pub const FFMPEG_PATH: &str = "PHOTODYSSEY_FFMPEG_PATH";
pub const FFPROBE_PATH: &str = "PHOTODYSSEY_FFPROBE_PATH";
pub const EXIFTOOL_PATH: &str = "PHOTODYSSEY_EXIFTOOL_PATH";

const MEGABYTE: u64 = 1024 * 1024;

const DEFAULT_LISTEN_ADDRESS: &str = "127.0.0.1:8080";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigurationError {
    #[error("{0} must be set")]
    Missing(&'static str),
    #[error("{name}: {reason}")]
    Invalid {
        name: &'static str,
        reason: &'static str,
    },
}

fn invalid(name: &'static str, reason: &'static str) -> ConfigurationError {
    ConfigurationError::Invalid { name, reason }
}

/// What the HTTP layer needs.
#[derive(Debug, Clone)]
pub struct HttpSettings {
    /// Origin of the admin base URL, as browsers send it in the `Origin` header.
    pub admin_origin: String,
    /// Origin of the addresses of share links. When its host is not the admin one, the
    /// other hosts answer guests only.
    pub share_origin: String,
    pub frontend_directory: Option<PathBuf>,
    /// Header holding the client address, set by a trusted proxy.
    pub client_address_header: Option<HeaderName>,
    pub insecure_cookies: bool,
    pub identity_providers: Vec<ProviderKind>,
}

/// What indexing and serving the library need.
#[derive(Debug, Clone)]
pub struct LibrarySettings {
    pub data_directory: PathBuf,
    /// Source directories can only be chosen inside these.
    pub source_roots: Vec<PathBuf>,
    pub scan_interval: Duration,
    pub workers: usize,
    pub full_cache_limit_bytes: u64,
    pub video_cache_limit_bytes: u64,
    /// A file modified more recently than this may still be being written.
    pub settle_delay: Duration,
    /// Attempts for a file whose failure is technical.
    pub maximum_attempts: i64,
    pub retry_delay: Duration,
    pub tools: ToolSettings,
}

impl LibrarySettings {
    /// The default settings, without any source root.
    #[must_use]
    pub fn new(data_directory: PathBuf) -> Self {
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        Self {
            data_directory,
            source_roots: Vec::new(),
            scan_interval: Duration::from_hours(1),
            workers: cores.saturating_sub(2).max(1),
            full_cache_limit_bytes: 20 * 1024 * MEGABYTE,
            video_cache_limit_bytes: 50 * 1024 * MEGABYTE,
            settle_delay: Duration::from_secs(10),
            maximum_attempts: 3,
            retry_delay: Duration::from_mins(1),
            tools: ToolSettings::default(),
        }
    }

    fn read(
        data_directory: PathBuf,
        variable: &impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigurationError> {
        let optional = |name| variable(name).filter(|value: &String| !value.is_empty());
        let number = |name: &'static str, default: u64| {
            optional(name).map_or(Ok(default), |value| {
                value
                    .parse::<u64>()
                    .ok()
                    .filter(|number| (1..=u64::from(u32::MAX)).contains(number))
                    .ok_or_else(|| invalid(name, "expected a positive whole number"))
            })
        };
        let mut settings = Self::new(data_directory);
        if let Some(roots) = optional(SOURCE_ROOTS) {
            settings.source_roots = std::env::split_paths(&roots)
                .filter(|path| !path.as_os_str().is_empty())
                .map(|path| {
                    if path.is_absolute() {
                        Ok(path)
                    } else {
                        Err(invalid(SOURCE_ROOTS, "expected absolute paths"))
                    }
                })
                .collect::<Result<_, _>>()?;
        }
        settings.scan_interval =
            Duration::from_secs(number(SCAN_INTERVAL_MINUTES, 60)?.saturating_mul(60));
        if let Some(value) = optional(SETTLE_DELAY_SECONDS) {
            // Zero takes files as soon as they are seen, which tests want.
            let seconds: u32 = value
                .parse()
                .map_err(|_| invalid(SETTLE_DELAY_SECONDS, "expected a whole number"))?;
            settings.settle_delay = Duration::from_secs(seconds.into());
        }
        settings.workers = usize::try_from(number(INDEXING_WORKERS, settings.workers as u64)?)
            .map_err(|_| invalid(INDEXING_WORKERS, "too large"))?;
        settings.full_cache_limit_bytes = number(
            FULL_IMAGE_CACHE_MEGABYTES,
            settings.full_cache_limit_bytes / MEGABYTE,
        )?
        .saturating_mul(MEGABYTE);
        settings.video_cache_limit_bytes = number(
            VIDEO_CACHE_MEGABYTES,
            settings.video_cache_limit_bytes / MEGABYTE,
        )?
        .saturating_mul(MEGABYTE);
        let tools = &mut settings.tools;
        tools.timeout = Duration::from_secs(number(TOOL_TIMEOUT_SECONDS, tools.timeout.as_secs())?);
        tools.memory_limit_bytes =
            number(TOOL_MEMORY_MEGABYTES, tools.memory_limit_bytes / MEGABYTE)?
                .saturating_mul(MEGABYTE);
        for (name, path) in [
            (VIPS_PATH, &mut tools.vips),
            (VIPSHEADER_PATH, &mut tools.vipsheader),
            (FFMPEG_PATH, &mut tools.ffmpeg),
            (FFPROBE_PATH, &mut tools.ffprobe),
            (EXIFTOOL_PATH, &mut tools.exiftool),
        ] {
            if let Some(value) = optional(name) {
                *path = value.into();
            }
        }
        Ok(settings)
    }
}

#[derive(Debug, Clone)]
pub struct ServerConfiguration {
    pub library: LibrarySettings,
    pub listen_address: SocketAddr,
    pub data_directory: PathBuf,
    pub http: HttpSettings,
}

/// The only setting the account commands need.
pub fn data_directory(
    variable: impl Fn(&str) -> Option<String>,
) -> Result<PathBuf, ConfigurationError> {
    variable(DATA_DIRECTORY)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or(ConfigurationError::Missing(DATA_DIRECTORY))
}

impl ServerConfiguration {
    /// Reads the configuration from `variable`, which returns the value of an environment
    /// variable. Empty values count as unset.
    pub fn read(variable: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigurationError> {
        let optional = |name| variable(name).filter(|value: &String| !value.is_empty());

        let listen_address = optional(LISTEN_ADDRESS)
            .unwrap_or_else(|| DEFAULT_LISTEN_ADDRESS.to_owned())
            .parse()
            .map_err(|_| invalid(LISTEN_ADDRESS, "expected an address such as 127.0.0.1:8080"))?;

        let insecure_cookies = match optional(INSECURE_COOKIES).as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => return Err(invalid(INSECURE_COOKIES, "expected true or false")),
        };

        let admin_base_url =
            optional(ADMIN_BASE_URL).ok_or(ConfigurationError::Missing(ADMIN_BASE_URL))?;
        let admin_origin = origin_of(ADMIN_BASE_URL, &admin_base_url, insecure_cookies)?;
        let share_origin = optional(SHARE_BASE_URL).map_or_else(
            || Ok(admin_origin.clone()),
            |url| origin_of(SHARE_BASE_URL, &url, insecure_cookies),
        )?;

        let frontend_directory = optional(FRONTEND_DIRECTORY).map(PathBuf::from);
        if let Some(directory) = &frontend_directory
            && !directory.join("index.html").is_file()
        {
            return Err(invalid(
                FRONTEND_DIRECTORY,
                "the directory has no index.html",
            ));
        }

        let client_address_header = optional(CLIENT_ADDRESS_HEADER)
            .map(|name| {
                HeaderName::from_bytes(name.as_bytes())
                    .map_err(|_| invalid(CLIENT_ADDRESS_HEADER, "not a header name"))
            })
            .transpose()?;

        // Unlike the others, an empty value matters here: it enables nothing.
        let providers = variable(IDENTITY_PROVIDERS)
            .unwrap_or_else(|| ProviderKind::Password.name().to_owned());
        let identity_providers = providers
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(|name| {
                ProviderKind::from_name(name)
                    .ok_or_else(|| invalid(IDENTITY_PROVIDERS, "unknown identity provider"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if identity_providers.is_empty() {
            return Err(invalid(
                IDENTITY_PROVIDERS,
                "at least one identity provider must be enabled",
            ));
        }

        let data_directory = data_directory(&variable)?;
        Ok(Self {
            library: LibrarySettings::read(data_directory.clone(), &variable)?,
            listen_address,
            data_directory,
            http: HttpSettings {
                admin_origin,
                share_origin,
                frontend_directory,
                client_address_header,
                insecure_cookies,
                identity_providers,
            },
        })
    }
}

fn origin_of(
    name: &'static str,
    base_url: &str,
    insecure_cookies: bool,
) -> Result<String, ConfigurationError> {
    let error = |reason| invalid(name, reason);
    let uri: Uri = base_url.parse().map_err(|_| error("not a URL"))?;
    let scheme = uri
        .scheme_str()
        .filter(|scheme| matches!(*scheme, "http" | "https"))
        .ok_or_else(|| error("expected an http or https URL"))?;
    let authority = uri
        .authority()
        .filter(|authority| !authority.as_str().contains('@'))
        .ok_or_else(|| error("expected a host name, without user"))?;
    if !matches!(uri.path(), "" | "/") || uri.query().is_some() {
        return Err(error("expected no path and no query"));
    }
    let host = authority.host().to_ascii_lowercase();
    let loopback = matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]");
    if scheme == "http" && !loopback && !insecure_cookies {
        return Err(error(
            "browsers refuse secure cookies over http: use https, \
             or PHOTODYSSEY_INSECURE_COOKIES=true for development",
        ));
    }
    let default_port = if scheme == "https" { 443 } else { 80 };
    Ok(match authority.port_u16() {
        Some(port) if port != default_port => format!("{scheme}://{host}:{port}"),
        _ => format!("{scheme}://{host}"),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn read(variables: &[(&str, &str)]) -> Result<ServerConfiguration, ConfigurationError> {
        let variables: HashMap<_, _> = variables.iter().copied().collect();
        ServerConfiguration::read(|name| variables.get(name).map(|value| (*value).to_owned()))
    }

    const MINIMAL: [(&str, &str); 2] = [
        (DATA_DIRECTORY, "/data"),
        (ADMIN_BASE_URL, "https://Photos.example.org:443/"),
    ];

    #[test]
    fn defaults_are_applied_and_the_origin_is_normalised() {
        let configuration = read(&MINIMAL).unwrap();
        assert_eq!(configuration.listen_address.to_string(), "127.0.0.1:8080");
        assert_eq!(
            configuration.http.admin_origin,
            "https://photos.example.org"
        );
        assert_eq!(
            configuration.http.share_origin,
            "https://photos.example.org"
        );
        assert!(!configuration.http.insecure_cookies);
        assert!(configuration.http.client_address_header.is_none());
        assert_eq!(
            configuration.http.identity_providers,
            [ProviderKind::Password]
        );
    }

    #[test]
    fn a_server_without_identity_provider_does_not_start() {
        for providers in ["", " , ", "magic"] {
            let mut variables = MINIMAL.to_vec();
            variables.push((IDENTITY_PROVIDERS, providers));
            assert!(read(&variables).is_err(), "{providers:?}");
        }
    }

    #[test]
    fn mistakes_are_reported() {
        assert_eq!(
            read(&[]).unwrap_err(),
            ConfigurationError::Missing(ADMIN_BASE_URL)
        );
        for (name, value) in [
            (ADMIN_BASE_URL, "photos.example.org"),
            (ADMIN_BASE_URL, "http://photos.example.org"),
            (ADMIN_BASE_URL, "https://photos.example.org/admin"),
            (SHARE_BASE_URL, "share.example.org"),
            (SHARE_BASE_URL, "http://share.example.org"),
            (SHARE_BASE_URL, "https://share.example.org/path"),
            (LISTEN_ADDRESS, "8080"),
            (INSECURE_COOKIES, "yes"),
            (FRONTEND_DIRECTORY, "/does/not/exist"),
            (CLIENT_ADDRESS_HEADER, "not a header"),
        ] {
            let mut variables = MINIMAL.to_vec();
            variables.push((name, value));
            assert!(read(&variables).is_err(), "{name}={value}");
        }
    }

    #[test]
    fn the_library_settings_are_read() {
        let mut variables = MINIMAL.to_vec();
        variables.extend([
            (SOURCE_ROOTS, "/photos:/more photos"),
            (SCAN_INTERVAL_MINUTES, "5"),
            (INDEXING_WORKERS, "3"),
            (SETTLE_DELAY_SECONDS, "0"),
            (VIPS_PATH, "/opt/vips/bin/vips"),
        ]);
        let library = read(&variables).unwrap().library;
        assert_eq!(library.settle_delay, Duration::ZERO);
        assert_eq!(
            library.source_roots,
            [PathBuf::from("/photos"), PathBuf::from("/more photos")]
        );
        assert_eq!(library.scan_interval, Duration::from_mins(5));
        assert_eq!(library.workers, 3);
        assert_eq!(library.tools.vips, PathBuf::from("/opt/vips/bin/vips"));
        for (name, value) in [(SOURCE_ROOTS, "photos"), (INDEXING_WORKERS, "0")] {
            let mut variables = MINIMAL.to_vec();
            variables.push((name, value));
            assert!(read(&variables).is_err(), "{name}={value}");
        }
    }

    /// The committed example must work as it is, and describe every variable.
    #[test]
    fn the_example_file_is_valid_and_complete() {
        let example = include_str!("../../.env.example");
        let active: HashMap<String, String> = dotenvy::from_read_iter(example.as_bytes())
            .map(Result::unwrap)
            .collect();
        let configuration = ServerConfiguration::read(|name| {
            active
                .get(name)
                .cloned()
                .or_else(|| (name == DATA_DIRECTORY).then(|| "/data".to_owned()))
        })
        .unwrap();
        assert_eq!(configuration.library.source_roots.len(), 1);

        let described: Vec<&str> = example
            .lines()
            .map(|line| line.trim_start_matches("# "))
            .filter_map(|line| line.split_once('='))
            .map(|(name, _)| name)
            .filter(|name| name.starts_with("PHOTODYSSEY_"))
            .collect();
        let known: Vec<&str> = include_str!("configuration.rs")
            .lines()
            .filter_map(|line| line.strip_prefix("pub const ")?.split('"').nth(1))
            .filter(|name| name.starts_with("PHOTODYSSEY_"))
            .collect();
        assert!(known.len() > 10);
        for name in &known {
            assert!(described.contains(name), "{name} is not described");
        }
        for name in &described {
            assert!(known.contains(name), "{name} does not exist");
        }
    }

    #[test]
    fn development_over_http_is_possible() {
        let configuration = read(&[
            (DATA_DIRECTORY, "/data"),
            (ADMIN_BASE_URL, "http://localhost:5173"),
            (INSECURE_COOKIES, "true"),
        ])
        .unwrap();
        assert_eq!(configuration.http.admin_origin, "http://localhost:5173");
    }
}
