use serde_json::json;
use tranquil_tools_form_builder::{
    Error, FieldRule, FormConfig, FormSettings, Number, Password, Text, Toggle,
};

fn rules(form: &FormConfig) -> Vec<(String, Vec<String>)> {
    form.get_rules(&FormSettings::default())
        .unwrap()
        .into_iter()
        .map(|(name, rules)| {
            let rules = rules
                .iter()
                .filter_map(FieldRule::as_named)
                .map(str::to_owned)
                .collect();

            (name, rules)
        })
        .collect()
}

fn rule_list(entries: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    entries
        .iter()
        .map(|(name, rules)| {
            (
                (*name).to_owned(),
                rules.iter().map(|rule| (*rule).to_owned()).collect(),
            )
        })
        .collect()
}

#[test]
fn a_field_hidden_by_its_condition_or_its_chain_is_excluded_first() {
    let form = FormConfig::make([
        Text::make("country").rules(["string", "required"]),
        Text::make("region")
            .when("country", "nl")
            .rules(["string", "required"]),
        Text::make("city").when("region", json!(["north", "Paris, France"])),
        Text::make("raw")
            .condition("form.country === 'nl'")
            .required(true),
    ]);

    assert_eq!(
        rules(&form),
        rule_list(&[
            ("country", &["required", "string"]),
            (
                "region",
                &["exclude_unless:country,nl", "required", "string"]
            ),
            (
                "city",
                &[
                    "exclude_unless:region,north,\"Paris, France\"",
                    "exclude_unless:country,nl",
                ],
            ),
            ("raw", &["required"]),
        ])
    );
}

#[test]
fn a_remove_flag_gets_its_own_rules_and_the_condition_of_its_field() {
    let form = FormConfig::new().field(Toggle::make("secure")).field(
        Password::make("password")
            .removable(true)
            .when("secure", true)
            .min_length(8),
    );

    assert_eq!(
        rules(&form),
        rule_list(&[
            ("secure", &[]),
            ("password", &["exclude_unless:secure,true,1", "min:8"]),
            (
                "remove_password",
                &["exclude_unless:secure,true,1", "nullable", "boolean"],
            ),
        ])
    );
}

#[test]
fn a_later_field_with_the_same_name_replaces_the_rules_in_place() {
    let form = FormConfig::make([
        Text::make("title").required(true),
        Text::make("body"),
        Text::make("title").max_length(5),
    ]);

    assert_eq!(
        rules(&form),
        rule_list(&[("title", &["max:5"]), ("body", &[])])
    );
}

#[test]
fn a_definition_problem_stops_the_rules() {
    let form = FormConfig::make([Text::make("title").when("", "x")]);

    assert!(matches!(
        form.get_rules(&FormSettings::default()),
        Err(Error::Definition(_))
    ));
}

#[test]
fn labels_become_attributes_only_when_turned_on() {
    let form = || {
        FormConfig::make([
            Text::make("name").label("Full name"),
            Text::make("nickname").label(""),
            Text::make("email"),
        ])
    };
    let settings = FormSettings::default();

    assert!(form().get_attributes(&settings).is_empty());
    assert_eq!(
        form().labels_as_attributes(true).get_attributes(&settings),
        [("name".to_owned(), "Full name".to_owned())]
    );
}

#[test]
fn a_bounded_number_gets_the_numeric_rules_once() {
    let form = FormConfig::make([
        Number::make("age").min_value(0).max_value(150),
        Number::make("count").rules(["numeric"]).unsigned(),
    ]);

    assert_eq!(
        rules(&form),
        rule_list(&[
            ("age", &["nullable", "numeric", "min:0", "max:150"]),
            ("count", &["nullable", "numeric", "min:0"]),
        ])
    );
}
