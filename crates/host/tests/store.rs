use asr1_host::daemon::{self, Decision};
use asr1_host::keymap;
use asr1_host::macros::{Macro, MacroSet, Step};
use asr1_host::profiles::{Profile, ProfileSet};
use asr1_protocol::report::Buttons;

#[test]
fn key_usages_map_to_linux_codes() {
    assert_eq!(keymap::linux_key(0x04), Some(30));
    assert_eq!(keymap::linux_key(0x29), Some(1));
    assert_eq!(keymap::linux_key(0xE1), Some(42));
    assert_eq!(keymap::linux_key(0xFF), None);
    assert_eq!(keymap::key_label(0x04), Some("A"));
    assert_eq!(keymap::key_label(0xFF), None);
}

#[test]
fn every_key_usage_is_unique_for_lookup() {
    let mut usages: Vec<u16> = keymap::KEYS.iter().map(|(usage, _, _)| *usage).collect();
    usages.sort_unstable();
    usages.dedup();
    assert_eq!(usages.len(), keymap::KEYS.len());
    for (usage, _, _) in keymap::KEYS {
        assert!(keymap::linux_key(*usage).is_some());
    }
}

#[test]
fn slot_mapping_covers_physical_buttons() {
    assert_eq!(daemon::slot_for(0x110), Some(0));
    assert_eq!(daemon::slot_for(0x111), Some(1));
    assert_eq!(daemon::slot_for(0x112), Some(2));
    assert_eq!(daemon::slot_for(0x114), Some(6));
    assert_eq!(daemon::slot_for(0x113), Some(7));
    assert_eq!(daemon::slot_for(0x004), None);
}

#[test]
fn macro_set_survives_json_roundtrip() {
    let set = MacroSet {
        macros: vec![Macro {
            name: "burst".into(),
            steps: vec![
                Step::Key {
                    usage: 0x04,
                    down: true,
                },
                Step::Delay { ms: 25 },
                Step::Button {
                    code: 0x110,
                    down: false,
                },
            ],
        }],
    };
    let text = serde_json::to_string(&set).expect("encode");
    let back: MacroSet = serde_json::from_str(&text).expect("decode");
    assert_eq!(back.macros.len(), 1);
    assert_eq!(back.macros[0].name, "burst");
    assert_eq!(back.macros[0].steps, set.macros[0].steps);
    assert_eq!(back.macros[0].steps[0].label(), "A down");
    assert_eq!(back.macros[0].steps[1].label(), "25 ms");
    assert_eq!(back.macros[0].steps[2].label(), "Left up");
}

#[test]
fn macro_set_insert_remove_and_rename() {
    let mut set = MacroSet::default();
    assert_eq!(set.insert("first"), 1);
    assert_eq!(set.insert("second"), 2);
    set.rename(1, "renamed");
    assert_eq!(set.macros[1].name, "renamed");
    set.remove(0);
    assert_eq!(set.macros.len(), 1);
    assert_eq!(set.macros[0].name, "renamed");
    set.remove(5);
    assert_eq!(set.macros.len(), 1);
}

#[test]
fn profile_set_survives_json_roundtrip() {
    let mut set = ProfileSet::default();
    let index = set.insert(Profile {
        name: "desktop".into(),
        dpi: vec![0x04, 0x0F, 0x01],
        power: vec![0x05, 0x0F, 0x01],
        polling: vec![0x06, 0x0F, 0x01],
        buttons: vec![0x08, 0x0F, 0x01],
    });
    set.active = Some(index - 1);
    let text = serde_json::to_string(&set).expect("encode");
    let back: ProfileSet = serde_json::from_str(&text).expect("decode");
    assert_eq!(back.profiles.len(), 1);
    assert_eq!(back.profiles[0].name, "desktop");
    assert_eq!(back.active, Some(0));
    assert_eq!(back.profiles[0].buttons, vec![0x08, 0x0F, 0x01]);
}

#[test]
fn the_last_profile_cannot_stay_active_after_removal() {
    let mut set = ProfileSet::default();
    set.insert(Profile {
        name: "one".into(),
        dpi: vec![],
        power: vec![],
        polling: vec![],
        buttons: vec![],
    });
    set.active = Some(0);
    set.remove(0);
    assert_eq!(set.active, None);
}

#[test]
fn a_macro_slot_swallows_the_button_and_fires_on_press() {
    let mut buttons = Buttons::default_r1();
    buttons.entries[6] = [0x12, 0x00, 0x02];
    assert_eq!(daemon::decision(Some(&buttons), 0x114, 1), Decision::Trigger(1));
    assert_eq!(daemon::decision(Some(&buttons), 0x114, 0), Decision::Swallow);
    assert_eq!(daemon::decision(Some(&buttons), 0x114, 2), Decision::Swallow);
    assert_eq!(daemon::decision(Some(&buttons), 0x110, 1), Decision::Forward);
    assert_eq!(daemon::decision(None, 0x114, 1), Decision::Forward);
}

#[test]
fn an_empty_macro_action_passes_the_button_through() {
    let mut buttons = Buttons::default_r1();
    buttons.entries[7] = [0x06, 0x00, 0x00];
    assert_eq!(daemon::decision(Some(&buttons), 0x113, 1), Decision::Forward);
}
