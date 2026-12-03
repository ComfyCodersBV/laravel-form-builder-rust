mod error;
mod field;
mod html;
mod php;
mod provider;
mod rule;

pub use error::Error;
pub use field::{Autocomplete, Field, FormField, TextInput, Textfield, kind};
pub use provider::{FormBuilderServiceProvider, FormSettings};
pub use rule::FieldRule;

pub const SCHEMA_VERSION: &str = "1.20";

pub type Text = Field<kind::Text>;

pub type Result<T> = std::result::Result<T, Error>;
