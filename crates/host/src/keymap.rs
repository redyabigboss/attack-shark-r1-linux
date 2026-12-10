pub const KEYS: &[(u16, u16, &str)] = &[
    (0x04, 30, "A"),
    (0x05, 48, "B"),
    (0x06, 46, "C"),
    (0x07, 32, "D"),
    (0x08, 18, "E"),
    (0x09, 33, "F"),
    (0x0A, 34, "G"),
    (0x0B, 35, "H"),
    (0x0C, 23, "I"),
    (0x0D, 36, "J"),
    (0x0E, 37, "K"),
    (0x0F, 38, "L"),
    (0x10, 50, "M"),
    (0x11, 49, "N"),
    (0x12, 24, "O"),
    (0x13, 25, "P"),
    (0x14, 16, "Q"),
    (0x15, 19, "R"),
    (0x16, 31, "S"),
    (0x17, 20, "T"),
    (0x18, 22, "U"),
    (0x19, 47, "V"),
    (0x1A, 17, "W"),
    (0x1B, 45, "X"),
    (0x1C, 21, "Y"),
    (0x1D, 44, "Z"),
    (0x1E, 2, "1"),
    (0x1F, 3, "2"),
    (0x20, 4, "3"),
    (0x21, 5, "4"),
    (0x22, 6, "5"),
    (0x23, 7, "6"),
    (0x24, 8, "7"),
    (0x25, 9, "8"),
    (0x26, 10, "9"),
    (0x27, 11, "0"),
    (0x28, 28, "Enter"),
    (0x29, 1, "Esc"),
    (0x2A, 14, "Backspace"),
    (0x2B, 15, "Tab"),
    (0x2C, 57, "Space"),
    (0x2D, 12, "Minus"),
    (0x2E, 13, "Equal"),
    (0x2F, 26, "Left brace"),
    (0x30, 27, "Right brace"),
    (0x31, 43, "Backslash"),
    (0x32, 43, "Non-US hash"),
    (0x33, 39, "Semicolon"),
    (0x34, 40, "Apostrophe"),
    (0x35, 41, "Grave"),
    (0x36, 51, "Comma"),
    (0x37, 52, "Dot"),
    (0x38, 53, "Slash"),
    (0x39, 58, "Caps lock"),
    (0x3A, 59, "F1"),
    (0x3B, 60, "F2"),
    (0x3C, 61, "F3"),
    (0x3D, 62, "F4"),
    (0x3E, 63, "F5"),
    (0x3F, 64, "F6"),
    (0x40, 65, "F7"),
    (0x41, 66, "F8"),
    (0x42, 67, "F9"),
    (0x43, 68, "F10"),
    (0x44, 87, "F11"),
    (0x45, 88, "F12"),
    (0x46, 99, "Print screen"),
    (0x47, 70, "Scroll lock"),
    (0x48, 119, "Pause"),
    (0x49, 110, "Insert"),
    (0x4A, 102, "Home"),
    (0x4B, 104, "Page up"),
    (0x4C, 111, "Delete"),
    (0x4D, 107, "End"),
    (0x4E, 109, "Page down"),
    (0x4F, 106, "Right"),
    (0x50, 105, "Left"),
    (0x51, 108, "Down"),
    (0x52, 103, "Up"),
    (0x53, 69, "Num lock"),
    (0x54, 98, "Keypad slash"),
    (0x55, 55, "Keypad star"),
    (0x56, 74, "Keypad minus"),
    (0x57, 78, "Keypad plus"),
    (0x58, 96, "Keypad enter"),
    (0x59, 79, "Keypad 1"),
    (0x5A, 80, "Keypad 2"),
    (0x5B, 81, "Keypad 3"),
    (0x5C, 75, "Keypad 4"),
    (0x5D, 76, "Keypad 5"),
    (0x5E, 77, "Keypad 6"),
    (0x5F, 71, "Keypad 7"),
    (0x60, 72, "Keypad 8"),
    (0x61, 73, "Keypad 9"),
    (0x62, 82, "Keypad 0"),
    (0x63, 83, "Keypad dot"),
    (0x64, 86, "Non-US backslash"),
    (0x65, 127, "Menu"),
    (0x68, 183, "F13"),
    (0x69, 184, "F14"),
    (0x6A, 185, "F15"),
    (0x6B, 186, "F16"),
    (0x6C, 187, "F17"),
    (0x6D, 188, "F18"),
    (0x6E, 189, "F19"),
    (0x6F, 190, "F20"),
    (0x70, 191, "F21"),
    (0x71, 192, "F22"),
    (0x72, 193, "F23"),
    (0x73, 194, "F24"),
    (0xE0, 29, "Left Ctrl"),
    (0xE1, 42, "Left Shift"),
    (0xE2, 56, "Left Alt"),
    (0xE3, 125, "Left Meta"),
    (0xE4, 97, "Right Ctrl"),
    (0xE5, 54, "Right Shift"),
    (0xE6, 100, "Right Alt"),
    (0xE7, 126, "Right Meta"),
];

pub const BUTTONS: &[(u16, u16, &str)] = &[
    (0x110, 0x110, "Left"),
    (0x111, 0x111, "Right"),
    (0x112, 0x112, "Middle"),
    (0x113, 0x113, "Side"),
    (0x114, 0x114, "Extra"),
];

pub fn linux_key(usage: u16) -> Option<u16> {
    KEYS.iter()
        .find(|(hid, _, _)| *hid == usage)
        .map(|(_, code, _)| *code)
}

pub fn key_label(usage: u16) -> Option<&'static str> {
    KEYS.iter()
        .find(|(hid, _, _)| *hid == usage)
        .map(|(_, _, name)| *name)
}

pub fn linux_button(code: u16) -> Option<u16> {
    BUTTONS
        .iter()
        .find(|(hid, _, _)| *hid == code)
        .map(|(_, key, _)| *key)
}

pub fn hid_usage(linux_code: u16) -> Option<u16> {
    KEYS.iter()
        .find(|(_, code, _)| *code == linux_code)
        .map(|(usage, _, _)| *usage)
}
