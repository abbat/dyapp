use super::*;
use dyapp_profile::search_input::SearchRangeInputs;
use dyapp_profile::{CivilDate, Profile, VerifiedProfile};

#[test]
fn search_filter_contract_keeps_ranges_before_offered_choices() {
    let ranges = SearchRangeInputs {
        height_min: "160".into(),
        height_max: "180".into(),
        ..SearchRangeInputs::default()
    };
    let choices = SearchChoiceInputs {
        country: "DE".into(),
        ..SearchChoiceInputs::default()
    };
    let date = CivilDate::new(2026, 11, 10).unwrap();
    let conditions = filter_conditions(&[4, 46], &ranges, &choices, date).unwrap();
    let fields: Vec<_> = conditions.iter().map(|condition| condition.field).collect();
    assert_eq!(fields, [46, 4]);
}

#[test]
fn blank_text_and_any_mode_preserve_the_desktop_contract() {
    for mode in [EmployerMode::Any, EmployerMode::Same, EmployerMode::Exclude] {
        for text in ["", " \t\n", "\u{feff}", "\u{a0}"] {
            assert_eq!(employer_filter(mode, text), Employer::Any);
        }
    }
    assert_eq!(
        employer_filter(EmployerMode::Any, "Acme; Globex"),
        Employer::Any
    );
}

#[test]
fn same_keeps_one_literal_company_and_exclude_preserves_order_and_duplicates() {
    assert_eq!(
        employer_filter(EmployerMode::Same, " \tAcme ; ;Globex\u{feff} "),
        Employer::Same("Acme ; ;Globex".into())
    );
    assert_eq!(
        employer_filter(EmployerMode::Exclude, " ; Acme ; ; Globex ;Acme ;\u{feff}"),
        Employer::Exclude(vec!["Acme".into(), "Globex".into(), "Acme".into()])
    );
    assert_eq!(
        employer_filter(EmployerMode::Exclude, "; ;"),
        Employer::Exclude(Vec::new())
    );
}

#[test]
fn unicode_boundaries_match_linux_instead_of_platform_trim_variants() {
    assert_eq!(
        employer_filter(EmployerMode::Same, "\u{85}"),
        Employer::Same("\u{85}".into())
    );
    assert_eq!(
        employer_filter(EmployerMode::Same, "\u{1c}"),
        Employer::Same("\u{1c}".into())
    );
    assert_eq!(
        employer_filter(
            EmployerMode::Exclude,
            "\u{feff}Acme\u{a0}; \u{feff} ; Globex"
        ),
        Employer::Exclude(vec!["Acme".into(), "Globex".into()])
    );
}

#[test]
fn exclusion_list_preserves_punctuation_and_only_explicit_legacy_import_splits_semicolons() {
    let literal = " Acme; Inc, GmbH\r\nGlobex\n";
    let items = pasted_employer_names(literal, false);
    assert_eq!(items, ["Acme; Inc, GmbH", "Globex"]);
    assert_eq!(excluded_employers(&items), Employer::Exclude(items.clone()));
    assert_eq!(
        pasted_employer_names(literal, true),
        ["Acme", "Inc, GmbH", "Globex"]
    );
    assert_eq!(excluded_employers(&[]), Employer::Any);

    let mut values = profiles();
    values[0].profile.company = items[0].clone();
    excluded_employers(&items[..1]).retain(&mut values);
    assert_eq!(
        values
            .into_iter()
            .map(|profile| profile.peer_id)
            .collect::<Vec<_>>(),
        ["second", "unknown"]
    );
}

fn profiles() -> Vec<VerifiedProfile> {
    [
        ("first", "acme corp"),
        ("second", "Globex"),
        ("unknown", ""),
    ]
    .into_iter()
    .map(|(peer, company)| VerifiedProfile {
        peer_id: peer.into(),
        profile: Profile {
            company: company.into(),
            ..Profile::default()
        },
    })
    .collect()
}

#[test]
fn parsed_filters_use_existing_local_matching_and_preserve_missing_company_rules() {
    for (mode, expected) in [
        (EmployerMode::Any, vec!["first", "second", "unknown"]),
        (EmployerMode::Same, vec!["first"]),
        (EmployerMode::Exclude, vec!["second", "unknown"]),
    ] {
        let mut values = profiles();
        employer_filter(mode, " ACME \t CORP ").retain(&mut values);
        let actual: Vec<_> = values.into_iter().map(|profile| profile.peer_id).collect();
        assert_eq!(actual, expected);
    }
}
