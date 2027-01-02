//! Port of `utils/constants.js`. Tables are ordered slices because the original relies
//! on JS object order (help output, title lookup, "last match wins" mappings).

/// Address the proxy listens on by default (same as config.yml).
pub const DEFAULT_PROXY_PORT: u16 = 2107;

/// Chat lines Hypixel prints when a match actually begins (after the pre-game lobby).
pub const GAME_START_MESSAGES: &[&str] = &[
    // Singular in Bed Wars Duels ("enemy bed."), plural in regular Bed Wars; prefix matches both.
    "Protect your bed and destroy the enemy bed",
    "Eliminate your opponents!",
    "Gather resources and equipment on your",
];

/// The 16 Minecraft chat colors and their RGB values.
pub const MC_COLORS: &[(&str, [u8; 3])] = &[
    ("§0", [0, 0, 0]),
    ("§1", [0, 0, 170]),
    ("§2", [0, 170, 0]),
    ("§3", [0, 170, 170]),
    ("§4", [170, 0, 0]),
    ("§5", [170, 0, 170]),
    ("§6", [255, 170, 0]),
    ("§7", [170, 170, 170]),
    ("§8", [85, 85, 85]),
    ("§9", [85, 85, 255]),
    ("§a", [85, 255, 85]),
    ("§b", [85, 255, 255]),
    ("§c", [255, 85, 85]),
    ("§d", [255, 85, 255]),
    ("§e", [255, 255, 85]),
    ("§f", [255, 255, 255]),
];

/// Closest chat color by Euclidean RGB distance (first one wins on a tie).
pub fn find_closest_minecraft_color(r: u8, g: u8, b: u8) -> &'static str {
    let mut best = MC_COLORS[0].0;
    let mut best_distance = u32::MAX;
    for (code, [cr, cg, cb]) in MC_COLORS {
        let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2) as u32;
        let distance = d(r, *cr) + d(g, *cg) + d(b, *cb);
        if distance < best_distance {
            best_distance = distance;
            best = code;
        }
    }
    best
}

/// Where a game mode's stats live in the Hypixel player object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameInfo {
    pub api_name: &'static str,
    pub display_name: &'static str,
    /// Sub-mode stat key part: Duels `<prefix>_wins`, Bed Wars `<prefix>_wins_bedwars`,
    /// SkyWars `wins_<prefix>`. Empty for a whole game.
    pub prefix: &'static str,
}

const fn game(api_name: &'static str, display_name: &'static str) -> GameInfo {
    GameInfo {
        api_name,
        display_name,
        prefix: "",
    }
}

const fn sub(api_name: &'static str, display_name: &'static str, prefix: &'static str) -> GameInfo {
    GameInfo {
        api_name,
        display_name,
        prefix,
    }
}

const fn duel(display_name: &'static str, prefix: &'static str) -> GameInfo {
    sub("Duels", display_name, prefix)
}

const fn bw(display_name: &'static str, prefix: &'static str) -> GameInfo {
    sub("Bedwars", display_name, prefix)
}

const fn sw(display_name: &'static str, prefix: &'static str) -> GameInfo {
    sub("SkyWars", display_name, prefix)
}

pub mod duels {
    use super::{GameInfo, duel};

    pub const GENERAL: GameInfo = duel("Duels", "");
    pub const CLASSIC: GameInfo = duel("Classic Duels", "classic_duel");
    pub const BRIDGE: GameInfo = duel("Bridge Duels", "bridge_duel");
    pub const UHC: GameInfo = duel("UHC Duels", "uhc_duel");
    pub const SKYWARS: GameInfo = duel("SkyWars Duels", "sw_duel");
    pub const SUMO: GameInfo = duel("Sumo Duels", "sumo_duel");
    pub const BOW: GameInfo = duel("Bow Duels", "bow_duel");
    pub const COMBO: GameInfo = duel("Combo Duels", "combo_duel");
    pub const OP: GameInfo = duel("OP Duels", "op_duel");
    pub const SPLEEF: GameInfo = duel("Spleef Duels", "spleef_duel");
    pub const BOXING: GameInfo = duel("Boxing Duels", "boxing_duel");
    pub const NDB: GameInfo = duel("NoDebuff Duels", "potion_duel");
    pub const BLITZ: GameInfo = duel("Blitz Duels", "blitz_duel");
    pub const BWRUSH: GameInfo = duel("Bed Rush Duels", "bedwars_two_one_duels_rush");
    pub const BWN: GameInfo = duel("Bed Wars Duels", "bedwars_two_one_duels");
    pub const MEGAWALLS: GameInfo = duel("Mega Walls Duels", "mw_duel");
    pub const MEGAWALLS2: GameInfo = duel("Mega Walls Doubles", "mw_doubles");
    pub const MEGAWALLS4: GameInfo = duel("Mega Walls Teams", "mw_four");
    pub const QUAKE: GameInfo = duel("Quake Duels", "quake_duel");
    pub const PARKOUR: GameInfo = duel("Parkour Duels", "parkour_eight");
    pub const BOW_SPLEEF: GameInfo = duel("Bow Spleef Duels", "bowspleef_duel");
    pub const CLASSIC2: GameInfo = duel("Classic Doubles", "classic_doubles");
    pub const OP2: GameInfo = duel("OP Doubles", "op_doubles");
    pub const UHC2: GameInfo = duel("UHC Doubles", "uhc_doubles");
    pub const UHC4: GameInfo = duel("UHC Teams", "uhc_four");
    pub const UHC_MEETUP: GameInfo = duel("UHC Deathmatch", "uhc_meetup");
    pub const SKYWARS2: GameInfo = duel("SkyWars Doubles", "sw_doubles");
    pub const SKYWARS4: GameInfo = duel("SkyWars Teams", "sw_four");
    pub const BRIDGE2: GameInfo = duel("Bridge Doubles", "bridge_doubles");
    pub const BRIDGE3: GameInfo = duel("Bridge 3v3", "bridge_threes");
    pub const BRIDGE4: GameInfo = duel("Bridge Teams", "bridge_four");
    pub const BRIDGE2222: GameInfo = duel("Bridge 2v2v2v2", "bridge_2v2v2v2");
    pub const BRIDGE3333: GameInfo = duel("Bridge 3v3v3v3", "bridge_3v3v3v3");
    pub const BRIDGE_CTF: GameInfo = duel("Bridge CTF 3v3", "capture_threes");
    pub const ARENA: GameInfo = duel("Duel Arena", "duel_arena");
}

