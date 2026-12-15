/// The methods of the object of DirectPlay, in the order of their table.
///
/// The order is the one of DirectPlay 4, the version the game of 1998 was
/// written against: it is the table that CoCreateInstance gives to the
/// game for the class of DirectPlay.
///
/// Each method has the number of arguments it takes, the object itself
/// included.
pub const DIRECTPLAY_METHODS: &[(&str, u32)] = &[
    ("QueryInterface", 3),
    ("AddRef", 1),
    ("Release", 1),
    ("AddPlayerToGroup", 3),
    ("Close", 1),
    ("CreateGroup", 6),
    ("CreatePlayer", 7),
    ("DeletePlayerFromGroup", 3),
    ("DestroyGroup", 2),
    ("DestroyPlayer", 2),
    ("EnumGroupPlayers", 6),
    ("EnumGroups", 5),
    ("EnumPlayers", 5),
    ("EnumSessions", 6),
    ("GetCaps", 3),
    ("GetGroupData", 5),
    ("GetGroupName", 4),
    ("GetMessageCount", 3),
    ("GetPlayerAddress", 4),
    ("GetPlayerCaps", 4),
    ("GetPlayerData", 5),
    ("GetPlayerName", 4),
    ("GetSessionDesc", 3),
    ("Initialize", 2),
    ("Open", 3),
    ("Receive", 6),
    ("Send", 6),
    ("SetGroupData", 5),
    ("SetGroupName", 4),
    ("SetPlayerData", 5),
    ("SetPlayerName", 4),
    ("SetSessionDesc", 3),
    ("AddGroupToGroup", 3),
    ("CreateGroupInGroup", 7),
    ("DeleteGroupFromGroup", 3),
    ("EnumConnections", 5),
    ("EnumGroupsInGroup", 6),
    ("GetGroupConnectionSettings", 5),
    ("InitializeConnection", 3),
    ("SecureOpen", 5),
    ("SendChatMessage", 5),
    ("SetGroupConnectionSettings", 4),
    ("StartSession", 3),
    ("GetGroupFlags", 3),
    ("GetGroupParent", 3),
    ("GetPlayerAccount", 5),
    ("GetPlayerFlags", 3),
    ("GetGroupOwner", 3),
    ("SetGroupOwner", 3),
    ("SendEx", 10),
    ("GetMessageQueue", 6),
    ("CancelMessage", 3),
    ("CancelPriority", 4),
];

/// The methods of the object of the lobby of DirectPlay, in the order of
/// their table.
///
/// The order is the one of the version 2 of the lobby, the one the game
/// asks for with IID_IDirectPlayLobby2A.
///
/// Each method has the number of arguments it takes, the object itself
/// included.
pub const DIRECTPLAYLOBBY_METHODS: &[(&str, u32)] = &[
    ("QueryInterface", 3),
    ("AddRef", 1),
    ("Release", 1),
    ("Connect", 4),
    ("CreateAddress", 7),
    ("EnumAddress", 5),
    ("EnumAddressTypes", 5),
    ("EnumLocalApplications", 4),
    ("GetConnectionSettings", 4),
    ("ReceiveLobbyMessage", 6),
    ("RunApplication", 5),
    ("SendLobbyMessage", 5),
    ("SetConnectionSettings", 4),
    ("SetLobbyMessageEvent", 4),
    ("CreateCompoundAddress", 5),
];
