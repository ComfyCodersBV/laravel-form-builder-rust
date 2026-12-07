use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{
    Date, DateBounds, DateTime, DisabledDate, Error, FormBuilderServiceProvider, FormConfig,
    FormSettings, MarkedDate, Repeater, Time,
};

fn input(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(input) => input,
        other => panic!("the input must be an object, not {other}"),
    }
}

async fn validate_with(
    form: &FormConfig,
    value: Value,
    settings: &FormSettings,
) -> Result<Value, Value> {
    match form.validate_input(&input(value), settings).await {
        Ok(validated) => Ok(Value::Object(validated)),
        Err(ValidationError::Invalid(errors)) => Err(json!(errors.errors())),
        Err(ValidationError::Failed(error)) => panic!("validation failed: {error}"),
    }
}

async fn validate(form: &FormConfig, value: Value) -> Result<Value, Value> {
    validate_with(form, value, &FormSettings::default()).await
}

async fn passes(form: &FormConfig, name: &str, value: Value) -> bool {
    validate(form, json!({ name: value })).await.is_ok()
}

#[laravel::test]
async fn a_disabled_weekday_or_date_is_rejected() {
    let form = FormConfig::make([Date::make("on").disabled_weekdays([0, 6]).disabled_dates([
        DisabledDate::from("2026-10-14"),
        DisabledDate::between("2026-12-21", "2027-01-03"),
        DisabledDate::starting("2027-06-01"),
    ])]);

    for (value, expected) in [
        (json!("2026-10-12"), true),
        (json!("2026-10-17"), false),
        (json!("2026-10-18"), false),
        (json!("2026-10-14"), false),
        (json!("2026-12-30"), false),
        (json!("2027-01-04"), true),
        (json!("2027-06-02"), false),
        (json!("2026-10-17 10:00"), false),
        (json!("2026-10-13T23:30:00+02:00"), true),
        (json!({ "start": "2026-10-12", "end": "2026-10-17" }), false),
        (json!({ "start": "2026-10-12", "end": "2026-10-13" }), true),
        (Value::Null, true),
    ] {
        assert_eq!(
            passes(&form, "on", value.clone()).await,
            expected,
            "{value}"
        );
    }
}

#[laravel::test]
async fn a_disabled_date_says_why_it_is_rejected() {
    let form = FormConfig::make([Date::make("arrival_on")
        .label("Arrival")
        .disabled_weekdays([0])]);

    assert_eq!(
        validate(&form, json!({ "arrival_on": "2026-10-18" })).await,
        Err(json!({ "arrival_on": ["The arrival on cannot be on that date."] }))
    );
}

#[laravel::test]
async fn min_and_max_dates_are_left_to_the_browser_unless_asked() {
    let field = Date::make("on")
        .min_date("2026-10-01")
        .max_date("2026-10-31");
    let settings = FormBuilderServiceProvider::new().validate_date_bounds(true);

    assert!(field.bounds_rule(&FormSettings::default()).is_none());
    assert!(field.bounds_rule(settings.settings()).is_some());
    assert!(
        Date::make("on")
            .min_date("2026-10-01")
            .validate_bounds(false)
            .bounds_rule(settings.settings())
            .is_none()
    );
    assert!(
        Date::make("on")
            .min_date("today")
            .bounds_rule(settings.settings())
            .is_none()
    );
    assert!(passes(&FormConfig::make([field]), "on", json!("2026-11-05")).await);
}

#[laravel::test]
async fn min_and_max_dates_are_validated_on_the_server_when_asked() {
    let form = FormConfig::make([Date::make("on")
        .min_date("2026-10-01")
        .max_date("2026-10-31")
        .validate_bounds(true)]);

    for (value, expected) in [
        (json!("2026-10-01"), true),
        (json!("2026-10-31"), true),
        (json!("2026-09-30"), false),
        (json!("2026-11-01"), false),
        (json!("2026-10-31 23:59"), true),
        (json!("2026-10-31T23:30:00-05:00"), true),
        (json!({ "start": "2026-10-02", "end": "2026-10-30" }), true),
        (json!({ "start": "2026-10-02", "end": "2026-11-02" }), false),
        (json!({ "start": "2026-09-01", "end": null }), false),
        (Value::Null, true),
    ] {
        assert_eq!(
            passes(&form, "on", value.clone()).await,
            expected,
            "{value}"
        );
    }

    assert_eq!(
        validate(&form, json!({ "on": "2026-11-01" })).await,
        Err(json!({ "on": ["The on must be on or before 2026-10-31."] }))
    );
}

