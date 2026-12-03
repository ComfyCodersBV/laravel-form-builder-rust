mod error;
mod provider;

pub use error::Error;
pub use provider::{FormBuilderServiceProvider, FormSettings};

pub const SCHEMA_VERSION: &str = "1.20";

pub type Result<T> = std::result::Result<T, Error>;
