mod condition;
mod error;
mod field;
mod form;
mod html;
mod naming;
mod php;
mod provider;
mod query;
mod rule;

pub use error::Error;
pub use field::{Autocomplete, Field, FormField, TextInput, Textfield, kind};
pub use form::{FormConfig, FormDefinition, RESERVED_FIELD_NAMES};
pub use provider::{FormBuilderServiceProvider, FormSettings};
pub use rule::FieldRule;

pub const SCHEMA_VERSION: &str = "1.20";

pub type Text = Field<kind::Text>;

pub type Result<T> = std::result::Result<T, Error>;
