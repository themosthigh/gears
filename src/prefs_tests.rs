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
    let off = Prefs { mark_read_on_open: false };

    save_to(&file, &off).unwrap();
    assert_eq!(load_from(&file), off);

    save_to(&file, &Prefs::default()).unwrap();
    assert!(load_from(&file).mark_read_on_open);
}
