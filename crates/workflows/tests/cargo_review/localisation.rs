// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading game spellings against the selected environment's full vocabulary.

use super::fixture;
use std::fs::{self, File};
use tallyline_adapter_files::api::GlobalIni;
use tallyline_game::api::GameLocalizationSource;
use tallyline_game::api::model::{GameCommodityNames, LocalisationError};
use tallyline_recognition::api::model::NameEvidence;
use tallyline_shared_kernel::api::model::{CommodityId, ContainerSize};
use tallyline_workflows::api;

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_ocr_7_q_localized__english_and_game_labels_resolve_different_rows_on_one_page() {
    let labels =
        read_names("\u{feff}items_commodities_type_plasmaFuel,P=Carburant hydrogène\r\n").unwrap();
    let mut report = fixture::draft().unwrap();
    let fuel = report.add_commodity(CommodityId(104)).unwrap();
    let hydrogen = report.add_commodity(CommodityId(41)).unwrap();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let mut context = fixture::context(&report, &group, &snapshot).unwrap();
    context.localised = Some(&labels);
    let page = fixture::read(
        1,
        vec![
            (
                fixture::card(30.),
                NameEvidence::Complete("Carburant\nhydrogène"),
            ),
            (fixture::card(95.), NameEvidence::Complete("Hydrogen")),
        ],
        &[("8", 124., 76.), ("16", 136., 76.), ("32", 136., 141.)],
    )
    .unwrap();
    let proposals = api::review_cargo(&context, &[page]).unwrap();
    let sizes = |row| {
        proposals
            .row(&context, row)
            .unwrap()
            .reading()
            .field()
            .unwrap()
            .proposal()
            .unwrap()
    };
    assert_eq!(sizes(fuel), &[ContainerSize::Scu8, ContainerSize::Scu16]);
    assert_eq!(sizes(hydrogen), &[ContainerSize::Scu32]);
}

fn read_names(input: &str) -> Result<GameCommodityNames, LocalisationError> {
    let dir = tempfile::tempdir().map_err(|_| LocalisationError::File)?;
    let path = dir.path().join("global.ini");
    fs::write(&path, input).map_err(|_| LocalisationError::File)?;
    GlobalIni::new(&path).read()
}

#[test]
fn the_known_keys_keep_unprocessed_pollen_separate_from_refined_goods() {
    let names = read_names(concat!(
        "items_commodities_type_waste=Déchets\n",
        "items_commodities_type_RMC=Composite recyclé\n",
        "items_commodities_type_quantumFuel,P=Carburant quantique\n",
        "items_commodities_altruciatoxin_unprocessed=Pollen de revenant\n",
        "items_commodities_altruciatoxin=Toxine\n",
        "items_commodities_type_hydrogen=Hydrogène\n",
        "items_commodities_type_Waste=Other\n",
        "items_commodities_type_plasmaFuel,D=Description\n",
        "items_commodities_type_plasmaFuel=Carburant hydrogène",
    ))
    .unwrap();
    let mut labels: Vec<_> = names
        .spellings()
        .map(|(item, label)| (item.identity(), label))
        .collect();
    labels.sort();
    assert_eq!(
        labels,
        [
            (
                (CommodityId(63), "Recycled Material Composite"),
                "Composite recyclé"
            ),
            (
                (CommodityId(66), "Revenant Tree Pollen"),
                "Pollen de revenant"
            ),
            ((CommodityId(79), "Waste"), "Déchets"),
            ((CommodityId(87), "Quantum Fuel"), "Carburant quantique"),
            ((CommodityId(104), "Hydrogen Fuel"), "Carburant hydrogène"),
        ]
    );
}

