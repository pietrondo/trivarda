/// The methods of the object of DirectInput, in the order of their
/// table.
///
/// The order is the one of DirectInput 3, the version the game asks for
/// with DirectInputCreateA: it is the table that the call gives back.
///
/// Each method has the number of arguments it takes, the object itself
/// included.
pub const DIRECTINPUT_METHODS: &[(&str, u32)] = &[
    ("QueryInterface", 3),
    ("AddRef", 1),
    ("Release", 1),
    ("CreateDevice", 4),
    ("EnumDevices", 5),
    ("GetDeviceStatus", 2),
    ("RunControlPanel", 3),
    ("Initialize", 3),
];

/// The methods of a device of DirectInput, in the order of their table.
///
/// The order is the one of DirectInput 5, the version the game of 1998
/// was written against: it is the table that CreateDevice gives back.
pub const DIRECTINPUTDEVICE_METHODS: &[(&str, u32)] = &[
    ("QueryInterface", 3),
    ("AddRef", 1),
    ("Release", 1),
    ("GetCapabilities", 2),
    ("EnumObjects", 4),
    ("GetProperty", 3),
    ("SetProperty", 3),
    ("Acquire", 1),
    ("Unacquire", 1),
    ("GetDeviceState", 3),
    ("GetDeviceData", 5),
    ("SetDataFormat", 2),
    ("SetEventNotification", 2),
    ("SetCooperativeLevel", 3),
    ("GetObjectInfo", 4),
    ("GetDeviceInfo", 2),
    ("RunControlPanel", 3),
    ("Initialize", 4),
];
