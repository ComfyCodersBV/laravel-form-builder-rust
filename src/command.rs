use std::fs;
use std::path::{Path, PathBuf};

use laravel::console::{Console, clap};

use crate::naming::{snake_case, studly_case};

const STUB: &str = include_str!("../resources/stubs/form.stub");
const CUSTOM_STUB: &str = "stubs/form.stub";
const FORMS_DIRECTORY: &str = "src/forms";
const INVALID_NAME: u8 = 1;
const PLACEHOLDERS: [&str; 4] = ["{{ class }}", "{{class}}", "{{ name }}", "{{name}}"];
const KEYWORDS: [&str; 52] = [
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "Self", "static", "struct", "super", "trait", "true", "try", "type",
    "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

#[derive(clap::Parser)]
#[command(name = "make:form", about = "Create a new form definition")]
pub struct MakeForm {
    #[arg(help = "The name of the form, such as ContactForm or Admin/UserForm")]
    name: String,
    #[arg(short, long, help = "Create the form even if the form already exists")]
    force: bool,
}

#[laravel::console::command]
impl MakeForm {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let base_path = laravel::config().app.base_path.clone();
        let stub = stub(&base_path)?;

        let Some(form) = FormFile::parse(&self.name, &stub_identifiers(&stub)) else {
            console.error(format!(
                "The name \"{}\" is not a valid form name. Use letters, digits and underscores, with / between folders, no Rust keyword and no name the stub uses.",
                self.name
            ));

            return Ok(INVALID_NAME);
        };

        let file = base_path.join(form.path());

        if file.exists() && !self.force {
            console.error("Form already exists.");

            return Ok(0);
        }

        fs::create_dir_all(file.parent().unwrap_or(&base_path))?;
        fs::write(&file, form.contents(&stub))?;

        console.info(format!(
            "Form [{}] created successfully.",
            form.path().display()
        ));
        console.line(format!(
            "Add `pub mod {};` to {}.rs to use it.",
            form.module(),
            form.parent_module().display()
        ));

        Ok(0)
    }
}

struct FormFile {
    folders: Vec<String>,
    class: String,
}

impl FormFile {
    fn parse(name: &str, stub_identifiers: &[String]) -> Option<Self> {
        let mut segments: Vec<&str> = name
            .split(['/', '\\'])
            .filter(|segment| !segment.is_empty())
            .collect();
        let last = segments.pop()?;

        if !segments
            .iter()
            .chain([&last])
            .all(|segment| is_identifier(segment))
        {
            return None;
        }

        let class = studly_case(last);
        let folders: Vec<String> = segments.into_iter().map(snake_case).collect();

        if is_keyword(&class) || stub_identifiers.contains(&class) {
            return None;
        }

        if is_keyword(&snake_case(&class)) || folders.iter().any(|folder| is_keyword(folder)) {
            return None;
        }

        Some(Self { folders, class })
    }

    fn module(&self) -> String {
        snake_case(&self.class)
    }

    fn parent_module(&self) -> PathBuf {
        self.folders
            .iter()
            .fold(PathBuf::from(FORMS_DIRECTORY), |path, folder| {
                path.join(folder)
            })
    }

    fn path(&self) -> PathBuf {
        self.parent_module().join(format!("{}.rs", self.module()))
    }

    fn contents(&self, stub: &str) -> String {
        let name = self.class.to_lowercase();

        stub.replace("{{ class }}", &self.class)
            .replace("{{class}}", &self.class)
            .replace("{{ name }}", &name)
            .replace("{{name}}", &name)
    }
}

fn is_identifier(segment: &str) -> bool {
    segment
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && segment.chars().all(is_identifier_character)
        && segment.chars().any(|character| character != '_')
}

fn is_keyword(name: &str) -> bool {
    KEYWORDS.contains(&name)
}

fn stub_identifiers(stub: &str) -> Vec<String> {
    PLACEHOLDERS
        .iter()
        .fold(stub.to_owned(), |stub, placeholder| {
            stub.replace(placeholder, " ")
        })
        .split(|character: char| !is_identifier_character(character))
        .filter(|identifier| !identifier.is_empty())
        .map(str::to_owned)
        .collect()
}

fn is_identifier_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn stub(base_path: &Path) -> std::io::Result<String> {
    let custom = base_path.join(CUSTOM_STUB);

    if !custom.exists() {
        return Ok(STUB.to_owned());
    }

    fs::read_to_string(custom)
}
