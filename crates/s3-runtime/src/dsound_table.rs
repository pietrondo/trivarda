/// The methods of the object of DirectSound, in the order of their
/// table.
///
/// The order is the one of DirectSound 6, the version the game of 1998
/// was written against: it is the table that DirectSoundCreate gives to
/// the game.
///
/// Each method has the number of arguments it takes, the object itself
/// included.
pub const DIRECTSOUND_METHODS: &[(&str, u32)] = &[
    ("QueryInterface", 3),
    ("AddRef", 1),
    ("Release", 1),
    ("CreateSoundBuffer", 4),
    ("GetCaps", 2),
    ("DuplicateSoundBuffer", 3),
    ("SetCooperativeLevel", 3),
    ("Compact", 1),
    ("GetSpeakerConfig", 2),
    ("SetSpeakerConfig", 2),
    ("Initialize", 2),
];

/// The methods of a buffer of sound, in the order of their table.
pub const SOUNDBUFFER_METHODS: &[(&str, u32)] = &[
    ("QueryInterface", 3),
    ("AddRef", 1),
    ("Release", 1),
    ("GetCaps", 2),
    ("GetCurrentPosition", 3),
    ("GetFormat", 4),
    ("GetVolume", 2),
    ("GetPan", 2),
    ("GetFrequency", 2),
    ("GetStatus", 2),
    ("Initialize", 3),
    ("Lock", 8),
    ("Play", 4),
    ("SetCurrentPosition", 2),
    ("SetFormat", 2),
    ("SetVolume", 2),
    ("SetPan", 2),
    ("SetFrequency", 2),
    ("Stop", 1),
    ("Unlock", 5),
    ("Restore", 1),
];