#[laravel::test]
async fn a_bound_with_a_time_compares_the_moment_in_the_field_timezone() {
    let provider = FormBuilderServiceProvider::new().timezone("UTC");
    let form = FormConfig::make([DateTime::make("starts_at")
        .timezone("Europe/Amsterdam")
        .min_date("2026-10-12 09:00")
        .validate_bounds(true)]);

    for (value, expected) in [
        ("2026-10-12 09:00", true),
        ("2026-10-12 08:59", false),
        ("2026-10-12T09:00:00+02:00", true),
        ("2026-10-12T08:50:00+02:00", false),
        ("2026-10-12T09:00:00+01:00", true),
        ("2026-10-12T06:50:00Z", false),
    ] {
        let result = validate_with(&form, json!({ "starts_at": value }), provider.settings()).await;

        assert_eq!(result.is_ok(), expected, "{value}");
    }
}

#[laravel::test]
async fn a_value_that_is_no_readable_date_fails_the_bounds() {
    let form = FormConfig::make([Date::make("on")
        .min_date("2026-10-01")
        .max_date("2026-10-31")
        .validate_bounds(true)]);

    for (value, expected) in [
        (json!("foo"), false),
        (json!("tomorrow"), false),
        (json!("2026-10-12 next week"), false),
        (json!("2026-02-30"), false),
        (json!("2026-10-12 25:00"), false),
        (json!(20261012), false),
        (json!([["2026-10-12"]]), false),
        (json!({ "start": "2026-10-02", "end": "later" }), false),
        (json!("2026-10-12\n"), false),
        (json!(""), true),
        (json!({ "start": "2026-10-02", "end": null }), true),
        (json!("2026-10-12T23:30:00-05:00"), true),
    ] {
        assert_eq!(
            passes(&form, "on", value.clone()).await,
            expected,
            "{value}"
        );
    }
}

#[laravel::test]
async fn a_bound_with_a_readable_date_prefix_is_still_enforced() {
    for (bound, value, expected) in [
        ("2026-10-12 9:00", "2026-10-11 23:00", false),
        ("2026-10-12 9:00", "2026-10-12 08:00", true),
        ("2026-10-12 09:00:00.1234567", "2026-10-12 08:59", false),
        ("2026-10-12 09:00:00.1234567", "2026-10-12 09:01", true),
        ("2026-10-12 next week", "2026-10-11 12:00", false),
    ] {
        let form = FormConfig::make([DateTime::make("starts_at")
            .min_date(bound)
            .validate_bounds(true)]);

        assert_eq!(
            passes(&form, "starts_at", json!(value)).await,
            expected,
            "{bound} {value}"
        );
    }
}

#[laravel::test]
async fn a_value_that_is_no_readable_moment_fails_a_bound_with_a_time() {
    let form = FormConfig::make([DateTime::make("starts_at")
        .min_date("2026-10-12 09:00")
        .validate_bounds(true)]);

    for (value, expected) in [
        ("tomorrow", false),
        ("2026-10-12 +1 day", false),
        ("2026-10-12T09:30", true),
        ("2026-10-12T09:30:00Z", true),
    ] {
        assert_eq!(
            passes(&form, "starts_at", json!(value)).await,
            expected,
            "{value}"
        );
    }
}

#[laravel::test]
async fn a_value_that_is_no_readable_date_says_it_is_no_valid_date() {
    let form = FormConfig::make([Date::make("arrival_on")
        .min_date("2026-10-01")
        .validate_bounds(true)]);

    assert_eq!(
        validate(&form, json!({ "arrival_on": "tomorrow" })).await,
        Err(json!({ "arrival_on": ["The arrival on field must be a valid date."] }))
    );
}

#[laravel::test]
async fn a_bound_without_a_time_compares_calendar_dates() {
    let form = FormConfig::make([DateTime::make("starts_at")
        .min_date("2026-10-12")
        .validate_bounds(true)]);

    assert!(passes(&form, "starts_at", json!("2026-10-12T00:15:00+02:00")).await);
    assert!(!passes(&form, "starts_at", json!("2026-10-11T23:45:00+02:00")).await);
}