/// User-facing game mode aliases (`/sc <mode>`), in the original order.
pub const GAME_MODES: &[(&str, GameInfo)] = &[
    ("arcade", game("Arcade", "Arcade")),
    ("arena", game("Arena", "Arena Brawl")),
    ("bedwars", game("Bedwars", "Bed Wars")),
    ("bw", game("Bedwars", "Bed Wars")),
    ("bw1", bw("Bed Wars Solo", "eight_one")),
    ("bwsolo", bw("Bed Wars Solo", "eight_one")),
    ("bw2", bw("Bed Wars Doubles", "eight_two")),
    ("bwdoubles", bw("Bed Wars Doubles", "eight_two")),
    ("bw3", bw("Bed Wars 3v3v3v3", "four_three")),
    ("bw3s", bw("Bed Wars 3v3v3v3", "four_three")),
    ("bw4", bw("Bed Wars 4v4v4v4", "four_four")),
    ("bw4s", bw("Bed Wars 4v4v4v4", "four_four")),
    ("bw4v4", bw("Bed Wars 4v4", "two_four")),
    ("rush1", bw("Rush Solo", "eight_one_rush")),
    ("rush2", bw("Rush Doubles", "eight_two_rush")),
    ("rush4", bw("Rush 4v4v4v4", "four_four_rush")),
    ("ultimate1", bw("Ultimate Solo", "eight_one_ultimate")),
    ("ultimate2", bw("Ultimate Doubles", "eight_two_ultimate")),
    ("ultimate4", bw("Ultimate 4v4v4v4", "four_four_ultimate")),
    ("lucky2", bw("Lucky Doubles", "eight_two_lucky")),
    ("lucky4", bw("Lucky 4v4v4v4", "four_four_lucky")),
    ("voidless2", bw("Voidless Doubles", "eight_two_voidless")),
    ("voidless4", bw("Voidless 4v4v4v4", "four_four_voidless")),
    ("armed2", bw("Armed Doubles", "eight_two_armed")),
    ("armed4", bw("Armed 4v4v4v4", "four_four_armed")),
    ("swap2", bw("Swappage Doubles", "eight_two_swap")),
    ("swap4", bw("Swappage 4v4v4v4", "four_four_swap")),
    (
        "underworld2",
        bw("Underworld Doubles", "eight_two_underworld"),
    ),
    (
        "underworld4",
        bw("Underworld 4v4v4v4", "four_four_underworld"),
    ),
    ("castle", bw("Bed Wars Castle", "castle")),
    ("oneblock", bw("One Block", "eight_one_oneblock")),
    ("blitzsg", game("HungerGames", "Blitz SG")),
    ("sg", game("HungerGames", "Blitz SG")),
    ("buildbattle", game("BuildBattle", "Build Battle")),
    ("bb", game("BuildBattle", "Build Battle")),
    ("cvc", game("MCGO", "Cops and Crims")),
    ("crazywalls", game("TrueCombat", "Crazy Walls")),
    ("cw", game("TrueCombat", "Crazy Walls")),
    ("duels", duels::GENERAL),
    ("classic", duels::CLASSIC),
    ("classicduels", duels::CLASSIC),
    ("bridge", duels::BRIDGE),
    ("bridgeduels", duels::BRIDGE),
    ("uhc", duels::UHC),
    ("uhcduels", duels::UHC),
    ("skywarsduels", duels::SKYWARS),
    ("sumo", duels::SUMO),
    ("sumoduels", duels::SUMO),
    ("bow", duels::BOW),
    ("bowduels", duels::BOW),
    ("combo", duels::COMBO),
    ("comboduels", duels::COMBO),
    ("op", duels::OP),
    ("opduels", duels::OP),
    ("op2", duels::OP2),
    ("classic2", duels::CLASSIC2),
    ("uhc2", duels::UHC2),
    ("uhc4", duels::UHC4),
    ("uhcmeetup", duels::UHC_MEETUP),
    ("swduels", duels::SKYWARS),
    ("swduels2", duels::SKYWARS2),
    ("swduels4", duels::SKYWARS4),
    ("bridge2", duels::BRIDGE2),
    ("bridge3", duels::BRIDGE3),
    ("bridge4", duels::BRIDGE4),
    ("bridge2222", duels::BRIDGE2222),
    ("bridge3333", duels::BRIDGE3333),
    ("bridgectf", duels::BRIDGE_CTF),
    ("boxing", duels::BOXING),
    ("ndb", duels::NDB),
    ("nodebuff", duels::NDB),
    ("blitz", duels::BLITZ),
    ("blitzduels", duels::BLITZ),
    ("mwd", duels::MEGAWALLS),
    ("mwduels", duels::MEGAWALLS),
    ("mwduels2", duels::MEGAWALLS2),
    ("mwduels4", duels::MEGAWALLS4),
    ("quakeduels", duels::QUAKE),
    ("spleef", duels::SPLEEF),
    ("bowspleef", duels::BOW_SPLEEF),
    ("parkour", duels::PARKOUR),
    ("duelarena", duels::ARENA),
    ("bwduel", duels::BWN),
    ("bwd", duels::BWN),
    ("bedrush", duels::BWRUSH),
    ("bwr", duels::BWRUSH),
    ("megawalls", game("Walls3", "Mega Walls")),
    ("mw", game("Walls3", "Mega Walls")),
    ("murder", game("MurderMystery", "Murder Mystery")),
    ("mm", game("MurderMystery", "Murder Mystery")),
    ("paintball", game("Paintball", "Paintball")),
    ("pit", game("Pit", "The Pit")),
    ("quake", game("Quake", "Quake")),
    ("quakecraft", game("Quake", "Quake")),
    ("skyclash", game("SkyClash", "SkyClash")),
    ("skywars", game("SkyWars", "SkyWars")),
    ("sw", game("SkyWars", "SkyWars")),
    ("swsolo", sw("SkyWars Solo", "solo")),
    ("swsoloinsane", sw("SkyWars Solo", "solo")),
    ("swteams", sw("SkyWars Teams", "team")),
    ("swteamsinsane", sw("SkyWars Teams", "team")),
    ("smash", game("SuperSmash", "Smash Heroes")),
    ("speeduhc", game("SpeedUHC", "Speed UHC")),
    ("tnt", game("TNTGames", "TNT Games")),
    ("tkr", game("GingerBread", "Turbo Kart Racers")),
    ("turbokartracers", game("GingerBread", "Turbo Kart Racers")),
    ("uhcchampions", game("UHC", "UHC Champions")),
    ("vampirez", game("VampireZ", "VampireZ")),
    ("walls", game("Walls", "Walls")),
    ("warlords", game("Battleground", "Warlords")),
    ("wool", game("WoolGames", "Wool Wars")),
    ("woolwars", game("WoolGames", "Wool Wars")),
];

