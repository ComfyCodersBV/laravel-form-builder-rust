use laravel::time::civil::date;
use serde_json::{Value, json};
use tranquil_tools_form_builder::{
    Checkbox, Color, Date, DateTime, DisabledDate, Email, FormConfig, Hidden, MarkedDate, Number,
    Password, Text, Textarea, Time, Toggle,
};

pub fn scenario(name: &str) -> Option<FormConfig> {
    Some(match name {
        "everything" => everything(),
        "bare" => FormConfig::make([Text::make("title")]),
        "conditions" => conditions(),
        "dates" => dates(),
        "times" => times(),
        "get_query" => query_form("get", None),
        "get_query_opted_out" => query_form("GET", Some(false)),
        "post_query_ignored" => query_form("POST", None),
        "post_query_opted_in" => query_form("POST", Some(true)),
        _ => return None,
    })
}

pub fn checkout() -> FormConfig {
    FormConfig::new()
        .field(Text::make("action").rules(["required", "in:rebook,return,split"]))
        .field(
            Text::make("destination")
                .when("action", json!(["rebook", "split"]))
                .rules(["required", "string"]),
        )
        .field(
            Text::make("district")
                .when("destination", "Paris, France")
                .required(true),
        )
        .field(Checkbox::make("express").label("Express"))
        .field(
            Text::make("courier")
                .label("Courier")
                .when("express", true)
                .required(true),
        )
        .field(
            Number::make("quantity")
                .label("Quantity")
                .rules(["required", "integer"])
                .min_value(1)
                .max_value(10),
        )
        .field(
            Number::make("weight")
                .rules(["nullable", "numeric"])
                .max_value(99.5),
        )
        .field(
            Text::make("code")
                .uppercase(true)
                .rules(["alpha_num"])
                .max_length(4),
        )
        .field(
            Email::make("contact.email")
                .label("Contact email")
                .rules(["nullable", "email"]),
        )
        .field(
            Password::make("secret")
                .rules(["nullable"])
                .min_length(8)
                .removable(true),
        )
        .field(Toggle::make("agree").rules(["accepted"]))
        .labels_as_attributes(true)
        .error_bag("checkout")
}

pub fn everything() -> FormConfig {
    FormConfig::new()
        .field(
            Text::make("title")
                .label("Title")
                .placeholder("Your title")
                .help("Use <b>bold</b> & \"quotes\"")
                .default("Untitled")
                .class("col-a")
                .input_class("input-a")
                .column_span(2)
                .required(true)
                .rules(["string", "nullable"])
                .max_length(120)
                .min_length(3)
                .prepend("@")
                .append(".nl")
                .tooltip("Shown on the page")
                .autocomplete(true)
                .uppercase(true)
                .suggestions(["alpha", "beta", "alpha", "", "3"])
                .theme([("label", "font-bold")])
                .theme([("help", "italic"), ("label", "font-black")])
                .attributes([("data-test", json!("title")), ("spellcheck", json!(false))]),
        )
        .field(Text::make("kind").input_type("email").input_type("unknown"))
        .field(Text::make("secret_text").password())
        .field(Text::make("contact").email().wrapper_class("wrapper-b"))
        .field(
            Text::make("nickname")
                .help_text("a < b")
                .hide_label(true)
                .hide_label(false)
                .disabled(true)
                .readonly(true)
                .disabled(false)
                .readonly(false)
                .column_span_full()
                .column_width("8rem")
                .autocomplete("nickname")
                .tooltip(json!({ "text": "Tip", "icon": "info" }))
                .uppercase(true)
                .uppercase(false)
                .suggestions(Vec::<String>::new())
                .theme(Vec::<(String, String)>::new()),
        )
        .field(
            Text::make("handle")
                .hide_label(true)
                .mark_required(true)
                .help_text("plain")
                .help("<i>html</i>"),
        )
        .field(Text::make("user.name").label("User name"))
        .field(Textarea::make("bio").rows(0).help_html("<em>raw</em>"))
        .field(
            Email::make("email")
                .required(true)
                .max_length(255)
                .mark_required(false)
                .default(Value::Null),
        )
        .field(
            Password::make("password")
                .stored(true)
                .removable(true)
                .autocomplete(false)
                .min_length(8),
        )
        .field(Password::make("pin").remove_flag("clear_pin").stored(false))
        .field(
            Hidden::make("token")
                .default("abc")
                .attributes([("data-hidden", true)]),
        )
        .field(
            Number::make("age")
                .min_value(18)
                .max_value(120.5)
                .step(0.5)
                .stepper(true)
                .prepend("€")
                .mark_required(true)
                .default(30)
                .column_span(30),
        )
        .field(
            Number::make("stock")
                .unsigned()
                .step("any")
                .stepper(false)
                .attributes([("decrementLabel", "Less")])
                .column_span(0)
                .required(false),
        )
        .field(
            Checkbox::make("terms")
                .checkbox_label("I agree")
                .checked(true)
                .required(true)
                .value("yes")
                .false_value("no"),
        )
        .field(
            Checkbox::make("news")
                .checked(false)
                .value(1)
                .false_value(0),
        )
        .field(
            Toggle::make("active")
                .on(true)
                .value(true)
                .false_value(false),
        )
        .field(
            Toggle::make("paused")
                .on(false)
                .default(json!({ "a": [], "b": 1 })),
        )
        .field(Color::make("colour").default("#ff0000"))
        .id("everything")
        .action("/everything")
        .method("PUT")
        .class("space-y-6")
        .locale("nl")
        .reset_on_success(true)
        .submit_on_change(true)
        .validate_steps(true)
        .step_param("stap")
        .error_bag("profile")
        .columns(9)
        .fill(json!({
            "title": "Hello",
            "settings": {},
            "user": {
                "name": "Ada",
                "roles": ["admin"],
            },
        }))
}

