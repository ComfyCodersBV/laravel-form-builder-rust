use serde_json::json;
use tranquil_tools_form_builder::{Error, FormConfig, FormDefinition, FormSettings, Text};

struct ProfileForm;

impl FormDefinition for ProfileForm {
    fn form(&self) -> FormConfig {
        FormConfig::make([Text::make("name")])
    }
}

fn problem(form: FormConfig) -> String {
    match form.props(&FormSettings::default(), "") {
        Err(Error::Definition(problem)) => problem,
        Ok(props) => panic!("the form rendered: {props}"),
    }
}

#[test]
fn a_definition_takes_its_id_from_its_type_name() {
    assert_eq!(ProfileForm::id(), "profile_form");
}

#[test]
fn a_get_form_fills_its_fields_from_the_query_unless_told_not_to() {
    let form = || {
        FormConfig::make([Text::make("title"), Text::make("tags")])
            .fill(json!({ "title": "Saved", "other": 1 }))
    };
    let query = "title=Asked&tags[]=a&tags[]=b&unknown=x";

    let get = form()
        .method("get")
        .props(&FormSettings::default(), query)
        .unwrap();
    let post = form().props(&FormSettings::default(), query).unwrap();
    let opted_in = form()
        .fill_from_query(true)
        .props(&FormSettings::default(), query)
        .unwrap();
    let opted_out = form()
        .method("GET")
        .fill_from_query(false)
        .props(&FormSettings::default(), query)
        .unwrap();

    let filled = json!({ "title": "Asked", "other": 1, "tags": ["a", "b"] });
    let saved = json!({ "title": "Saved", "other": 1 });

    assert_eq!(get["defaults"], filled);
    assert_eq!(opted_in["defaults"], filled);
    assert_eq!(post["defaults"], saved);
    assert_eq!(opted_out["defaults"], saved);
}

#[test]
fn a_reserved_field_name_is_a_definition_error() {
    assert!(problem(FormConfig::make([Text::make("errors")])).contains("\"errors\""));
}

#[test]
fn invalid_field_options_are_definition_errors() {
    assert!(
        problem(FormConfig::make([Text::make("width").column_width("wide")]))
            .contains("not a CSS length")
    );
    assert!(
        problem(FormConfig::make([
            Text::make("name").attributes([("@click", "preview()")])
        ]))
        .contains("Vue directive")
    );
    assert!(problem(FormConfig::new().fill(["a", "b"])).contains("must serialize to a map"));
}