/// Looks up a game mode alias (exact, case-sensitive like the JS object).
pub fn game_mode(alias: &str) -> Option<&'static GameInfo> {
    GAME_MODES.iter().find(|(k, _)| *k == alias).map(|(_, g)| g)
}

/// `/q <alias>` shortcuts: (alias, display name, command). An alias that is also a
/// `/sc` mode names the same mode, so `/daily` can tell the sub-mode from a `/q`.
pub const QUICK_QUEUE: &[(&str, &str, &str)] = &[
    ("bw1", "Bed Wars Solo", "/play bedwars_eight_one"),
    ("bwsolo", "Bed Wars Solo", "/play bedwars_eight_one"),
    ("bw2", "Bed Wars Doubles", "/play bedwars_eight_two"),
    ("bwdoubles", "Bed Wars Doubles", "/play bedwars_eight_two"),
    ("bw3", "Bed Wars 3v3v3v3", "/play bedwars_four_three"),
    ("bw3s", "Bed Wars 3v3v3v3", "/play bedwars_four_three"),
    ("bw4", "Bed Wars 4v4v4v4", "/play bedwars_four_four"),
    ("bw4s", "Bed Wars 4v4v4v4", "/play bedwars_four_four"),
    ("bw4v4", "Bed Wars 4v4", "/play bedwars_two_four"),
    ("rush1", "Rush Solo", "/play bedwars_eight_one_rush"),
    ("rush2", "Rush Doubles", "/play bedwars_eight_two_rush"),
    ("rush4", "Rush 4v4v4v4", "/play bedwars_four_four_rush"),
    (
        "ultimate1",
        "Ultimate Solo",
        "/play bedwars_eight_one_ultimate",
    ),
    (
        "ultimate2",
        "Ultimate Doubles",
        "/play bedwars_eight_two_ultimate",
    ),
    (
        "ultimate4",
        "Ultimate 4v4v4v4",
        "/play bedwars_four_four_ultimate",
    ),
    ("lucky2", "Lucky Doubles", "/play bedwars_eight_two_lucky"),
    ("lucky4", "Lucky 4v4v4v4", "/play bedwars_four_four_lucky"),
    (
        "voidless2",
        "Voidless Doubles",
        "/play bedwars_eight_two_voidless",
    ),
    (
        "voidless4",
        "Voidless 4v4v4v4",
        "/play bedwars_four_four_voidless",
    ),
    ("armed2", "Armed Doubles", "/play bedwars_eight_two_armed"),
    ("armed4", "Armed 4v4v4v4", "/play bedwars_four_four_armed"),
    ("swap2", "Swappage Doubles", "/play bedwars_eight_two_swap"),
    ("swap4", "Swappage 4v4v4v4", "/play bedwars_four_four_swap"),
    (
        "underworld2",
        "Underworld Doubles",
        "/play bedwars_eight_two_underworld",
    ),
    (
        "underworld4",
        "Underworld 4v4v4v4",
        "/play bedwars_four_four_underworld",
    ),
    ("castle", "Bed Wars Castle", "/play bedwars_castle"),
    ("oneblock", "One Block", "/play bedwars_eight_one_oneblock"),
    ("bwpractice", "Bed Wars Practice", "/play bedwars_practice"),
    ("swsolo", "SkyWars Solo Normal", "/play solo_normal"),
    ("swsoloinsane", "SkyWars Solo Insane", "/play solo_insane"),
    ("swteams", "SkyWars Teams Normal", "/play teams_normal"),
    (
        "swteamsinsane",
        "SkyWars Teams Insane",
        "/play teams_insane",
    ),
    ("megasolo", "Mega SkyWars", "/play mega_normal"),
    ("megadoubles", "Mega SkyWars Doubles", "/play mega_doubles"),
    ("ranked", "Ranked SkyWars", "/play ranked_normal"),
    (
        "swlucky",
        "SkyWars Lucky Block (Solo)",
        "/play solo_insane_lucky",
    ),
    ("swrush", "SkyWars Rush (Solo)", "/play solo_insane_rush"),
    (
        "swtnt",
        "SkyWars TNT Madness (Solo)",
        "/play solo_insane_tnt_madness",
    ),
    (
        "slimesolo",
        "SkyWars Slime (Solo)",
        "/play solo_insane_slime",
    ),
    (
        "slime2",
        "SkyWars Slime (Teams)",
        "/play teams_insane_slime",
    ),
    (
        "labhunters",
        "SkyWars Laboratory (Hunters vs. Beasts)",
        "/play solo_insane_hunters_vs_beasts",
    ),
    (
        "labblizzard",
        "SkyWars Laboratory (Blizzard)",
        "/play solo_insane_blizzard",
    ),
    (
        "labkill",
        "SkyWars Laboratory (Kill by Color)",
        "/play solo_insane_kill_by_color",
    ),
    (
        "lablava",
        "SkyWars Laboratory (Floor is Lava)",
        "/play solo_insane_floor_is_lava",
    ),
    ("classic", "Classic Duels", "/play duels_classic_duel"),
    ("classic2", "Classic Doubles", "/play duels_classic_doubles"),
    ("bow", "Bow Duels", "/play duels_bow_duel"),
    ("op", "OP Duels", "/play duels_op_duel"),
    ("op2", "OP Doubles", "/play duels_op_doubles"),
    ("uhc", "UHC Duels", "/play duels_uhc_duel"),
    ("uhc2", "UHC Doubles", "/play duels_uhc_doubles"),
    ("uhc4", "UHC Teams", "/play duels_uhc_four"),
    ("uhcmeetup", "UHC Deathmatch", "/play duels_uhc_meetup"),
    ("swduels", "SkyWars Duels", "/play duels_sw_duel"),
    ("swduels2", "SkyWars Doubles", "/play duels_sw_doubles"),
    ("swduels4", "SkyWars Teams (Duels)", "/play duels_sw_four"),
    ("sumo", "Sumo Duels", "/play duels_sumo_duel"),
    ("bridge", "Bridge Duels", "/play duels_bridge_duel"),
    ("bridge2", "Bridge Doubles", "/play duels_bridge_doubles"),
    ("bridge3", "Bridge 3v3", "/play duels_bridge_threes"),
    ("bridge4", "Bridge Teams", "/play duels_bridge_four"),
    ("bridge2222", "Bridge 2v2v2v2", "/play duels_bridge_2v2v2v2"),
    ("bridge3333", "Bridge 3v3v3v3", "/play duels_bridge_3v3v3v3"),
    ("bridgectf", "Bridge CTF 3v3", "/play duels_capture_threes"),
    ("combo", "Combo Duels", "/play duels_combo_duel"),
    ("boxing", "Boxing Duels", "/play duels_boxing_duel"),
    ("ndb", "NoDebuff Duels", "/play duels_potion_duel"),
    ("nodebuff", "NoDebuff Duels", "/play duels_potion_duel"),
    ("blitz", "Blitz Duels", "/play duels_blitz_duel"),
    ("blitzduels", "Blitz Duels", "/play duels_blitz_duel"),
    ("mwd", "Mega Walls Duels", "/play duels_mw_duel"),
    ("mwduels", "Mega Walls Duels", "/play duels_mw_duel"),
    ("mwduels2", "Mega Walls Doubles", "/play duels_mw_doubles"),
    ("mwduels4", "Mega Walls Teams", "/play duels_mw_four"),
    ("quakeduels", "Quake Duels", "/play duels_quake_duel"),
    ("spleef", "Spleef Duels", "/play duels_spleef_duel"),
    (
        "bowspleef",
        "Bow Spleef Duels",
        "/play duels_bowspleef_duel",
    ),
    ("parkour", "Parkour Duels", "/play duels_parkour_eight"),
    ("duelarena", "Duel Arena", "/play duels_duel_arena"),
    ("bwduel", "Bed Wars Duels", "/play bedwars_two_one_duels"),
    ("bwd", "Bed Wars Duels", "/play bedwars_two_one_duels"),
    (
        "bedrush",
        "Bed Rush Duels",
        "/play bedwars_two_one_duels_rush",
    ),
    ("bwr", "Bed Rush Duels", "/play bedwars_two_one_duels_rush"),
    ("mm", "Murder Mystery Classic", "/play murder_classic"),
    ("murder", "Murder Mystery Classic", "/play murder_classic"),
    (
        "mmdouble",
        "Murder Mystery Double Up",
        "/play murder_double_up",
    ),
    (
        "assassins",
        "Murder Mystery Assassins",
        "/play murder_assassins",
    ),
    (
        "infection",
        "Murder Mystery Infection",
        "/play murder_infection",
    ),
    ("bb", "Build Battle Solo", "/play build_battle_solo_normal"),
    (
        "buildbattle",
        "Build Battle Solo",
        "/play build_battle_solo_normal",
    ),
    (
        "bbteams",
        "Build Battle Teams",
        "/play build_battle_teams_normal",
    ),
    (
        "buildbattleteams",
        "Build Battle Teams",
        "/play build_battle_teams_normal",
    ),
    ("bbpro", "Build Battle Pro", "/play build_battle_solo_pro"),
    (
        "buildbattlepro",
        "Build Battle Pro",
        "/play build_battle_solo_pro",
    ),
    (
        "bb114",
        "Build Battle Solo (1.14+)",
        "/play build_battle_solo_normal_latest",
    ),
    (
        "buildbattlesolo114",
        "Build Battle Solo (1.14+)",
        "/play build_battle_solo_normal_latest",
    ),
    (
        "gtb",
        "Guess The Build",
        "/play build_battle_guess_the_build",
    ),
    (
        "speedbuilders",
        "Speed Builders",
        "/play build_battle_speed_builders",
    ),
    ("blitzsg", "Blitz Solo", "/play blitz_solo_normal"),
    ("blitzteams", "Blitz Teams", "/play blitz_teams_normal"),
    ("mw", "Mega Walls", "/play mw_standard"),
    ("wool", "Wool Wars", "/play wool_wool_wars_two_four"),
    ("woolwars", "Wool Wars", "/play wool_wool_wars_two_four"),
    ("sheepwars", "Sheep Wars", "/play wool_sheep_wars_two_six"),
    (
        "ctw",
        "Capture the Wool",
        "/play wool_capture_the_wool_two_twenty",
    ),
    ("tnt", "TNT Run", "/play tnt_tntrun"),
    ("tntrun", "TNT Run", "/play tnt_tntrun"),
    ("pvprun", "PVP Run", "/play tnt_pvprun"),
    ("tntag", "TNT Tag", "/play tnt_tntag"),
    ("tntwizards", "TNT Wizards", "/play tnt_capture"),
    ("tntbowspleef", "TNT Bow Spleef", "/play tnt_bowspleef"),
    ("quake", "Quakecraft (Solo)", "/play quake_solo"),
    ("quakesolo", "Quakecraft (Solo)", "/play quake_solo"),
    ("quaketeams", "Quakecraft (Teams)", "/play quake_teams"),
    ("cvc", "Cops and Crims", "/play mcgo"),
    ("pit", "The Pit", "/play pit"),
    ("tkr", "Turbo Kart Racers", "/play tkr"),
    ("vampirez", "VampireZ", "/play vampirez"),
    ("walls", "The Walls", "/play walls"),
    ("uhcevents", "UHC Events Mode", "/play uhc_events"),
    ("skyblock", "SkyBlock", "/play sb"),
    ("hole", "Hole in the Wall", "/play arcade_hole_in_the_wall"),
    ("hypixelsays", "Hypixel Says", "/play arcade_simon_says"),
    ("miniwalls", "Mini Walls", "/play arcade_mini_walls"),
    ("pixelparty", "Pixel Party", "/play arcade_pixel_party"),
    (
        "pixelpainters",
        "Pixel Painters",
        "/play arcade_pixel_painters",
    ),
    ("throwout", "Throw Out", "/play arcade_throw_out"),
    (
        "hideprop",
        "Hide and Seek (Prop Hunt)",
        "/play arcade_hide_and_seek_prop_hunt",
    ),
    (
        "hideparty",
        "Hide and Seek (Party Pooper)",
        "/play arcade_hide_and_seek_party_pooper",
    ),
    (
        "zombiesd",
        "Zombies (Dead End)",
        "/play arcade_zombies_dead_end",
    ),
    (
        "zombiesb",
        "Zombies (Bad Blood)",
        "/play arcade_zombies_bad_blood",
    ),
    (
        "zombiesa",
        "Zombies (Alien Arcadium)",
        "/play arcade_zombies_alien_arcadium",
    ),
    (
        "zombiesp",
        "Zombies (Prison)",
        "/play arcade_zombies_prison",
    ),
    ("scuba", "Scuba Simulator", "/play arcade_scuba_simulator"),
    (
        "halloween",
        "Halloween Simulator",
        "/play arcade_halloween_simulator",
    ),
    ("santa", "Santa Simulator", "/play arcade_santa_simulator"),
    ("santasays", "Santa Says", "/play arcade_santa_says"),
];