#[laravel::test]
async fn a_date_time_with_a_timezone_returns_its_values_in_the_application_timezone() {
    let provider = FormBuilderServiceProvider::new().timezone("Europe/Amsterdam");
    let form = FormConfig::new()
        .field(DateTime::make("starts_at").timezone("Europe/Amsterdam"))
        .field(DateTime::make("untouched_at"))
        .field(Date::make("birthday").timezone("Europe/Amsterdam"));

    assert_eq!(
        validate_with(
            &form,
            json!({
                "starts_at": { "start": "2026-01-05T08:00:00Z", "end": null, "other": "not a date" },
                "untouched_at": "2026-10-11T14:30:00+02:00",
                "birthday": "2026-10-11",
            }),
            provider.settings(),
        )
        .await,
        Ok(json!({
            "starts_at": { "start": "2026-01-05 09:00:00", "end": null, "other": "not a date" },
            "untouched_at": "2026-10-11T14:30:00+02:00",
            "birthday": "2026-10-11",
        }))
    );
}

#[laravel::test]
async fn the_configured_timezone_applies_unless_the_field_turns_it_off() {
    let provider = FormBuilderServiceProvider::new()
        .timezone("Europe/Amsterdam")
        .date_timezone(Date::BROWSER_TIMEZONE);
    let form = FormConfig::make([
        DateTime::make("starts_at"),
        DateTime::make("ends_at").timezone(""),
    ]);

    assert_eq!(
        validate_with(
            &form,
            json!({ "starts_at": "2026-10-11T12:30:00Z", "ends_at": "2026-10-11T12:30:00Z" }),
            provider.settings(),
        )
        .await,
        Ok(json!({ "starts_at": "2026-10-11 14:30:00", "ends_at": "2026-10-11T12:30:00Z" }))
    );
}

#[test]
fn the_fields_a_min_and_max_date_follow_are_sent() {
    let props = FormConfig::make([DateTime::make("ends_at")
        .min_date("2026-01-01")
        .min_date_from("starts_at")
        .max_date_from("deadline_at")])
    .props(&FormSettings::default(), "")
    .unwrap();
    let field = &props["fields"][0];

    assert_eq!(field["minDate"], json!("2026-01-01"));
    assert_eq!(field["minDateFrom"], json!("starts_at"));
    assert_eq!(field["maxDateFrom"], json!("deadline_at"));
}

#[test]
fn a_min_or_max_date_from_a_field_without_a_name_is_a_definition_error() {
    for field in [
        Date::make("ends_on").min_date_from(" "),
        Date::make("ends_on").max_date_from(""),
    ] {
        let result = FormConfig::make([field]).props(&FormSettings::default(), "");

        assert!(matches!(result, Err(Error::Definition(_))));
    }
}

#[laravel::test]
async fn a_min_date_from_another_field_is_left_to_the_browser_unless_asked() {
    let form = FormConfig::make([
        Date::make("starts_on"),
        Date::make("ends_on").min_date_from("starts_on"),
    ]);

    assert!(
        validate(
            &form,
            json!({ "starts_on": "2026-12-19", "ends_on": "2026-12-01" })
        )
        .await
        .is_ok()
    );
}

#[laravel::test]
async fn a_min_date_from_another_field_is_validated_on_its_calendar_date() {
    let form = FormConfig::make([
        DateTime::make("starts_at"),
        DateTime::make("ends_at")
            .min_date_from("starts_at")
            .validate_bounds(true),
    ]);

    for (starts_at, ends_at, expected) in [
        (json!("2026-12-19 19:00"), "2026-12-20 01:00", true),
        (json!("2026-12-19 19:00"), "2026-12-19 08:00", true),
        (json!("2026-12-19 19:00"), "2026-12-18 23:00", false),
        (
            json!("2026-12-19T19:00:00+01:00"),
            "2026-12-18T23:00:00+01:00",
            false,
        ),
        (Value::Null, "2026-01-01 10:00", true),
        (json!("tomorrow"), "2026-01-01 10:00", true),
    ] {
        let input = json!({ "starts_at": starts_at, "ends_at": ends_at });

        assert_eq!(
            validate(&form, input).await.is_ok(),
            expected,
            "{starts_at} {ends_at}"
        );
    }
}

