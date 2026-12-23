//! Settings read from the environment, validated before anything starts.

use std::net::SocketAddr;
use std::path::PathBuf;

use axum::http::{HeaderName, Uri};

use crate::authentication::ProviderKind;

pub const LISTEN_ADDRESS: &str = "PHOTODYSSEY_LISTEN_ADDRESS";
pub const DATA_DIRECTORY: &str = "PHOTODYSSEY_DATA_DIRECTORY";
pub const ADMIN_BASE_URL: &str = "PHOTODYSSEY_ADMIN_BASE_URL";
pub const FRONTEND_DIRECTORY: &str = "PHOTODYSSEY_FRONTEND_DIRECTORY";
pub const CLIENT_ADDRESS_HEADER: &str = "PHOTODYSSEY_CLIENT_ADDRESS_HEADER";
pub const INSECURE_COOKIES: &str = "PHOTODYSSEY_INSECURE_COOKIES";
pub const IDENTITY_PROVIDERS: &str = "PHOTODYSSEY_IDENTITY_PROVIDERS";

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
    pub frontend_directory: Option<PathBuf>,
    /// Header holding the client address, set by a trusted proxy.
    pub client_address_header: Option<HeaderName>,
    pub insecure_cookies: bool,
    pub identity_providers: Vec<ProviderKind>,
}

#[derive(Debug, Clone)]
pub struct ServerConfiguration {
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
        let admin_origin = origin_of(&admin_base_url, insecure_cookies)?;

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

        Ok(Self {
            listen_address,
            data_directory: data_directory(&variable)?,
            http: HttpSettings {
                admin_origin,
                frontend_directory,
                client_address_header,
                insecure_cookies,
                identity_providers,
            },
        })
    }
}

fn origin_of(base_url: &str, insecure_cookies: bool) -> Result<String, ConfigurationError> {
    let error = |reason| invalid(ADMIN_BASE_URL, reason);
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