/// A Duels title tier: wins needed for division I, number of divisions, wins per division.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Division {
    /// As Hypixel writes it.
    pub name: &'static str,
    pub wins: u32,
    pub levels: u32,
    pub step: u32,
    /// Color, and bold from Legend up.
    pub color: &'static str,
}

/// Duels title tiers, lowest first (the title lookup depends on this order).
pub const DUELS_DIVISIONS: &[Division] = &[
    Division {
        name: "Rookie",
        wins: 50,
        levels: 5,
        step: 10,
        color: "§7",
    },
    Division {
        name: "Iron",
        wins: 100,
        levels: 5,
        step: 30,
        color: "§f",
    },
    Division {
        name: "Gold",
        wins: 250,
        levels: 5,
        step: 50,
        color: "§6",
    },
    Division {
        name: "Diamond",
        wins: 500,
        levels: 5,
        step: 100,
        color: "§3",
    },
    Division {
        name: "Master",
        wins: 1000,
        levels: 5,
        step: 200,
        color: "§2",
    },
    Division {
        name: "Legend",
        wins: 2000,
        levels: 5,
        step: 600,
        color: "§4§l",
    },
    Division {
        name: "Grandmaster",
        wins: 5000,
        levels: 5,
        step: 1000,
        color: "§e§l",
    },
    Division {
        name: "Godlike",
        wins: 10000,
        levels: 5,
        step: 3000,
        color: "§5§l",
    },
    Division {
        name: "CELESTIAL",
        wins: 25000,
        levels: 5,
        step: 5000,
        color: "§b§l",
    },
    Division {
        name: "DIVINE",
        wins: 50000,
        levels: 5,
        step: 10000,
        color: "§d§l",
    },
    Division {
        name: "ASCENDED",
        wins: 100000,
        levels: 50,
        step: 10000,
        color: "§c§l",
    },
];

