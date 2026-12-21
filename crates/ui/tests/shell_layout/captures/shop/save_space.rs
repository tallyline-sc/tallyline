// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Storage checks before and during a local save.

use super::{HEADING, SAVE, activate, comparison, request};
use egui_kittest::kittest::{NodeT, Queryable};
use tallyline_ui::api::model::BackgroundEvent;

#[test]
fn the_space_check_only_reenables_an_explicit_retry() -> Result<(), String> {
    use tallyline_workflows::api::model::{OcrDraftError, PanelCopyFailure, PanelSpace};

    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    activate(&mut harness, SAVE);
    let save = harness.state_mut().shell.take_ocr_save().ok_or("save")?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrSaved {
            ticket: save.ticket(),
            result: Err(OcrDraftError::Evidence(PanelCopyFailure::LowSpace {
                write_bytes: 4096,
            })),
        });
    harness.run();
    harness.get_by_label(HEADING);
    assert!(harness.get_by_label(SAVE).accesskit_node().is_disabled());
    let notice = "Check the free space in the queue, then save again.";
    harness.get_by_label(notice);
    activate(&mut harness, "Check free space again");
    let shell = &mut harness.state_mut().shell;
    assert!(matches!(
        shell.take_panel_space(),
        Some(tallyline_ui::api::model::LocalCommand::CheckPanelSpace { write_bytes: 4096 })
    ));
    shell.receive(BackgroundEvent::PanelSpaceChecked {
        reserve: shell.settings().panel_reserve(),
        write_bytes: 0,
        space: PanelSpace::Ready,
    });
    harness.run();
    assert!(harness.get_by_label(SAVE).accesskit_node().is_disabled());
    let shell = &mut harness.state_mut().shell;
    shell.receive(BackgroundEvent::PanelSpaceChecked {
        reserve: shell.settings().panel_reserve(),
        write_bytes: 4096,
        space: PanelSpace::Ready,
    });
    harness.run();
    assert!(harness.query_by_label(notice).is_none());
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    activate(&mut harness, SAVE);
    let retry = harness.state_mut().shell.take_ocr_save().ok_or("retry")?;
    assert_ne!(save.ticket(), retry.ticket());
    assert!(retry.separate_from().is_none());
    Ok(())
}

#[test]
fn replacing_a_blocked_preview_rechecks_only_the_reserve() -> Result<(), String> {
    use tallyline_ui::api::model::LocalCommand;
    use tallyline_workflows::api::model::{OcrDraftError, PanelCopyFailure, PanelSpace};
    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    activate(&mut harness, SAVE);
    let save = harness.state_mut().shell.take_ocr_save().ok_or("save")?;
    harness
        .state_mut()
        .shell
        .receive(BackgroundEvent::OcrSaved {
            ticket: save.ticket(),
            result: Err(OcrDraftError::Evidence(PanelCopyFailure::SpaceUnknown {
                write_bytes: 4096,
            })),
        });
    harness.run();
    activate(&mut harness, "Clear terminal choice");
    activate(&mut harness, "Orbituary · UEX ID 3");
    let new = request(&mut harness)?;
    harness.state_mut().shell.receive(new);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    assert!(matches!(
        shell.take_panel_space(),
        Some(LocalCommand::CheckPanelSpace { write_bytes: 0 })
    ));
    for (write_bytes, space) in [(0, PanelSpace::Ready), (4096, PanelSpace::Low)] {
        shell.receive(BackgroundEvent::PanelSpaceChecked {
            reserve: shell.settings().panel_reserve(),
            write_bytes,
            space,
        });
    }
    harness.run();
    assert!(!harness.get_by_label(SAVE).accesskit_node().is_disabled());
    assert!(harness.state_mut().shell.take_ocr_save().is_none());
    Ok(())
}

#[test]
fn reserve_cannot_change_while_the_worker_is_writing_a_draft() -> Result<(), String> {
    use tallyline_ui::api::model::UserAction;
    use tallyline_workflows::api::model::{OcrDraftError, PanelReserve};

    let mut harness = comparison()?;
    let result = request(&mut harness)?;
    harness.state_mut().shell.receive(result);
    harness.run();
    activate(&mut harness, SAVE);
    let shell = &mut harness.state_mut().shell;
    let save = shell.take_ocr_save().ok_or("save")?;
    shell.show_settings();
    harness.run();
    let larger = "512\u{a0}MiB";
    assert!(harness.get_by_label(larger).accesskit_node().is_disabled());
    let shell = &mut harness.state_mut().shell;
    assert!(
        shell
            .act(UserAction::ChoosePanelReserve(PanelReserve::Mib512))
            .is_none()
    );
    shell.receive(BackgroundEvent::OcrSaved {
        ticket: save.ticket(),
        result: Err(OcrDraftError::Unavailable),
    });
    harness.run();
    assert!(!harness.get_by_label(larger).accesskit_node().is_disabled());
    Ok(())
}
