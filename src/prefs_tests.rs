use super::*;

#[test]
fn marking_read_on_open_defaults_to_on() {
    assert!(Prefs::default().mark_read_on_open);

    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load_from(&dir.path().join("none.json")), Prefs::default());

    std::fs::write(dir.path().join("bad.json"), "{not json").unwrap();
    assert_eq!(load_from(&dir.path().join("bad.json")), Prefs::default());

    // A file from before the setting existed keeps the old behaviour.
    std::fs::write(dir.path().join("empty.json"), "{}").unwrap();
    assert!(load_from(&dir.path().join("empty.json")).mark_read_on_open);
}

#[test]
fn saved_preferences_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("gears").join("reading.json");
    let off = Prefs { mark_read_on_open: false, ..Prefs::default() };

    save_to(&file, &off).unwrap();
    assert_eq!(load_from(&file), off);

    save_to(&file, &Prefs::default()).unwrap();
    assert!(load_from(&file).mark_read_on_open);
}

#[test]
fn the_body_theme_defaults_to_adapting_and_round_trips() {
    assert_eq!(Prefs::default().body_theme, BodyTheme::Adapt);

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("reading.json");
    for t in BODY_THEMES {
        save_to(&file, &Prefs { body_theme: t, ..Prefs::default() }).unwrap();
        assert_eq!(load_from(&file).body_theme, t);
    }

    // An older file, or one with an unknown value, falls back to the default.
    std::fs::write(&file, r#"{"mark_read_on_open":false}"#).unwrap();
    assert_eq!(load_from(&file).body_theme, BodyTheme::Adapt);
    std::fs::write(&file, r#"{"body_theme":"nonsense"}"#).unwrap();
    assert_eq!(load_from(&file), Prefs::default());
}

#[test]
fn the_appearance_defaults_to_the_system_and_round_trips() {
    assert_eq!(Prefs::default().appearance, Appearance::System);

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("reading.json");
    for a in APPEARANCES {
        save_to(&file, &Prefs { appearance: a, ..Prefs::default() }).unwrap();
        assert_eq!(load_from(&file).appearance, a);
    }
    std::fs::write(&file, r#"{"mark_read_on_open":false}"#).unwrap();
    assert_eq!(load_from(&file).appearance, Appearance::System);
}