#[laravel::test]
async fn the_stricter_of_a_fixed_bound_and_a_bound_from_another_field_wins() {
    let form = FormConfig::make([
        Date::make("starts_on"),
        Date::make("deadline_on"),
        Date::make("ends_on")
            .min_date("2026-12-10")
            .min_date_from("starts_on")
            .max_date("2026-12-31")
            .max_date_from("deadline_on")
            .validate_bounds(true),
    ]);

    for (starts_on, ends_on, expected) in [
        ("2026-12-01", "2026-12-09", false),
        ("2026-12-19", "2026-12-18", false),
        ("2026-12-19", "2026-12-19", true),
        ("2026-12-19", "2026-12-27", false),
        ("2026-12-19", "2026-12-24", true),
    ] {
        let input =
            json!({ "starts_on": starts_on, "deadline_on": "2026-12-24", "ends_on": ends_on });

        assert_eq!(
            validate(&form, input).await.is_ok(),
            expected,
            "{starts_on} {ends_on}"
        );
    }

    assert_eq!(
        validate(&form, json!({ "starts_on": "2026-12-19", "deadline_on": "2026-12-24", "ends_on": "2026-12-18" })).await,
        Err(json!({ "ends_on": ["The ends on must be on or after 2026-12-19."] }))
    );
}

#[laravel::test]
async fn a_bound_from_another_field_reads_the_same_repeater_row() {
    let form = FormConfig::make([Repeater::make("slots")
        .field(Date::make("starts_on"))
        .field(
            Date::make("ends_on")
                .min_date_from("starts_on")
                .validate_bounds(true),
        )]);

    let result = validate(
        &form,
        json!({ "slots": [
            { "starts_on": "2026-12-01", "ends_on": "2026-12-02" },
            { "starts_on": "2026-12-19", "ends_on": "2026-12-18" },
        ] }),
    )
    .await;

    assert_eq!(
        result
            .unwrap_err()
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        vec!["slots.1.ends_on"]
    );
}

#[test]
fn a_date_that_cannot_be_read_is_a_definition_error() {
    for field in [
        Date::make("on").disabled_dates(["next friday"]),
        Date::make("on").disabled_dates([DisabledDate::Range {
            from: None,
            to: None,
        }]),
        Date::make("on").marked_dates(["soon"]),
        Date::make("on").marked_dates([MarkedDate::between("2026-07-20", "later")]),
    ] {
        let result = FormConfig::make([field]).props(&FormSettings::default(), "");

        assert!(matches!(result, Err(Error::Definition(_))));
    }
}

#[test]
fn a_marked_date_that_is_not_a_real_day_is_a_definition_error() {
    for field in [
        Date::make("on").marked_dates(["2026-02-30"]),
        Date::make("on").marked_dates(["2026-02-30 10:00"]),
        Date::make("on").marked_dates(["2026-13-01"]),
        Date::make("on").marked_dates([MarkedDate::between("2026-02-01", "2026-02-30")]),
    ] {
        let result = FormConfig::make([field]).props(&FormSettings::default(), "");

        assert!(matches!(result, Err(Error::Definition(_))));
    }
}

#[laravel::test]
async fn a_time_must_be_written_as_hours_and_minutes() {
    let form = FormConfig::make([Time::make("at")]);

    for (value, expected) in [
        (json!("09:15"), true),
        (json!("23:59"), true),
        (Value::Null, true),
        (json!("9:15"), false),
        (json!("24:00"), false),
        (json!("12:60"), false),
        (json!("12:00:00"), false),
        (json!("abc"), false),
    ] {
        assert_eq!(
            passes(&form, "at", value.clone()).await,
            expected,
            "{value}"
        );
    }

    let required = FormConfig::make([Time::make("at").required(true)]);

    assert!(!passes(&required, "at", Value::Null).await);
}

#[laravel::test]
async fn a_time_stays_between_its_min_and_max() {
    let form = FormConfig::make([Time::make("at").min("08:00").max("18:00")]);

    for (value, expected) in [
        ("08:00", true),
        ("18:00", true),
        ("07:45", false),
        ("18:15", false),
    ] {
        assert_eq!(passes(&form, "at", json!(value)).await, expected, "{value}");
    }

    assert_eq!(
        validate(&form, json!({ "at": "07:45" })).await,
        Err(json!({ "at": ["The at field must be a date after or equal to 08:00."] }))
    );
}

