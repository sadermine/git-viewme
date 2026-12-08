use git_viewme_core::{
    ApprovedSite, CardLayout, ExternalLinks, Preferences, RefreshMinutes, preferences_from_json,
};

fn sites(names: &[&str]) -> Vec<ApprovedSite> {
    names
        .iter()
        .map(|name| ApprovedSite::try_from((*name).to_owned()).unwrap())
        .collect()
}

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
    assert_eq!(preferences.external_links, ExternalLinks::Ask);
    assert_eq!(preferences.approved_sites, sites(&["github.com"]));
}

#[test]
fn preferences_from_json_keeps_an_empty_approved_list() {
    let preferences = preferences_from_json(r#"{ "approved_sites": [] }"#).unwrap();

    assert!(preferences.approved_sites.is_empty());
}

#[test]
fn preferences_from_json_accepts_a_host_a_wildcard_and_lowercases() {
    let preferences =
        preferences_from_json(r#"{ "approved_sites": ["docs.rs", "*.example.com", "Docs.RS"] }"#)
            .unwrap();

    let stored: Vec<&str> = preferences
        .approved_sites
        .iter()
        .map(ApprovedSite::as_str)
        .collect();
    assert_eq!(stored, ["docs.rs", "*.example.com", "docs.rs"]);
}

#[test]
fn preferences_from_json_refuses_an_entry_that_is_not_a_host_name() {
    for entry in [
        "https://docs.rs",
        "docs.rs/x",
        "*",
        "a b",
        "",
        ".rs",
        "docs..rs",
        "docs.rs.",
        "a.*.com",
    ] {
        let text = format!(r#"{{ "approved_sites": ["{entry}"] }}"#);
        assert!(
            preferences_from_json(&text).is_err(),
            "{entry:?} was accepted"
        );
    }
    let too_long = format!("{}com", "a.".repeat(126));
    assert!(ApprovedSite::try_from(too_long).is_err());
}

#[test]
fn preferences_from_json_reads_each_external_links_choice() {
    for (saved, choice) in [
        ("nothing", ExternalLinks::Nothing),
        ("ask", ExternalLinks::Ask),
        ("open", ExternalLinks::Open),
    ] {
        let text = format!(r#"{{ "external_links": "{saved}" }}"#);
        assert_eq!(preferences_from_json(&text).unwrap().external_links, choice);
    }
}

#[test]
fn preferences_from_json_refuses_an_unknown_external_links_choice() {
    assert!(preferences_from_json(r#"{ "external_links": "sometimes" }"#).is_err());
}

#[test]
fn preferences_from_json_reads_each_saved_choice() {
    let text = r#"{ "client_id": "Ov23liTestClient", "card_layout": "title_left",
        "auto_refresh": false, "auto_refresh_minutes": 1440,
        "start_folded_lanes": ["Backlog"], "start_folded_readiness": [],
        "markdown_preview": false, "word_wrap": false,
        "external_links": "nothing", "approved_sites": ["*.example.com"] }"#;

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
            external_links: ExternalLinks::Nothing,
            approved_sites: sites(&["*.example.com"]),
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
        external_links: ExternalLinks::Open,
        approved_sites: sites(&["github.com", "*.docs.rs"]),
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