/// `/playercount <mode>` names to `/counts` DUELS mode keys.
pub const DUELS_PLAYER_COUNTS: &[(&str, &str)] = &[
    ("bed wars duel", "BEDWARS_TWO_ONE_DUELS"),
    ("bed wars", "BEDWARS_TWO_ONE_DUELS"),
    ("bw", "BEDWARS_TWO_ONE_DUELS"),
    ("bed rush duel", "BEDWARS_TWO_ONE_DUELS_RUSH"),
    ("bed rush", "BEDWARS_TWO_ONE_DUELS_RUSH"),
    ("blitz duel", "DUELS_BLITZ_DUEL"),
    ("blitz", "DUELS_BLITZ_DUEL"),
    ("bow duel", "DUELS_BOW_DUEL"),
    ("bow", "DUELS_BOW_DUEL"),
    ("bow spleef duel", "DUELS_BOWSPLEEF_DUEL"),
    ("bow spleef", "DUELS_BOWSPLEEF_DUEL"),
    ("boxing duel", "DUELS_BOXING_DUEL"),
    ("boxing", "DUELS_BOXING_DUEL"),
    ("bridge duel", "DUELS_BRIDGE_DUEL"),
    ("bridge", "DUELS_BRIDGE_DUEL"),
    ("classic duel", "DUELS_CLASSIC_DUEL"),
    ("classic", "DUELS_CLASSIC_DUEL"),
    ("combo duel", "DUELS_COMBO_DUEL"),
    ("combo", "DUELS_COMBO_DUEL"),
    ("mega walls duel", "DUELS_MW_DUEL"),
    ("mw", "DUELS_MW_DUEL"),
    ("nodebuff duel", "DUELS_POTION_DUEL"),
    ("nodebuff", "DUELS_POTION_DUEL"),
    ("potion", "DUELS_POTION_DUEL"),
    ("ndb", "DUELS_POTION_DUEL"),
    ("op duel", "DUELS_OP_DUEL"),
    ("op", "DUELS_OP_DUEL"),
    ("quake duel", "DUELS_QUAKE_DUEL"),
    ("quake", "DUELS_QUAKE_DUEL"),
    ("skywars duel", "DUELS_SW_DUEL"),
    ("sw", "DUELS_SW_DUEL"),
    ("spleef duel", "DUELS_SPLEEF_DUEL"),
    ("spleef", "DUELS_SPLEEF_DUEL"),
    ("sumo duel", "DUELS_SUMO_DUEL"),
    ("sumo", "DUELS_SUMO_DUEL"),
    ("uhc duel", "DUELS_UHC_DUEL"),
    ("uhc", "DUELS_UHC_DUEL"),
    ("bridge doubles", "DUELS_BRIDGE_DOUBLES"),
    ("bridge 3v3", "DUELS_BRIDGE_THREES"),
    ("bridge teams", "DUELS_BRIDGE_FOUR"),
    ("classic doubles", "DUELS_CLASSIC_DOUBLES"),
    ("op doubles", "DUELS_OP_DOUBLES"),
    ("skywars doubles", "DUELS_SW_DOUBLES"),
    ("uhc teams", "DUELS_UHC_FOUR"),
    ("duel arena", "DUELS_DUEL_ARENA"),
    ("arena", "DUELS_DUEL_ARENA"),
    ("parkour duels", "DUELS_PARKOUR_EIGHT"),
    ("parkour", "DUELS_PARKOUR_EIGHT"),
    ("uhc deathmatch", "DUELS_UHC_MEETUP"),
    ("meetup", "DUELS_UHC_MEETUP"),
];

