mod dates;
mod exclusion;
mod options;
mod translate;
mod types;

use laravel::validation::ValidationError;
use serde_json::{Map, Value};

use crate::data;
use crate::provider::FormSettings;
use crate::rule::FieldRule;
use crate::{Error, Result};

pub(crate) async fn validated_values(
    rules: Vec<(String, Vec<FieldRule>)>,
    attributes: &[(String, String)],
    mut input: Map<String, Value>,
    settings: &FormSettings,
) -> std::result::Result<Map<String, Value>, ValidationError> {
    let exclusion =
        exclusion::exclude(rules, &input).map_err(|problem| failure(Error::Definition(problem)))?;
    let validator = translate::validator(&exclusion.kept, attributes, settings).map_err(failure)?;

    validator.validate(&input).await?;

    for name in &exclusion.excluded {
        data::forget(&mut input, name);
    }

    let mut validated = Map::new();

    for (name, _) in &exclusion.kept {
        if let Some(value) = data::get(&input, name) {
            data::set(&mut validated, name, value.clone());
        }
    }

    Ok(validated)
}

pub(crate) fn failure(error: Error) -> ValidationError {
    ValidationError::Failed(laravel::Error::from(error))
}

pub(crate) fn definition<T>(result: Result<T>) -> std::result::Result<T, ValidationError> {
    result.map_err(failure)
}
