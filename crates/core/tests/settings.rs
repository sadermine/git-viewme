use git_viewme_core::{CardLayout, Preferences, RefreshMinutes, preferences_from_json};

#[test]
fn preferences_from_json_of_a_file_with_the_client_id_alone_is_the_defaults() {
    let preferences = preferences_from_json(r#"{ "client_id": "Ov23liTestClient" }"#).unwrap();

    assert_eq!(preferences.card_layout, CardLayout::Stacked);
    assert!(preferences.auto_refresh);
    assert_eq!(preferences.auto_refresh_minutes.get(), 5);
    assert!(preferences.start_folded_lanes.is_empty());
    assert_eq!(preferences.start_folded_readiness, ["Done"]);
    assert!(preferences.markdown_preview);
    assert!(preferences.word_wrap);
}

#[test]
fn preferences_from_json_reads_each_saved_choice() {
    let text = r#"{ "client_id": "Ov23liTestClient", "card_layout": "title_left",
        "auto_refresh": false, "auto_refresh_minutes": 1440,
        "start_folded_lanes": ["Backlog"], "start_folded_readiness": [],
        "markdown_preview": false, "word_wrap": false }"#;

    assert_eq!(
        preferences_from_json(text).unwrap(),
        Preferences {
            card_layout: CardLayout::TitleLeft,
            auto_refresh: false,
            auto_refresh_minutes: RefreshMinutes::try_from(1440).unwrap(),
            start_folded_lanes: vec!["Backlog".to_owned()],
            start_folded_readiness: Vec::new(),
            markdown_preview: false,
            word_wrap: false,
        }
    );
}

#[test]
fn preferences_round_trip_through_json() {
    let chosen = Preferences {
        card_layout: CardLayout::TitleRight,
        auto_refresh: true,
        auto_refresh_minutes: RefreshMinutes::try_from(1).unwrap(),
        start_folded_lanes: vec![" backlog ".to_owned(), "No status".to_owned()],
        start_folded_readiness: vec!["Done".to_owned()],
        markdown_preview: false,
        word_wrap: false,
    };

    let text = serde_json::to_string(&chosen).unwrap();

    assert_eq!(preferences_from_json(&text).unwrap(), chosen);
}

#[test]
fn preferences_from_json_refuses_zero_minutes() {
    assert!(preferences_from_json(r#"{ "auto_refresh_minutes": 0 }"#).is_err());
}

#[test]
fn preferences_from_json_refuses_out_of_range_or_fractional_minutes_and_an_unknown_layout() {
    for text in [
        r#"{ "auto_refresh_minutes": 1441 }"#,
        r#"{ "auto_refresh_minutes": -3 }"#,
        r#"{ "auto_refresh_minutes": 1.5 }"#,
        r#"{ "card_layout": "sideways" }"#,
    ] {
        assert!(preferences_from_json(text).is_err(), "{text} was accepted");
    }
}
