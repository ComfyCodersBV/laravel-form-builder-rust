use std::fmt;

#[derive(Debug)]
pub enum Error {
    Serialization(serde_json::Error),
    Definition(String),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Serialization(error) => write!(formatter, "form data did not serialize: {error}"),
            Self::Definition(problem) => write!(formatter, "invalid form definition: {problem}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Definition(_) => None,
            Self::Serialization(error) => Some(error),
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Serialization(error)
    }
}