#[test]
fn a_broken_selected_label_refuses_the_whole_dictionary_without_exposing_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("global.ini");
    let file = GlobalIni::new(&path);
    assert_eq!(file.read().err(), Some(LocalisationError::File));
    for malformed in [
        "items_commodities_type_waste,P=Double",
        "items_commodities_type_RMC=  ",
        "items_commodities_type_RMC=private\0text",
        "items_commodities_type_RMC,P",
        "items_commodities_type_RMC= \u{feff}private",
        "items_commodities_type_RMC=0",
        "items_commodities_type_RMC=<EM3>[!]</EM3>",
        "items_commodities_type_RMC=<unknown>Text</unknown>",
        "items_commodities_type_RMC=Tex\u{202e}t",
    ] {
        fs::write(
            &path,
            format!("items_commodities_type_waste=Déchets\n{malformed}"),
        )
        .unwrap();
        assert_eq!(
            file.read().err(),
            Some(LocalisationError::InvalidLabel),
            "{malformed}"
        );
    }
    fs::write(&path, [0xff, 0x00]).unwrap();
    assert_eq!(file.read().err(), Some(LocalisationError::File));
    fs::write(
        &path,
        format!("items_commodities_type_RMC={}", "x".repeat(4097)),
    )
    .unwrap();
    assert_eq!(file.read().err(), Some(LocalisationError::Limit));
    File::create(&path)
        .unwrap()
        .set_len(16 * 1024 * 1024 + 1)
        .unwrap();
    assert_eq!(file.read().err(), Some(LocalisationError::Limit));
}

#[test]
fn the_display_warning_does_not_change_the_pollen_identity() {
    let labels =
        read_names("items_commodities_altruciatoxin_unprocessed=<EM3>[!]</EM3> Pollen de revenant")
            .unwrap();
    let mut report = fixture::draft().unwrap();
    let pollen = report.add_commodity(CommodityId(66)).unwrap();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let mut context = fixture::context(&report, &group, &snapshot).unwrap();
    context.localised = Some(&labels);
    let page = fixture::read(
        1,
        vec![(
            fixture::card(30.),
            NameEvidence::Glued {
                token: "[!] Pollen de revenant25SCU",
                prefix: "[!] Pollen de revenant",
                suffix: "",
            },
        )],
        &[("24", 124., 76.), ("32", 136., 76.)],
    )
    .unwrap();
    let proposals = api::review_cargo(&context, &[page]).unwrap();
    let reading = proposals.row(&context, pollen).unwrap().reading();
    assert_eq!(
        reading.field().unwrap().proposal().unwrap(),
        &[ContainerSize::Scu24, ContainerSize::Scu32]
    );
}

#[test]
fn the_english_catalogue_can_block_a_translation_even_for_an_item_outside_the_draft() {
    let labels = read_names(
        "items_commodities_type_plasmaFuel=Iron\nitems_commodities_type_quantumFuel=Gold",
    )
    .unwrap();
    let report = fixture::draft().unwrap();
    let group = fixture::group(&[1]).unwrap();
    let snapshot = fixture::snapshot().unwrap();
    let mut context = fixture::context(&report, &group, &snapshot).unwrap();
    context.localised = Some(&labels);
    let page = fixture::read(
        1,
        vec![
            (fixture::card(30.), NameEvidence::Complete("Iron")),
            (fixture::card(95.), NameEvidence::Complete("Gold")),
        ],
        &[("8", 124., 76.), ("16", 136., 76.), ("32", 136., 141.)],
    )
    .unwrap();
    let proposals = api::review_cargo(&context, &[page]).unwrap();
    assert!(proposals.row(&context, report.rows()[1].id()).is_none());
    assert!(proposals.row(&context, report.rows()[0].id()).is_some());
}

#[test]
fn an_unrelated_or_unusable_language_file_cannot_claim_support() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("global.ini");
    let file = GlobalIni::new(&path);
    for text in [
        "",
        "other_key=Value",
        "items_commodities_type_waste,D=Description",
    ] {
        fs::write(&path, text).unwrap();
        assert_eq!(file.read().err(), Some(LocalisationError::NoLabels));
    }
    let unrelated = dir.path().join("other.ini");
    fs::write(&unrelated, "items_commodities_type_waste=Déchets").unwrap();
    assert_eq!(
        GlobalIni::new(&unrelated).read().err(),
        Some(LocalisationError::File)
    );
    let descendant = dir.path().join("child");
    fs::create_dir(&descendant).unwrap();
    fs::write(&path, "items_commodities_type_waste=Déchets").unwrap();
    assert_eq!(
        GlobalIni::new(&descendant.join("../global.ini"))
            .read()
            .err(),
        Some(LocalisationError::File)
    );
}
