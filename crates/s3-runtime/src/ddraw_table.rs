/// The methods of the objects of DirectDraw, in the order of their table.
///
/// The order is the one of DirectDraw 1.0, the version the game of 1998
/// was written against: it is the table that DirectDrawCreate and
/// CreateSurface give to the game.
///
/// Each method has the number of arguments it takes, the object itself
/// included.
pub const DIRECTDRAW_METHODS: &[(&str, u32)] = &[
    ("QueryInterface", 3),
    ("AddRef", 1),
    ("Release", 1),
    ("Compact", 1),
    ("CreateClipper", 4),
    ("CreatePalette", 5),
    ("CreateSurface", 4),
    ("DuplicateSurface", 3),
    ("EnumDisplayModes", 5),
    ("EnumSurfaces", 5),
    ("FlipToGDISurface", 1),
    ("GetCaps", 3),
    ("GetDisplayMode", 2),
    ("GetFourCCCodes", 3),
    ("GetGDISurface", 2),
    ("GetMonitorFrequency", 2),
    ("GetScanLine", 2),
    ("GetVerticalBlankStatus", 2),
    ("Initialize", 2),
    ("RestoreDisplayMode", 1),
    ("SetCooperativeLevel", 3),
    ("SetDisplayMode", 6),
    ("WaitForVerticalBlank", 3),
    ("GetAvailableVidMem", 4),
];

/// The methods of a surface, in the order of their table.
pub const SURFACE_METHODS: &[(&str, u32)] = &[
    ("QueryInterface", 3),
    ("AddRef", 1),
    ("Release", 1),
    ("GetCaps", 2),
    ("GetPixelFormat", 2),
    ("SetPalette", 2),
    ("Lock", 5),
    ("Unlock", 4),
    ("Flip", 3),
    ("Blt", 8),
    ("GetClipper", 2),
    ("SetClipper", 2),
    ("GetSurfaceFromDC", 3),
    ("SetSurfaceOnDC", 3),
    ("GetDC", 2),
    ("ReleaseDC", 2),
    ("GetAttachedSurface", 3),
    ("SetAttachedSurface", 3),
    ("GetClipList", 2),
    ("SetClipList", 3),
    ("GetClipBox", 2),
    ("SetClipBox", 2),
];
