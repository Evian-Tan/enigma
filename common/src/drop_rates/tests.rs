use super::*;

#[test]
fn template_matches_the_defaults() {
    assert_eq!(parse(TEMPLATE).unwrap(), DropRates::default());
}

#[test]
fn accepts_whole_and_decimal_numbers_and_fills_in_missing_keys() {
    let rates = parse("slot_mode = \"always\"\n[chance]\ngailv = 37.5\n").unwrap();

    assert_eq!(rates.slot_mode, SlotMode::Always);
    assert_eq!(rates.chance.gailv, 37.5);
    assert_eq!(rates.chance.dagailv, 80.0);
    assert_eq!(rates.chance.jixiaogailv, 20.0);
    assert!(rates.stage_drops);
    assert_eq!(rates.weight, Weights::default());
}

#[test]
fn chances_and_weights_stay_in_range() {
    let rates = parse(
        "[chance]\ndagailv = 150\ngailv = -5\njixiaogailv = nan\n[weight]\ngailv = -1\n",
    )
    .unwrap();

    assert_eq!(rates.chance("dagailv"), 1.0);
    assert_eq!(rates.chance("gailv"), 0.0);
    assert_eq!(rates.chance("jixiaogailv"), 0.0);
    assert_eq!(rates.chance("guding"), 1.0);
    assert_eq!(rates.weight("gailv"), 0.0);
    assert_eq!(rates.weight("none"), 1.0);
}

#[test]
fn unknown_labels_use_the_gailv_chance_and_weigh_one() {
    let rates = DropRates::default();

    assert_eq!(rates.chance("xiaogailv"), 0.5);
    assert_eq!(rates.weight("guding"), 1.0);
}

#[test]
fn a_missing_file_is_written_and_a_broken_one_falls_back_to_defaults() {
    let dir = std::env::temp_dir().join(format!("enigma-drop-rates-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(FILE_NAME);
    let _ = fs::remove_file(&path);

    assert_eq!(load_or_create(&path), DropRates::default());
    assert_eq!(fs::read_to_string(&path).unwrap(), TEMPLATE);

    fs::write(&path, "[chance]\ndagailv = 60\n").unwrap();
    assert_eq!(load_or_create(&path).chance.dagailv, 60.0);

    fs::write(&path, "stage_drops = [").unwrap();
    assert_eq!(load_or_create(&path), DropRates::default());

    fs::remove_dir_all(&dir).unwrap();
}