#[test]
fn a_repeated_min_or_max_replaces_the_bound_of_a_time() {
    let rules = |form: FormConfig| -> Vec<String> {
        form.get_rules(&FormSettings::default())
            .unwrap()
            .into_iter()
            .flat_map(|(_, rules)| rules)
            .filter_map(|rule| rule.as_named().map(str::to_owned))
            .collect()
    };

    assert_eq!(
        rules(FormConfig::make([Time::make("at")
            .min("09:00")
            .max("17:00")
            .min("08:00")
            .max("18:00")])),
        [
            "nullable",
            "date_format:H:i",
            "after_or_equal:08:00",
            "before_or_equal:18:00",
        ]
    );
    assert_eq!(
        rules(FormConfig::make([Time::make("at")
            .min("08:00")
            .min("08:00")])),
        ["nullable", "date_format:H:i", "after_or_equal:08:00"]
    );
}

#[laravel::test]
async fn a_time_with_a_replaced_bound_validates_against_the_last_one() {
    let form = FormConfig::make([Time::make("at")
        .min("09:00")
        .max("17:00")
        .min("08:00")
        .max("18:00")]);

    assert!(passes(&form, "at", json!("08:30")).await);
    assert!(passes(&form, "at", json!("17:30")).await);
}

#[laravel::test]
async fn a_time_compares_with_another_time_field_through_its_format() {
    let form = FormConfig::make([
        Time::make("opens_at"),
        Time::make("closes_at").rules(["after:opens_at"]),
    ]);

    assert!(
        validate(&form, json!({ "opens_at": "9:15", "closes_at": "10:00" }))
            .await
            .is_err_and(|errors| errors.get("closes_at").is_none())
    );
    assert_eq!(
        validate(&form, json!({ "opens_at": "10:00", "closes_at": "09:30" })).await,
        Err(json!({ "closes_at": ["The closes at field must be a date after opens at."] }))
    );
    assert!(passes(&form, "closes_at", json!("09:30")).await);
}

#[laravel::test]
async fn an_unknown_date_format_character_is_a_definition_error() {
    let form = FormConfig::make([Time::make("at").rules(["date_format:D"])]);
    let result = form
        .validate_input(&input(json!({ "at": "Mon" })), &FormSettings::default())
        .await;

    assert!(matches!(result, Err(ValidationError::Failed(_))));
}

#[laravel::test]
async fn an_unknown_timezone_is_a_definition_error() {
    let form = FormConfig::make([DateTime::make("starts_at")]);

    for provider in [
        FormBuilderServiceProvider::new().timezone("Mars/Olympus"),
        FormBuilderServiceProvider::new().date_timezone("europe/nowhere"),
    ] {
        assert!(matches!(
            form.props(provider.settings(), ""),
            Err(Error::Definition(_))
        ));
        assert!(matches!(
            form.validate_input(&Map::new(), provider.settings()).await,
            Err(ValidationError::Failed(_))
        ));
    }

    let unknown = FormConfig::make([DateTime::make("starts_at").timezone("Mars/Olympus")]);

    assert!(matches!(
        unknown.props(&FormSettings::default(), ""),
        Err(Error::Definition(_))
    ));
    assert!(
        FormConfig::make([DateTime::make("starts_at").timezone(Date::BROWSER_TIMEZONE)])
            .props(&FormSettings::default(), "")
            .is_ok()
    );
}

#[laravel::test]
async fn a_form_without_date_fields_ignores_the_timezone_settings() {
    let provider = FormBuilderServiceProvider::new()
        .timezone("Mars/Olympus")
        .date_timezone("europe/nowhere");
    let form = FormConfig::make([tranquil_tools_form_builder::Text::make("title")]);

    assert!(form.props(provider.settings(), "").is_ok());
    assert_eq!(
        validate_with(&form, json!({ "title": "Hello" }), provider.settings()).await,
        Ok(json!({ "title": "Hello" }))
    );
}

#[laravel::test]
async fn a_bounds_rule_in_the_browser_timezone_reads_dates_in_the_application_timezone() {
    let provider = FormBuilderServiceProvider::new().timezone("Europe/Amsterdam");
    let bounds = DateBounds::new(Some("2026-10-12 09:00"), None, true);
    let form = FormConfig::make([DateTime::make("starts_at").rules([
        bounds.clone().timezone(Date::BROWSER_TIMEZONE),
        bounds.timezone(""),
    ])]);

    assert!(
        validate_with(
            &form,
            json!({ "starts_at": "2026-10-12T07:30:00Z" }),
            provider.settings()
        )
        .await
        .is_ok()
    );
    assert!(
        validate_with(
            &form,
            json!({ "starts_at": "2026-10-12T06:30:00Z" }),
            provider.settings()
        )
        .await
        .is_err()
    );
}
