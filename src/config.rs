use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockMode {
    System,
    Manual,
}

#[derive(Clone)]
pub struct Config {
    pub log_level: String,
    pub database_url: String,
    pub bind_addr: SocketAddr,
    pub operator_api_key: String,
    pub clock_mode: ClockMode,
    pub random_seed: u64,
    pub session_secret: String,
    pub webhook_secret: String,
    pub join_rate_limit_per_minute: i64,
    pub development: bool,
    pub static_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub variable: &'static str,
    pub problem: &'static str,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "invalid configuration: {} {}",
            self.variable, self.problem
        )
    }
}

impl std::error::Error for ConfigError {}

type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

fn required(lookup: Lookup, variable: &'static str) -> Result<String, ConfigError> {
    lookup(variable)
        .filter(|value| !value.is_empty())
        .ok_or(ConfigError {
            variable,
            problem: "is missing",
        })
}

fn one_of(
    lookup: Lookup,
    variable: &'static str,
    allowed: &[&'static str],
) -> Result<&'static str, ConfigError> {
    let value = required(lookup, variable)?;
    allowed
        .iter()
        .find(|candidate| **candidate == value)
        .copied()
        .ok_or(ConfigError {
            variable,
            problem: "has an unsupported value",
        })
}

fn parsed<T: std::str::FromStr>(lookup: Lookup, variable: &'static str) -> Result<T, ConfigError> {
    required(lookup, variable)?
        .parse()
        .map_err(|_| ConfigError {
            variable,
            problem: "is not a valid value",
        })
}

impl Config {
    pub fn from_lookup(lookup: Lookup) -> Result<Self, ConfigError> {
        let app_env = one_of(lookup, "APP_ENV", &["development", "test", "production"])?;
        let log_level = one_of(
            lookup,
            "LOG_LEVEL",
            &["error", "warn", "info", "debug", "trace"],
        )?;
        let random_seed = parsed::<u64>(lookup, "RANDOM_SEED")?;
        let database_url = required(lookup, "DATABASE_URL")?;
        if !database_url.starts_with("postgres://") && !database_url.starts_with("postgresql://") {
            return Err(ConfigError {
                variable: "DATABASE_URL",
                problem: "must be a PostgreSQL URL",
            });
        }
        let bind_addr = parsed(lookup, "BIND_ADDR")?;
        let operator_api_key = required(lookup, "OPERATOR_API_KEY")?;
        let session_secret = required(lookup, "SESSION_SECRET")?;
        let webhook_secret = required(lookup, "PAYMENT_WEBHOOK_SECRET")?;
        let clock_mode = match one_of(lookup, "CLOCK_MODE", &["system", "manual"])? {
            "manual" if app_env == "test" => ClockMode::Manual,
            "manual" => {
                return Err(ConfigError {
                    variable: "CLOCK_MODE",
                    problem: "manual is only allowed when APP_ENV is test",
                });
            }
            _ => ClockMode::System,
        };
        let join_rate_limit_per_minute = parsed::<u32>(lookup, "JOIN_RATE_LIMIT_PER_MINUTE")?;
        if join_rate_limit_per_minute == 0 {
            return Err(ConfigError {
                variable: "JOIN_RATE_LIMIT_PER_MINUTE",
                problem: "must be at least 1",
            });
        }
        let static_dir = lookup("STATIC_DIR")
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from);
        Ok(Self {
            log_level: log_level.to_owned(),
            database_url,
            bind_addr,
            operator_api_key,
            clock_mode,
            random_seed,
            session_secret,
            webhook_secret,
            join_rate_limit_per_minute: i64::from(join_rate_limit_per_minute),
            development: app_env == "development",
            static_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: [(&str, &str); 10] = [
        ("APP_ENV", "test"),
        ("LOG_LEVEL", "info"),
        ("RANDOM_SEED", "1"),
        (
            "DATABASE_URL",
            "postgresql://user:secret-password@localhost:5432/db",
        ),
        ("BIND_ADDR", "127.0.0.1:0"),
        ("OPERATOR_API_KEY", "operator-secret-value"),
        ("SESSION_SECRET", "session-secret-value"),
        ("PAYMENT_WEBHOOK_SECRET", "webhook-secret-value"),
        ("CLOCK_MODE", "manual"),
        ("JOIN_RATE_LIMIT_PER_MINUTE", "30"),
    ];

    fn load(changes: &[(&str, Option<&str>)]) -> Result<Config, ConfigError> {
        let lookup = |name: &str| {
            if let Some((_, replacement)) = changes.iter().find(|(key, _)| *key == name) {
                return replacement.map(str::to_owned);
            }
            VALID
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        };
        Config::from_lookup(&lookup)
    }

    #[test]
    fn accepts_a_complete_configuration() {
        let config = load(&[]);
        assert_eq!(
            config.as_ref().map(|found| found.clock_mode),
            Ok(ClockMode::Manual)
        );
        assert_eq!(config.map(|found| found.bind_addr.port()), Ok(0));
    }

    #[test]
    fn names_the_variable_that_is_missing_or_invalid() {
        let cases: [(&str, Option<&str>); 9] = [
            ("APP_ENV", Some("staging")),
            ("LOG_LEVEL", Some("loud")),
            ("RANDOM_SEED", Some("abc")),
            ("DATABASE_URL", None),
            ("BIND_ADDR", Some("not-an-address")),
            ("OPERATOR_API_KEY", Some("")),
            ("CLOCK_MODE", Some("fast")),
            ("JOIN_RATE_LIMIT_PER_MINUTE", Some("0")),
            ("SESSION_SECRET", None),
        ];
        for (variable, value) in cases {
            let error = load(&[(variable, value)]).err().map(|found| found.variable);
            assert_eq!(error, Some(variable), "{variable}");
        }
    }

    #[test]
    fn manual_clock_is_refused_outside_the_test_environment() {
        let error = load(&[("APP_ENV", Some("production"))]).err();
        assert_eq!(error.map(|found| found.variable), Some("CLOCK_MODE"));
        assert!(
            load(&[
                ("APP_ENV", Some("production")),
                ("CLOCK_MODE", Some("system"))
            ])
            .is_ok()
        );
    }

    #[test]
    fn error_text_never_contains_configured_values() {
        let text = load(&[("BIND_ADDR", Some("not-an-address"))])
            .err()
            .map(|error| error.to_string());
        let text = text.unwrap_or_default();
        for (_, value) in VALID {
            assert!(!text.contains(value), "{text}");
        }
    }
}
