use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;

use crate::http::csrf::{InvalidPublicOrigin, PublicOrigin};
use crate::members::BlockListKey;

/// Configuration read from the environment at startup.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    /// Where the API listens; `127.0.0.1:8081` behind Next.js in the production container.
    pub bind_addr: SocketAddr,
    /// The origin the site is served from, which the CSRF check compares `Origin` with
    /// (ADR 0011). It has no default: a wrong guess would refuse every write, or accept a
    /// forged one.
    pub public_origin: PublicOrigin,
    /// How a **Login code** reaches its address (ADR 0012). It has no default: a production
    /// that forgot it would log codes, or a contributor's stack would try to reach AWS.
    pub login_code_sender: LoginCodeSenderConfig,
    /// `BLOCK_LIST_KEY`, the secret a departed **Blocked** **Login** is hashed under on the
    /// block list (ADR 0020). It has no default, in any mode: a guessed key would hash every
    /// departed Login under a key anyone can read, and one that changed would void the list.
    pub block_list_key: BlockListKey,
    /// Where pictures are kept (ADR 0024). It has no default: a production that forgot it
    /// would write them to a disk a deploy erases.
    pub image_store: ImageStoreConfig,
    /// How a **Repository's** host is asked about it (ADR 0025). Production needs no variable:
    /// the default is `live`, so forgetting it never lets an invented one in.
    pub repository_hosts: RepositoryHostsConfig,
}

/// What `REPOSITORY_HOSTS` says answers for the hosts of **Repositories**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryHostsConfig {
    /// `live`, the default: the hosts themselves, once the request to them is written (#338).
    Live,
    /// `sample`: a fixed set of invented **Repositories**, with no network, for `just dev` and
    /// `just prod-local`.
    Sample,
}

impl RepositoryHostsConfig {
    /// The value of `REPOSITORY_HOSTS` that selects it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Sample => "sample",
        }
    }
}

/// Where `IMAGE_STORE` says pictures are kept. No value selects the tests' memory store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageStoreConfig {
    /// `directory`: files under `IMAGE_STORE_DIRECTORY`, for `just dev` and `just prod-local`.
    Directory(PathBuf),
    /// `bucket`: objects in the private R2 bucket, production's (ADR 0024).
    Bucket(BucketConfig),
}

impl ImageStoreConfig {
    /// The store `IMAGE_STORE` selects, for what needs nothing else of [`Config`]: the test run
    /// by hand against the real bucket.
    ///
    /// # Errors
    ///
    /// [`ConfigError`] when the selector or a variable its store needs is missing or wrong.
    pub fn from_env() -> Result<Self, ConfigError> {
        parse_image_store("IMAGE_STORE")
    }
}

/// What reaching the bucket needs. Terraform sets every one in production from the bucket's
/// own attributes. The names are not the `AWS_*` ones, which hold SES's key.
#[derive(Clone, PartialEq, Eq)]
pub struct BucketConfig {
    /// `IMAGE_STORE_ENDPOINT`: the account's S3 endpoint with no bucket in it,
    /// `https://<account id>.r2.cloudflarestorage.com`.
    pub endpoint: String,
    /// `IMAGE_STORE_BUCKET`: the bucket's name, which goes in the path of every request.
    pub bucket: String,
    /// `IMAGE_STORE_ACCESS_KEY_ID`: the bucket's S3 key.
    pub access_key_id: String,
    /// `IMAGE_STORE_SECRET_ACCESS_KEY`: the S3 key's secret.
    pub secret_access_key: String,
}

/// Never prints the secret, so it cannot reach a log through `{:?}`.
impl std::fmt::Debug for BucketConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("BucketConfig")
            .field("endpoint", &self.endpoint)
            .field("bucket", &self.bucket)
            .field("access_key_id", &self.access_key_id)
            .finish_non_exhaustive()
    }
}

/// How `LOGIN_CODE_SENDER` says a **Login code** is sent.
#[derive(Debug, Clone)]
pub enum LoginCodeSenderConfig {
    /// `log`: written to the log, for local development.
    Log,
    /// `ses`: emailed through Amazon SES, with the settings only it needs.
    Ses(SesConfig),
}

impl LoginCodeSenderConfig {
    /// The sender `LOGIN_CODE_SENDER` selects, for a command that sends email and needs
    /// nothing else of [`Config`].
    ///
    /// # Errors
    ///
    /// [`ConfigError`] when the selector or a variable `ses` needs is missing or wrong.
    pub fn from_env() -> Result<Self, ConfigError> {
        parse_sender("LOGIN_CODE_SENDER")
    }
}

/// What sending through Amazon SES needs (ADR 0016). Terraform sets every one in production.
#[derive(Clone)]
pub struct SesConfig {
    /// `AWS_REGION`: the region of the SES endpoint and of the identity mail is sent from.
    pub region: String,
    /// `AWS_ACCESS_KEY_ID`: the sending key.
    pub access_key_id: String,
    /// `AWS_SECRET_ACCESS_KEY`: the sending key's secret.
    pub secret_access_key: String,
    /// `LOGIN_EMAIL_FROM`: the address the email comes from.
    pub from: String,
    /// `SES_CONFIGURATION_SET`: the configuration set that suppresses bounces and complaints.
    pub configuration_set: String,
    /// Where the email to the **Operator** goes and comes from (spec #202).
    pub operator: OperatorAddresses,
}

/// The two addresses of the email to the **Operator**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorAddresses {
    /// `OPERATOR_EMAIL_FROM`: the address it comes from, on the SES mail domain.
    pub from: String,
    /// `OPERATOR_EMAIL_TO`: the Operator's mailbox.
    pub to: String,
}