/// Duels sub-mode display names to their stat key prefix (`/spread`).
pub const DUELS_STATS: &[(&str, &str)] = &[
    ("Bed Wars Duel", "bedwars_two_one_duels"),
    ("Bed Rush Duel", "bedwars_two_one_duels_rush"),
    ("Blitz Duel", "blitz_duel"),
    ("Bow Duel", "bow_duel"),
    ("Bow Spleef Duel", "bowspleef_duel"),
    ("Boxing Duel", "boxing_duel"),
    ("Bridge Duel", "bridge_duel"),
    ("Classic Duel", "classic_duel"),
    ("Combo Duel", "combo_duel"),
    ("Mega Walls Duel", "mw_duel"),
    ("NoDebuff Duel", "potion_duel"),
    ("OP Duel", "op_duel"),
    ("Quake Duel", "quake_duel"),
    ("SkyWars Duel", "sw_duel"),
    ("Spleef Duel", "spleef_duel"),
    ("Sumo Duel", "sumo_duel"),
    ("UHC Duel", "uhc_duel"),
    ("Bridge Doubles", "bridge_doubles"),
    ("Bridge 3v3", "bridge_threes"),
    ("Bridge Teams", "bridge_four"),
    ("Classic Doubles", "classic_doubles"),
    ("OP Doubles", "op_doubles"),
    ("SkyWars Doubles", "sw_doubles"),
    ("UHC Teams", "uhc_four"),
    ("Duel Arena", "duel_arena"),
    ("Parkour Duels", "parkour_eight"),
    ("UHC Deathmatch", "uhc_meetup"),
    ("Bridge 2v2v2v2", "bridge_2v2v2v2"),
    ("Bridge 3v3v3v3", "bridge_3v3v3v3"),
    ("Bridge CTF 3v3", "capture_threes"),
    ("Mega Walls Doubles", "mw_doubles"),
    ("Mega Walls Teams", "mw_four"),
    ("SkyWars Teams", "sw_four"),
];

