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
///
/// The order is the one of IDirectDrawSurface, the first interface of
/// a surface, with the arguments of every method, the surface itself
/// included. The game calls the surface by the place of its method in
/// this table: GetSurfaceDesc is the 23rd, at 88 bytes.
pub const SURFACE_METHODS: &[(&str, u32)] = &[
    ("QueryInterface", 3),
    ("AddRef", 1),
    ("Release", 1),
    ("AddAttachedSurface", 2),
    ("AddOverlayDirtyRect", 2),
    ("Blt", 6),
    ("BltBatch", 4),
    ("BltFast", 6),
    ("DeleteAttachedSurface", 3),
    ("EnumAttachedSurfaces", 3),
    ("EnumOverlayZOrders", 4),
    ("Flip", 3),
    ("GetAttachedSurface", 3),
    ("GetBltStatus", 2),
    ("GetCaps", 2),
    ("GetClipper", 2),
    ("GetColorKey", 3),
    ("GetDC", 2),
    ("GetFlipStatus", 2),
    ("GetOverlayPosition", 3),
    ("GetPalette", 2),
    ("GetPixelFormat", 2),
    ("GetSurfaceDesc", 2),
    ("Initialize", 3),
    ("IsLost", 1),
    ("Lock", 5),
    ("ReleaseDC", 2),
    ("Restore", 1),
    ("SetClipper", 2),
    ("SetColorKey", 3),
    ("SetOverlayPosition", 3),
    ("SetPalette", 2),
    ("Unlock", 2),
    ("UpdateOverlay", 6),
    ("UpdateOverlayDisplay", 2),
    ("UpdateOverlayZOrder", 3),
];