pub fn conditions() -> FormConfig {
    FormConfig::make([
        Text::make("country"),
        Text::make("region").when("country", "nl"),
        Text::make("city").when("region", json!(["north", "south"])),
        Text::make("street").when("city", json!([true, null, 3, 1.5, "x", "1", false])),
        Text::make("first").when("second", true),
        Text::make("second").when("first", false),
        Text::make("raw").condition("form.country === \"nl\""),
        Text::make("swapped")
            .condition("form.a")
            .when("country", "be"),
        Text::make("replaced")
            .when("country", "be")
            .condition("form.x"),
        Text::make("dup").when("country", "nl"),
        Text::make("dup").when("country", "be"),
        Text::make("after_dup").when("dup", "yes"),
        Text::make("loop").when("loop", 1),
        Text::make("quoted").when("say \"hi\"/now", "é"),
    ])
    .columns(20)
}

fn query_form(method: &str, fill_from_query: Option<bool>) -> FormConfig {
    let form = FormConfig::new()
        .field(Text::make("title"))
        .field(Text::make("tags"))
        .field(Text::make("user.name"))
        .field(Text::make("user_name"))
        .field(Number::make("count"))
        .field(Text::make("missing"))
        .method(method)
        .classes(["a", "b"])
        .columns(0)
        .step_param("")
        .error_bag("")
        .fill(json!({
            "title": "Saved",
            "user": { "name": "Ada" },
        }));

    match fill_from_query {
        Some(fill) => form.fill_from_query(fill),
        None => form,
    }
}

pub fn dates() -> FormConfig {
    FormConfig::make([
        Date::make("published_on")
            .label("Published on")
            .required(true)
            .min_date("2026-10-01")
            .max_date("2026-10-31")
            .validate_bounds(true)
            .disabled_weekdays([6, 0, 0, 9, -1])
            .disabled_dates([
                DisabledDate::from("2026-10-14"),
                DisabledDate::from(date(2026, 12, 31)),
                DisabledDate::between("2026-10-20", "2026-10-22"),
            ])
            .disabled_dates([
                DisabledDate::starting("2027-06-01"),
                DisabledDate::until("2020-01-01 10:00"),
            ])
            .week_starts_on(5)
            .week_numbers(true)
            .format("d-m-Y")
            .locale("nl"),
        Date::make("period")
            .range(true)
            .touch_picker(true)
            .disabled_weekdays([0])
            .marked_dates([
                MarkedDate::from("2026-12-25 10:00"),
                MarkedDate::from(date(2026, 12, 31)),
                MarkedDate::between("2026-07-20", "2026-08-02")
                    .variant("muted")
                    .label("Requested"),
                MarkedDate::from("2027-01-04").label(""),
            ])
            .marked_dates_url("/leave/marked"),
    ])
    .field(
        DateTime::make("starts_at")
            .timezone("Europe/Amsterdam")
            .min_date("2026-10-12 09:00")
            .validate_bounds(true)
            .touch_picker(true)
            .rules(["required"])
            .minute_step(90)
            .hours(20, 30)
            .week_starts_on(1),
    )
    .field(
        Date::make("ends_on")
            .enable_time(true)
            .enable_time(false)
            .range(true)
            .range(false)
            .touch_picker(true)
            .touch_picker(false)
            .marked_dates_url("/x")
            .marked_dates_url("")
            .week_numbers(true)
            .week_numbers(false)
            .min_date("today")
            .validate_bounds(true)
            .minute_step(0)
            .hours(-5, 3)
            .clearable(true),
    )
    .field(DateTime::make("meeting_at").label("Meeting"))
    .field(Date::make("plain_on").max_date("2026-10-31"))
    .field(
        DateTime::make("dst_at")
            .timezone("Europe/Amsterdam")
            .min_date("2026-10-25 02:30")
            .validate_bounds(true),
    )
    .field(DateTime::make("dst_gap_at").timezone("Europe/Amsterdam"))
}

pub fn times() -> FormConfig {
    FormConfig::make([
        Time::make("at"),
        Time::make("opens_at")
            .label("Opens at")
            .step(30)
            .min("08:00")
            .max("18:00"),
        Time::make("closes_at")
            .required(true)
            .step(0)
            .clearable(true),
        Time::make("lunch_at")
            .rules(["nullable"])
            .step(1000)
            .clearable(false),
        Time::make("after_open").rules(["after:opens_at"]),
        Time::make("late_at").max("24:00"),
    ])
}