/// A game with its own Duels title; the wins of all its modes count towards it.
#[derive(Debug, PartialEq)]
pub struct DuelsTitleMode {
    /// As Hypixel writes it in the title, except `Overall`, which has no name there.
    pub name: &'static str,
    pub stats: &'static [&'static str],
    /// How many wins a tier takes, relative to [`DUELS_DIVISIONS`].
    pub scale: f64,
    /// Item id and damage in the `/divisions` menu.
    pub item: (i16, i16),
}

const fn title_mode(
    name: &'static str,
    stats: &'static [&'static str],
    scale: f64,
    item: (i16, i16),
) -> DuelsTitleMode {
    DuelsTitleMode {
        name,
        stats,
        scale,
        item,
    }
}

pub const OVERALL: &str = "Overall";

#[rustfmt::skip]
pub const DUELS_TITLE_MODES: &[DuelsTitleMode] = &[
    title_mode(OVERALL, &["wins"], 2.0, (399, 0)),
    title_mode("Bed Wars", &["bedwars_two_one_duels_wins", "bedwars_two_one_duels_rush_wins"], 1.0, (355, 0)),
    title_mode("Blitz", &["blitz_duel_wins"], 1.0, (276, 0)),
    title_mode("Bow", &["bow_duel_wins"], 1.0, (261, 0)),
    title_mode("Boxing", &["boxing_duel_wins"], 0.5, (350, 0)),
    title_mode("Bridge", &["bridge_duel_wins", "bridge_doubles_wins", "bridge_threes_wins", "bridge_four_wins",
        "bridge_2v2v2v2_wins", "bridge_3v3v3v3_wins", "capture_threes_wins"], 0.5, (159, 11)),
    title_mode("Classic", &["classic_duel_wins", "classic_doubles_wins"], 1.0, (346, 0)),
    title_mode("Combo", &["combo_duel_wins"], 1.0, (353, 0)),
    title_mode("Duel Arena", &["duel_arena_wins"], 1.0, (267, 0)),
    title_mode("Mega Walls", &["mw_duel_wins", "mw_doubles_wins", "mw_four_wins"], 0.5, (88, 0)),
    title_mode("NoDebuff", &["potion_duel_wins"], 0.5, (373, 16421)),
    title_mode("OP", &["op_duel_wins", "op_doubles_wins"], 1.0, (311, 0)),
    title_mode("Parkour", &["parkour_eight_wins"], 0.5, (288, 0)),
    title_mode("Quakecraft", &["quake_duel_wins"], 1.0, (401, 0)),
    title_mode("SkyWars", &["sw_duel_wins", "sw_doubles_wins", "sw_four_wins"], 1.0, (381, 0)),
    title_mode("Spleef", &["spleef_duel_wins", "bowspleef_duel_wins"], 1.0, (277, 0)),
    title_mode("Sumo", &["sumo_duel_wins"], 1.0, (341, 0)),
    title_mode("UHC", &["uhc_duel_wins", "uhc_doubles_wins", "uhc_four_wins", "uhc_meetup_wins"], 1.0, (322, 0)),
];