/// Never prints the secret, so it cannot reach a log through `{:?}`.
impl std::fmt::Debug for SesConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SesConfig")
            .field("region", &self.region)
            .field("access_key_id", &self.access_key_id)
            .field("from", &self.from)
            .field("configuration_set", &self.configuration_set)
            .field("operator", &self.operator)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0} must be set")]
    Missing(&'static str),
    #[error("{name} is not a valid socket address: {value}")]
    InvalidAddr { name: &'static str, value: String },
    /// `LOGIN_CODE_SENDER` names a sender that configuration cannot select.
    #[error("{name} must be `log` or `ses`, not `{value}`")]
    InvalidSender { name: &'static str, value: String },
    /// `IMAGE_STORE` names a store that configuration cannot select.
    #[error("{name} must be `directory` or `bucket`, not `{value}`")]
    InvalidImageStore { name: &'static str, value: String },
    /// `REPOSITORY_HOSTS` names an adapter that does not exist.
    #[error("{name} must be `live` or `sample`, not `{value}`")]
    InvalidRepositoryHosts { name: &'static str, value: String },
    #[error("{name} is {reason}")]
    InvalidOrigin {
        name: &'static str,
        /// Not the error's `source`, which the log would print a second time after the message.
        reason: InvalidPublicOrigin,
    },
}

const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8081";

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            bind_addr: parse_addr("API_BIND_ADDR", DEFAULT_BIND_ADDR)?,
            public_origin: parse_origin("PUBLIC_ORIGIN")?,
            login_code_sender: parse_sender("LOGIN_CODE_SENDER")?,
            block_list_key: parse_block_list_key("BLOCK_LIST_KEY")?,
            image_store: parse_image_store("IMAGE_STORE")?,
            repository_hosts: parse_repository_hosts("REPOSITORY_HOSTS")?,
        })
    }
}

fn required(name: &'static str) -> Result<String, ConfigError> {
    env::var(name).map_err(|_| ConfigError::Missing(name))
}

/// A variable that must say something: set to nothing, it is as good as missing.
fn required_and_not_empty(name: &'static str) -> Result<String, ConfigError> {
    required(name).and_then(|value| {
        if value.is_empty() {
            Err(ConfigError::Missing(name))
        } else {
            Ok(value)
        }
    })
}

/// The sender `name` selects. The SES settings are read, and required, only for `ses`.
fn parse_sender(name: &'static str) -> Result<LoginCodeSenderConfig, ConfigError> {
    let value = required(name)?;
    match value.as_str() {
        "log" => Ok(LoginCodeSenderConfig::Log),
        "ses" => Ok(LoginCodeSenderConfig::Ses(SesConfig {
            region: required_and_not_empty("AWS_REGION")?,
            access_key_id: required_and_not_empty("AWS_ACCESS_KEY_ID")?,
            secret_access_key: required_and_not_empty("AWS_SECRET_ACCESS_KEY")?,
            from: required_and_not_empty("LOGIN_EMAIL_FROM")?,
            configuration_set: required_and_not_empty("SES_CONFIGURATION_SET")?,
            operator: OperatorAddresses {
                from: required_and_not_empty("OPERATOR_EMAIL_FROM")?,
                to: required_and_not_empty("OPERATOR_EMAIL_TO")?,
            },
        })),
        _ => Err(ConfigError::InvalidSender { name, value }),
    }
}

/// The store `name` selects. Its directory is read, and required, only for `directory`, and
/// the bucket's settings only for `bucket`.
fn parse_image_store(name: &'static str) -> Result<ImageStoreConfig, ConfigError> {
    let value = required(name)?;
    match value.as_str() {
        "directory" => Ok(ImageStoreConfig::Directory(
            required_and_not_empty("IMAGE_STORE_DIRECTORY")?.into(),
        )),
        "bucket" => Ok(ImageStoreConfig::Bucket(BucketConfig {
            endpoint: required_and_not_empty("IMAGE_STORE_ENDPOINT")?,
            bucket: required_and_not_empty("IMAGE_STORE_BUCKET")?,
            access_key_id: required_and_not_empty("IMAGE_STORE_ACCESS_KEY_ID")?,
            secret_access_key: required_and_not_empty("IMAGE_STORE_SECRET_ACCESS_KEY")?,
        })),
        _ => Err(ConfigError::InvalidImageStore { name, value }),
    }
}

/// The adapter `name` selects. Only a variable that is not set is the default: set to nothing,
/// it is a value like any other it does not know.
fn parse_repository_hosts(name: &'static str) -> Result<RepositoryHostsConfig, ConfigError> {
    let Some(value) = env::var_os(name) else {
        return Ok(RepositoryHostsConfig::Live);
    };
    match value.to_str() {
        Some("live") => Ok(RepositoryHostsConfig::Live),
        Some("sample") => Ok(RepositoryHostsConfig::Sample),
        _ => Err(ConfigError::InvalidRepositoryHosts {
            name,
            value: value.to_string_lossy().into_owned(),
        }),
    }
}

fn parse_addr(name: &'static str, default: &str) -> Result<SocketAddr, ConfigError> {
    let value = env::var(name).unwrap_or_else(|_| default.to_owned());
    value
        .parse()
        .map_err(|_| ConfigError::InvalidAddr { name, value })
}

/// The key `name` holds; set to nothing, it is as good as missing.
fn parse_block_list_key(name: &'static str) -> Result<BlockListKey, ConfigError> {
    BlockListKey::new(&required(name)?).ok_or(ConfigError::Missing(name))
}

fn parse_origin(name: &'static str) -> Result<PublicOrigin, ConfigError> {
    required(name)?
        .parse()
        .map_err(|reason| ConfigError::InvalidOrigin { name, reason })
}
