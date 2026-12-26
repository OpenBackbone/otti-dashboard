use otti_dashboard::constant::{
    DEFAULT_GRAFANA_DASHBOARD, DEFAULT_REFRESH_SECONDS, ERROR_ENVIRONMENT_NOT_SET_SUFFIX,
    GRAFANA_DASHBOARD_ENV, GRAFANA_URL_ENV, PROMETHEUS_URL_ENV, REFRESH_SECONDS_ENV,
};
use otti_dashboard::live::Settings;

use crate::common::constant::*;

fn lookup_from_values<'a>(
    values: &'a [(&'a str, &'a str)],
) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| {
        values
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    }
}

fn required_missing_error(name: &str) -> String {
    format!("{name}{ERROR_ENVIRONMENT_NOT_SET_SUFFIX}")
}

#[test]
fn missing_prometheus_url_is_rejected() {
    let error = Settings::get_settings_from_lookup(lookup_from_values(&[(
        GRAFANA_URL_ENV,
        TEST_GRAFANA_URL,
    )]))
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        required_missing_error(PROMETHEUS_URL_ENV)
    );
}

#[test]
fn blank_prometheus_url_is_rejected() {
    let error = Settings::get_settings_from_lookup(lookup_from_values(&[
        (PROMETHEUS_URL_ENV, TEST_BLANK_ENV_VALUE),
        (GRAFANA_URL_ENV, TEST_GRAFANA_URL),
    ]))
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        required_missing_error(PROMETHEUS_URL_ENV)
    );
}

#[test]
fn missing_grafana_url_is_rejected() {
    let error = Settings::get_settings_from_lookup(lookup_from_values(&[(
        PROMETHEUS_URL_ENV,
        TEST_UNREACHABLE_PROMETHEUS_URL,
    )]))
    .unwrap_err();
    assert_eq!(error.to_string(), required_missing_error(GRAFANA_URL_ENV));
}

#[test]
fn blank_grafana_url_is_rejected() {
    let error = Settings::get_settings_from_lookup(lookup_from_values(&[
        (PROMETHEUS_URL_ENV, TEST_UNREACHABLE_PROMETHEUS_URL),
        (GRAFANA_URL_ENV, TEST_BLANK_ENV_VALUE),
    ]))
    .unwrap_err();
    assert_eq!(error.to_string(), required_missing_error(GRAFANA_URL_ENV));
}

#[test]
fn valid_urls_are_trimmed_and_optional_values_keep_defaults() {
    let prometheus_value = format!(" {} ", TEST_UNREACHABLE_PROMETHEUS_URL);
    let grafana_value = format!(" {} ", TEST_GRAFANA_URL);
    let settings = Settings::get_settings_from_lookup(lookup_from_values(&[
        (PROMETHEUS_URL_ENV, &prometheus_value),
        (GRAFANA_URL_ENV, &grafana_value),
    ]))
    .unwrap();
    assert_eq!(settings.prometheus_url, TEST_UNREACHABLE_PROMETHEUS_URL);
    assert_eq!(settings.grafana_url.as_deref(), Some(TEST_GRAFANA_URL));
    assert_eq!(settings.grafana_dashboard, DEFAULT_GRAFANA_DASHBOARD);
    assert_eq!(settings.refresh_seconds, DEFAULT_REFRESH_SECONDS);
}

#[test]
fn optional_values_can_be_overridden() {
    let refresh_seconds = TEST_REFRESH_SECONDS_SHORT.to_string();
    let settings = Settings::get_settings_from_lookup(lookup_from_values(&[
        (PROMETHEUS_URL_ENV, TEST_UNREACHABLE_PROMETHEUS_URL),
        (GRAFANA_URL_ENV, TEST_GRAFANA_URL),
        (GRAFANA_DASHBOARD_ENV, TEST_GRAFANA_DASHBOARD_OVERRIDE),
        (REFRESH_SECONDS_ENV, &refresh_seconds),
    ]))
    .unwrap();
    assert_eq!(settings.grafana_dashboard, TEST_GRAFANA_DASHBOARD_OVERRIDE);
    assert_eq!(settings.refresh_seconds, TEST_REFRESH_SECONDS_SHORT);
}