/// A player's Duels title in one game.
#[derive(Debug, Clone, PartialEq)]
pub struct DuelsTitle {
    pub mode: &'static DuelsTitleMode,
    pub division: &'static Division,
    /// 1 is the first level, which Hypixel writes without a numeral.
    pub level: u32,
    pub wins: f64,
}

impl DuelsTitle {
    /// `None` below Rookie.
    pub fn new(mode: &'static DuelsTitleMode, wins: f64) -> Option<Self> {
        let scaled = wins / mode.scale;
        let division = DUELS_DIVISIONS
            .iter()
            .rfind(|d| scaled >= f64::from(d.wins))?;
        let level = ((scaled - f64::from(division.wins)) / f64::from(division.step)) as u32 + 1;
        Some(Self {
            mode,
            division,
            level: level.min(division.levels),
            wins,
        })
    }

    /// `§b§lCELESTIAL III`, without the game.
    pub fn tier(&self) -> String {
        let Division { name, color, .. } = self.division;
        match self.level {
            1 => format!("{color}{name}"),
            n => format!("{color}{name} {}", roman(n)),
        }
    }

    /// `§b§lBlitz CELESTIAL III`, as Hypixel shows it.
    pub fn full(&self) -> String {
        let color = self.division.color;
        let tier = self.tier();
        match self.mode.name {
            OVERALL => tier,
            mode => format!("{color}{mode} {}", &tier[color.len()..]),
        }
    }
}

/// 1..=50 as a Roman numeral.
fn roman(mut n: u32) -> String {
    let mut out = String::new();
    for (value, digits) in [
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while n >= value {
            out.push_str(digits);
            n -= value;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bed_wars_start_message_matches_duels_and_normal() {
        // Regular Bed Wars says "beds.", Bed Wars Duels says "bed." — both must trigger.
        for banner in [
            "Protect your bed and destroy the enemy beds.",
            "Protect your bed and destroy the enemy bed.",
        ] {
            assert!(
                GAME_START_MESSAGES.iter().any(|m| banner.contains(m)),
                "no start message matched {banner:?}"
            );
        }
    }

    #[test]
    fn aliases_are_unique() {
        let mut seen = std::collections::HashSet::new();
        assert!(GAME_MODES.iter().all(|(a, _)| seen.insert(*a)));
        let mut seen = std::collections::HashSet::new();
        assert!(QUICK_QUEUE.iter().all(|(a, _, _)| seen.insert(*a)));
    }

    #[test]
    fn q_and_sc_aliases_name_the_same_sub_mode() {
        for (alias, _, command) in QUICK_QUEUE {
            let Some(game) = game_mode(alias).filter(|g| !g.prefix.is_empty()) else {
                continue;
            };
            let id = command.trim_start_matches("/play ");
            let ok = match game.api_name {
                "Duels" => id.trim_start_matches("duels_") == game.prefix,
                "Bedwars" => id == format!("bedwars_{}", game.prefix),
                _ => id.contains(game.prefix),
            };
            assert!(
                ok,
                "/q {alias} ({command}) is not /sc {alias} ({})",
                game.prefix
            );
        }
    }

    #[test]
    fn closest_color() {
        assert_eq!(find_closest_minecraft_color(250, 250, 250), "§f");
        assert_eq!(find_closest_minecraft_color(10, 0, 160), "§1");
    }

    #[test]
    fn duels_titles() {
        // Real players: their wins and the title Hypixel (or Statsify) showed for them.
        for (mode, wins, expected) in [
            ("Overall", 151_746.0, "§d§lDIVINE III"),
            ("Overall", 20_957.0, "§5§lGodlike"),
            ("Classic", 50_000.0, "§d§lClassic DIVINE"),
            ("Blitz", 35_585.0, "§b§lBlitz CELESTIAL III"),
            ("Bridge", 4_245.0, "§e§lBridge Grandmaster IV"),
            ("Boxing", 673.0, "§2Boxing Master II"),
            ("Bed Wars", 3_948.0, "§4§lBed Wars Legend IV"),
            ("NoDebuff", 146.0, "§6NoDebuff Gold"),
            ("Sumo", 149_306.0, "§c§lSumo ASCENDED V"),
            ("Sumo", 10_000_000.0, "§c§lSumo ASCENDED L"),
        ] {
            let mode = DUELS_TITLE_MODES.iter().find(|m| m.name == mode).unwrap();
            assert_eq!(DuelsTitle::new(mode, wins).unwrap().full(), expected);
        }
        assert_eq!(DuelsTitle::new(&DUELS_TITLE_MODES[0], 99.0), None);
        assert_eq!([roman(4), roman(19), roman(48)], ["IV", "XIX", "XLVIII"]);
    }
}
