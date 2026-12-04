use laravel::http::UploadedFile;
use laravel::validation::{Field, Message, RuleError, ValidationRule};

use crate::upload::Uploads;

const IMAGE_EXTENSIONS: [&str; 5] = ["jpg", "png", "gif", "bmp", "webp"];

pub(crate) enum FileCheck {
    File,
    Image,
    Mimes(Vec<String>),
    MimeTypes(Vec<String>),
    Extensions(Vec<String>),
}

pub(crate) struct UploadRule {
    pub(crate) check: FileCheck,
    pub(crate) uploads: Uploads,
}

impl ValidationRule for UploadRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let passes = self
            .uploads
            .file(field.value, field.name)
            .is_some_and(|file| self.check.accepts(file));

        if passes {
            return Ok(());
        }

        Err(field.reject(self.check.message()))
    }
}

impl FileCheck {
    fn accepts(&self, file: &UploadedFile) -> bool {
        match self {
            Self::File => true,
            Self::Image => file
                .extension()
                .is_some_and(|extension| IMAGE_EXTENSIONS.contains(&extension)),
            Self::Mimes(extensions) => file.extension().is_some_and(|detected| {
                extensions
                    .iter()
                    .any(|extension| normalize(extension) == normalize(detected))
            }),
            Self::MimeTypes(types) => file.content_type().is_some_and(|detected| {
                types.iter().any(|kind| match kind.strip_suffix("/*") {
                    Some(family) => detected
                        .split('/')
                        .next()
                        .is_some_and(|detected| detected.eq_ignore_ascii_case(family)),
                    None => kind.eq_ignore_ascii_case(detected),
                })
            }),
            Self::Extensions(extensions) => file.client_extension().is_some_and(|client| {
                extensions
                    .iter()
                    .any(|extension| extension.eq_ignore_ascii_case(client))
            }),
        }
    }

    fn message(&self) -> Message {
        match self {
            Self::File => Message::new("The :attribute field must be a file."),
            Self::Image => Message::new("The :attribute field must be an image."),
            Self::Mimes(values) | Self::MimeTypes(values) => {
                Message::new("The :attribute field must be a file of type: :values.")
                    .with("values", values.join(", "))
            }
            Self::Extensions(values) => Message::new(
                "The :attribute field must have one of the following extensions: :values.",
            )
            .with("values", values.join(", ")),
        }
    }
}

fn normalize(extension: &str) -> String {
    let extension = extension.to_ascii_lowercase();

    if extension == "jpeg" {
        return "jpg".to_owned();
    }

    extension
}
