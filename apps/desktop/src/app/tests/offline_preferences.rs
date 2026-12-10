use super::*;
use crate::appearance::LocalPreferences;
use eframe::Storage;

#[derive(Default)]
struct LocalStore(std::collections::HashMap<String, String>);

impl Storage for LocalStore {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

#[test]
fn offline_preferences_reopen_and_fall_back_for_unusable_storage() {
    let mut store = LocalStore::default();
    let expect_default = |prefs: LocalPreferences| {
        assert_eq!(prefs.theme, AppearanceTheme::System);
        assert!(matches!(prefs.page, Page::Play));
        assert_eq!(prefs.navigation, FrontendSettings::default().navigation);
    };
    expect_default(LocalPreferences::load(None));
    expect_default(LocalPreferences::load(Some(&store)));
    let mut saved = LocalPreferences {
        theme: AppearanceTheme::Light,
        page: Page::Maps,
        ..Default::default()
    };
    saved.navigation.swap(0, 1);
    saved.save(&mut store);
    let reopened = LocalPreferences::load(Some(&store));
    assert_eq!(reopened.theme, saved.theme);
    assert!(matches!(reopened.page, Page::Maps));
    assert_eq!(reopened.navigation, saved.navigation);
    for invalid in ["{", r#"{"navigation":["play","play"]}"#] {
        store.set_string("companion.appearance.v1", invalid.into());
        expect_default(LocalPreferences::load(Some(&store)));
    }
}
