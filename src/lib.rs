mod charset;
mod command;
mod condition;
mod data;
mod date;
mod error;
mod field;
mod form;
mod html;
mod moment;
mod money;
mod naming;
mod option;
mod php;
mod precognition;
mod provider;
mod query;
mod rule;
mod safe_href;
mod translations;
mod upload;
mod validation;
mod zone_abbreviation;

pub use charset::Charset;
pub use command::MakeForm;
pub use date::{AvailableDate, DateBounds, DisabledDate, MarkedDate};
pub use error::Error;
pub use field::{
    Autocomplete, Checkable, Choice, Clickable, Container, CurrentFile, DatePicker, Field,
    FormField, Inline, NumberValue, TextInput, Textfield, Upload, kind,
};
pub use form::{FormConfig, FormDefinition, RESERVED_FIELD_NAMES, ValidatedForm};
pub use money::MoneyBounds;
pub use option::{DependentOption, DisabledOption};
pub use provider::{FormBuilderServiceProvider, FormSettings};
pub use rule::FieldRule;
pub use safe_href::SafeHref;

pub const SCHEMA_VERSION: &str = "1.20";

pub type Button = Field<kind::Button>;
pub type Checkbox = Field<kind::Checkbox>;
pub type Checkboxes = Field<kind::Checkboxes>;
pub type Color = Field<kind::Color>;
pub type Date = Field<kind::Date>;
pub type DateTime = Field<kind::DateTime>;
pub type DeleteButton = Field<kind::DeleteButton>;
pub type Display = Field<kind::Display>;
pub type Email = Field<kind::Email>;
pub type File = Field<kind::File>;
pub type Files = Field<kind::Files>;
pub type Hidden = Field<kind::Hidden>;
pub type KeyValue = Field<kind::KeyValue>;
pub type Money = Field<kind::Money>;
pub type Number = Field<kind::Number>;
pub type Password = Field<kind::Password>;
pub type Radio = Field<kind::Radio>;
pub type Radios = Field<kind::Radio>;
pub type Recaptcha = Field<kind::Recaptcha>;
pub type Repeater = Field<kind::Repeater>;
pub type Section = Field<kind::Section>;
pub type Select = Field<kind::Select>;
pub type Step = Field<kind::Step>;
pub type Submit = Field<kind::Submit>;
pub type Tags = Field<kind::Tags>;
pub type Text = Field<kind::Text>;
pub type Textarea = Field<kind::Textarea>;
pub type Time = Field<kind::Time>;
pub type Toggle = Field<kind::Toggle>;
pub type Translatable = Field<kind::Translatable>;
pub type Wysiwyg = Field<kind::Wysiwyg>;

pub type Result<T> = std::result::Result<T, Error>;
