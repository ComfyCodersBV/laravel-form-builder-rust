# Changelog

All notable changes to `tranquil-tools-form-builder` will be documented in this file.

## 0.1.0 - 2026-12-03
* First release: a Laravel Rust port of the form options and simple fields of `tranquil-tools/laravel-form-builder`.
  It renders the same props as the PHP package 1.26.2, so the Vue renderer `laravel-vue-form-builder` displays them unchanged.
* `FormConfig` with `id`, `action`, `method`, `class`, `fill`, `locale`, `reset_on_success`, `submit_on_change`, `validate_steps`, `fill_from_query`, `labels_as_attributes`, `columns`, `step_param` and `error_bag`, and schema version `1.20`.
* `FormDefinition` derives the form id from its type name, as PHP does from the class name.
* The text, textarea, email, password, hidden, number, checkbox, toggle and color fields, with every option the PHP fields send.
* `when` and `condition` show a field only when another field holds a value, including the condition chain of the PHP package.
* `FormBuilderServiceProvider` sets the theme, the required indicator and the locale, the `form-builder` config of the PHP package.
* Definition errors, such as a reserved field name, come from `render` as `Error::Definition`.
* Validation through the validator of Laravel Rust: `get_rules`, `get_attributes`, `validate`, `validate_input` and `removal_requested`, with the rule order, the `exclude_unless` rules of conditions, the uppercase preparation, the labels as attributes and the error bag of the PHP package. `FormDefinition::validate` validates a request with a definition.
* `FormBuilderServiceProvider::labels_as_attributes` sets the default for every form.
* `min_value`, `max_value` and `unsigned` on a number field add `nullable` and `numeric`, as PHP 1.26.2 does, so the bounds compare numbers.
* The demo profile form saves through its validation and shows the messages under its fields.
