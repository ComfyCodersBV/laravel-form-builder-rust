use std::fmt;

#[derive(Debug)]
pub enum Error {
    Definition(String),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Definition(problem) => write!(formatter, "invalid form definition: {problem}"),
        }
    }
}

impl std::error::Error for Error {}
