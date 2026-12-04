use std::fs;
use std::path::{Path, PathBuf};

use laravel::Application;
use laravel::testing::MakesConsoleRequests;
use tranquil_tools_form_builder::MakeForm;

struct Project {
    path: PathBuf,
}

impl Project {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "form-builder-make-form-{}-{test}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);

        fs::create_dir_all(&path).unwrap();

        Self { path }
    }

    fn app(&self) -> Application {
        Application::configure()
            .for_testing(&self.path)
            .with_commands(|commands, _| {
                commands.add::<MakeForm>();
            })
            .create()
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.path.join(file)).unwrap()
    }

    fn write(&self, file: &str, contents: &str) {
        let path = self.path.join(file);

        fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).unwrap();
        fs::write(path, contents).unwrap();
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[laravel::test]
async fn it_writes_a_form_definition_from_the_stub() {
    let project = Project::new("stub");

    project
        .app()
        .command("make:form contact_form")
        .await
        .assert_successful()
        .assert_error_output_contains("Form [src/forms/contact_form.rs] created successfully.")
        .assert_output_contains("Add `pub mod contact_form;` to src/forms.rs to use it.");

    let form = project.read("src/forms/contact_form.rs");

    assert!(form.contains("pub struct ContactForm;"));
    assert!(form.contains("impl FormDefinition for ContactForm {"));
}

#[laravel::test]
async fn it_puts_a_nested_form_in_its_folder() {
    let project = Project::new("nested");

    project
        .app()
        .command("make:form Admin/UserForm")
        .await
        .assert_successful();

    assert!(
        project
            .read("src/forms/admin/user_form.rs")
            .contains("pub struct UserForm;")
    );
}

#[laravel::test]
async fn it_keeps_an_existing_form_unless_forced() {
    let project = Project::new("existing");

    project.write("src/forms/contact_form.rs", "mine");

    project
        .app()
        .command("make:form ContactForm")
        .await
        .assert_successful()
        .assert_error_output_contains("Form already exists.");

    assert_eq!(project.read("src/forms/contact_form.rs"), "mine");

    project
        .app()
        .command("make:form ContactForm --force")
        .await
        .assert_successful();

    assert!(
        project
            .read("src/forms/contact_form.rs")
            .contains("pub struct ContactForm;")
    );
}

#[laravel::test]
async fn it_uses_the_stub_of_the_application_when_it_has_one() {
    let project = Project::new("custom");

    project.write("stubs/form.stub", "struct {{ class }}; // {{name}}\n");

    project
        .app()
        .command("make:form ContactForm")
        .await
        .assert_successful();

    assert_eq!(
        project.read("src/forms/contact_form.rs"),
        "struct ContactForm; // contactform\n"
    );
}

#[laravel::test]
async fn it_refuses_a_name_that_is_no_rust_identifier() {
    let project = Project::new("invalid");

    project
        .app()
        .command("make:form contact-form")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("is not a valid form name");

    assert!(!project.path.join("src").exists());
}

#[laravel::test]
async fn it_refuses_a_name_whose_module_is_a_rust_keyword() {
    let project = Project::new("keyword");

    for name in [
        "type",
        "Match",
        "loop",
        "mod",
        "super",
        "crate",
        "self",
        "Self",
        "yield",
        "Admin/type/UserForm",
    ] {
        project
            .app()
            .command(&format!("make:form {name}"))
            .await
            .assert_exit_code(1)
            .assert_error_output_contains("is not a valid form name");
    }

    assert!(!project.path.join("src").exists());
}

#[laravel::test]
async fn it_refuses_a_name_the_stub_imports() {
    let project = Project::new("imports");

    for name in [
        "Text",
        "Submit",
        "FormConfig",
        "FormDefinition",
        "form_config",
    ] {
        project
            .app()
            .command(&format!("make:form {name}"))
            .await
            .assert_exit_code(1)
            .assert_error_output_contains("is not a valid form name");
    }

    assert!(!project.path.join("src").exists());

    project.write(
        "stubs/form.stub",
        "use tranquil_tools_form_builder::{\n    Email,\n    forms::{Select as Choice},\n};\n\nstruct {{ class }};\n",
    );

    for name in ["Email", "Choice", "Select"] {
        project
            .app()
            .command(&format!("make:form {name}"))
            .await
            .assert_exit_code(1);
    }

    project
        .app()
        .command("make:form Text")
        .await
        .assert_successful();
}

#[laravel::test]
async fn it_refuses_a_name_a_stub_uses_behind_comments_attributes_or_visibility() {
    let project = Project::new("stub-identifiers");

    project.write(
        "stubs/form.stub",
        "// Generated form\n#[allow(unused_imports)]\nuse\ttranquil_tools_form_builder::Email;\n\npub(crate) use\ntranquil_tools_form_builder::Select;\n\nmod helpers {}\nuse tranquil_tools_form_builder::Toggle;\n\npub struct {{ class }}(Option<String>);\n",
    );

    for name in ["Email", "Select", "Toggle", "Option", "String", "Generated"] {
        project
            .app()
            .command(&format!("make:form {name}"))
            .await
            .assert_exit_code(1)
            .assert_error_output_contains("is not a valid form name");
    }

    project
        .app()
        .command("make:form ContactForm")
        .await
        .assert_successful();
}
