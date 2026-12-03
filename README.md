# tranquil-tools-form-builder

A [Laravel Rust](https://laravel.com/rust/docs) port of [`tranquil-tools/laravel-form-builder`](https://gitlab.comfycoders.nl/tranquil-tools/laravel-form-builder). Define a form in Rust: its fields, their options and the form options. The crate turns it into the same Inertia props as the PHP package, so the unchanged Vue renderer [`laravel-vue-form-builder`](https://gitlab.comfycoders.nl/tranquil-tools/laravel-vue-form-builder) displays it.

## Installation

```shell
cargo add tranquil-tools-form-builder
```

Your application enables the database driver of `laravel-rust`, so no feature is needed there. Only to build the crate on its own, add one: `cargo add tranquil-tools-form-builder --features sqlite`, or `mysql` or `postgres`.

The crate supports `laravel-rust` 0.1.4 and later 0.1 releases.

Register the provider. Its options replace the `form-builder` config of the PHP package:

```rust
use tranquil_tools_form_builder::FormBuilderServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(
        FormBuilderServiceProvider::new()
            .theme("label", "text-sm font-medium")
            .required_indicator(true)
            .locale("nl"),
    );
});
```

- `theme(key, classes)` sets a key of `form-builder.theme`. An empty text leaves the key out, so the renderer keeps its own default. The keys are sent in the order you set them.
- `required_indicator(bool)` is `form-builder.required_indicator`, `true` by default.
- `locale` is the application locale, `en` by default. A form sends it as `locale` unless it sets its own, and the number field translates its step labels to it.

A form rendered without the provider uses these defaults.

## Usage

```rust
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;
use tranquil_tools_form_builder::{Email, FormConfig, FormDefinition, Number, Text, Toggle};

pub struct ProfileForm;

impl FormDefinition for ProfileForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(Text::make("name").label("Name").required(true).max_length(100))
            .field(Email::make("email").label("Email").required(true))
            .field(Number::make("age").label("Age").min_value(0).max_value(150))
            .field(Toggle::make("public").label("Public profile"))
            .field(Text::make("website").label("Website").when("public", true))
            .action("/profile")
            .method("PUT")
            .columns(2)
            .fill(json!({ "name": "Ada Lovelace" }))
    }
}

pub async fn profile(request: Request) -> laravel::Result<Page> {
    let form = ProfileForm.render(&request).await?;

    Ok(inertia::render("Profile", props! { form => form }))
}
```

```vue
<script setup lang="ts">
import { Form } from '@form-builder';
import type { FormSchema } from '@form-builder';

defineProps<{ form: FormSchema }>();
</script>

<template>
    <Form :schema="form" />
</template>
```

`FormConfig::render(&request)` works without a definition too. A `FormDefinition` gives the form an `id` from its type name, as PHP derives it from the class name: `ProfileForm` becomes `profile_form`. `FormConfig::props(&settings, query)` renders without a request, for tests.

### What is ported

The form options of `FormConfig`, with the props of `jsonSerialize()` in the same order:

- `id`, `action`, `method`, `class` or `classes`, `locale`, `reset_on_success`, `submit_on_change`, `validate_steps`, `step_param`, `error_bag` and `columns`, which is limited to 1 to 6 or a 12 column grid as in PHP.
- `fill` with any value that serializes to a map. A field with a dotted name, such as `user.name`, gets its value from the nested data.
- `labels_as_attributes`, which PHP does not send in the props. It is kept for validation.
- `fill_from_query`: a `GET` form fills its fields from the query string, other methods when they opt in.
- The theme of the provider and schema version `1.20`.

The fields `Text`, `Textarea`, `Email`, `Password`, `Hidden`, `Number`, `Checkbox`, `Toggle` and `Color`, with every option `BaseField` sends:

- `label`, `hide_label`, `placeholder`, `help`, `help_html`, `help_text`, `default`, `disabled`, `readonly`, `required`, `rules`, `mark_required`, `class`, `wrapper_class`, `input_class`, `column_span`, `column_span_full`, `column_width`, `theme` and `attributes`.
- `when(field, values)` and `condition(expression)`, PHP's two forms of `if()`. A field also hides when the field it depends on is hidden, as PHP's condition chain does.
- Text, email and password fields: `max_length`, `min_length`, `uppercase` and `suggestions`, and `input_type`, `email` and `password` on a text field. Text, email, password and number fields: `prepend`, `append`, `tooltip` and `autocomplete`.
- Password fields: `stored`, `removable` and `remove_flag`.
- Number fields: `min_value`, `max_value`, `unsigned`, `step`, `stepper` and the translated step labels.
- Checkbox and toggle fields: `value` and `false_value`. Checkbox fields: `checkbox_label` and `checked`. Toggle fields: `on`.

Reserved field names, reserved remove flags, Vue directives as attributes and column widths that are not a CSS length are errors, as in PHP.

### Not ported yet

- Validation: `getRules`, `validate`, `getAttributes`, the use of `labelsAsAttributes`, `normalizeValues` and the server side of `uppercase`. The fields keep their rules, so validation can build on them.
- `charset` on text fields, because it needs a rule object.
- Sections, steps, buttons, the select, radio, date, file, money, tags, repeater, translatable, key value, wysiwyg, display and recaptcha fields.
- The `make:form` commands and the legacy `vue-form-builder` config.

## API differences from PHP

- **Named arguments and defaults become builders:** boolean options take their value, such as `required(true)` and `disabled(true)`.
- **Fields are typed:** `Text::make("title")` is a `Field<kind::Text>`, so options that do not belong to a field type do not compile. A field always has a name.
- **`if()` is split:** `when(field, value)` takes a value or a list of values, `condition(expression)` takes a JavaScript expression. A list or map inside the values is an error.
- **Help text is split:** `help` escapes its text, `help_html` sends HTML as it is, as PHP does for an `HtmlString`, and `help_text` is `helpText`.
- **Other renames:** `type()` is `input_type`, `removable(true, 'flag')` is `remove_flag("flag")`, `class(array)` on a form is `classes`.
- **Rules are texts:** `rules(["required", "max:5"])` takes a list. PHP splits a single `'required|max:5'` text on `|`, Rust does not. Rule objects come with validation.
- **Data is serialized:** `fill` takes any `Serialize` value that serializes to a map, instead of an array or a model. An empty map is sent as `[]`, as PHP sends an empty array.
- **Numbers are typed:** `min_value` and `max_value` take an integer or a float. A float in a rule, such as `min:1.5`, is written with 14 significant digits as PHP does, but without PHP's exponent notation for very large or small numbers.
- **The definition replaces the form class:** a `FormDefinition` with a `form(&self)` method replaces `AbstractForm` with `fields()` and `configure()`. Pass what PHP's `make(...$arguments)` gets as fields of the definition.
- **Definition errors come from `render`:** PHP throws an `InvalidArgumentException` while the form is defined or serialized. Rust returns `Error::Definition` from `render` and `props`.
- **The config is the provider:** see [Installation](#installation).
- **The query is read like PHP:** dots and spaces in a query name become `_`, `name[]` becomes a list and `name[key]` a map. At most 1000 variables are read, like PHP's `max_input_vars`.
- **Query values are not trimmed:** a Laravel app runs `TrimStrings` and `ConvertEmptyStringsToNull`, so PHP fills `?count=` as `null` and `?title=%20x` as `"x"`. Rust fills them as they are sent: `""` and `" x"`.
- **No reset to null:** PHP's `columns(null)` and `locale(null)` reset an option. Rust forms are built once, so leave the call out instead.
- **`FormField::to_schema` is one field on its own:** it renders a field without the condition chain of its form, as PHP's `toSchema()` before the form applies the chain. Render the form for the full props.

## Laravel Rust gaps

- **`database` alone does not compile:** `laravel-rust` with only the `database` feature fails to build until a driver feature is enabled. That is why this crate has the `sqlite`, `mysql` and `postgres` features.
- **No application locale or translator:** the provider sets the locale, and the crate bundles the English and Dutch field translations of the PHP package. Other locales fall back to English, as Laravel falls back to `en`.
- **No class names:** Rust has no reflection, so the form id comes from `std::any::type_name` of the definition.
- **No Vue option:** `laravel new --rust` scaffolds React only. The Vue setup in `demo/` is hand-made.

## Tests and parity

`tests/parity.rs` renders every scenario in `tests/fixtures/scenarios.json` through the Laravel Rust router. It compares the props with `tests/fixtures/php-props.json`, which `tranquil-tools/laravel-form-builder` 1.26.1 produced. The comparison includes object key order. There are no differences.

The scenarios cover a form with every form and field option, a bare form, conditions and their chains, the profile form of the demo, and the query fill of `GET` and `POST` forms with and without `fill_from_query`. The scenarios whose name starts with `themed_` run with a theme, without the required indicator and with the `nl` locale.

```shell
cargo test
```

Set `PHP_PROPS_FILE` to compare with a second PHP fixture as well, such as the one the pipeline just generated. The forms do not use the database yet. Set `TEST_DATABASE_URL` to run the tests with a MySQL, MariaDB or PostgreSQL connection, as the pipeline does.

The GitLab pipeline generates the fixture from `tranquil-tools/laravel-form-builder` 1.26.1 first. It then runs `cargo fmt`, `cargo clippy` and the tests on SQLite, MySQL 8.4 and PostgreSQL 17. Each test job compares with both the committed and the generated fixture.

### Regenerating the PHP fixture

`tests/fixtures/dump-php-props.php` builds the same forms with the PHP package and writes the props of every scenario. Run it from an empty directory with the PHP package and Testbench installed:

```shell
mkdir /tmp/php-fixture && cd /tmp/php-fixture
composer require orchestra/testbench tranquil-tools/laravel-form-builder:1.26.1
php /path/to/laravel-form-builder-rust/tests/fixtures/dump-php-props.php
```

Without an argument it overwrites `tests/fixtures/php-props.json`. Pass a path to write the props somewhere else.

## Demo

`demo/` is a Laravel Rust + Inertia + Vue app. It shows the profile form from `demo/src/forms.rs`, the same definition the parity test uses.

The demo needs `laravel-vue-form-builder` as a sibling checkout of this repository:

- `demo/vite.config.ts` resolves `@form-builder` to `../../laravel-vue-form-builder`. Set `VUE_FORM_BUILDER_PATH` to use another location.
- `demo/resources/css/app.css` has a Tailwind `@source` pointing at that same sibling path. Edit it by hand when the package lives elsewhere.

```shell
cd demo
cp .env.example .env
cargo run -- key:generate
npm install
npx vite build
cargo run -- serve
```

Then open `http://127.0.0.1:8000/profile`. Saving redirects back to the form, because validation is not ported yet.

## Releasing

Releases are tagged on `main` without a `v`, such as `0.1.0`, after the version in `Cargo.toml` and the heading in `CHANGELOG.md` match. A tag matching `X.Y.Z` adds a manual `publish-crate` job to its pipeline. It fails when the tag differs from the `version` in `Cargo.toml` and otherwise runs `cargo publish --locked --features sqlite`.

Set a masked `CARGO_REGISTRY_TOKEN` CI/CD variable, from a crates.io token with the `publish-new` and `publish-update` scopes, before the first publish.

## License

MIT. See [LICENSE.md](LICENSE.md).
