//! `/jsettings` (or `/jagprox settings`): config.yml as an in-game chest menu. Left
//! click steps a setting forward, right click back, shift-click resets it. The
//! bottom row opens pages for your lists (aliases, nicknames, alerts, …). The window
//! only exists on the player's client, so none of its packets reach Hypixel.

use mcproto::buf::{Read, Write};
use mcproto::world::id::{SET_SLOT, WINDOW_ITEMS};
use serde_json::{Value, json};

use super::ProxyEvent;
use super::commands::{self, save};
use super::session::Session;

/// Serverbound packets of our window, dropped before they reach Hypixel.
pub const CLOSE_WINDOW: i32 = 0x0D;
pub const CLICK_WINDOW: i32 = 0x0E;
const OPEN_WINDOW: i32 = 0x2D;
const CLOSE_WINDOW_CB: i32 = 0x2E;

/// Vanilla-style servers number their windows 1..=100, so ours never collides.
const WINDOW: u8 = 127;
pub const SIZE: i16 = 54;
pub const CLOSE_SLOT: i16 = 49;
const CUSTOM_GG_SLOT: i16 = 12;
/// `/ac ` plus the message must fit Hypixel's 100-character chat limit.
const MAX_GG_LEN: usize = 96;
/// List pages: entries fill the first five rows, the last is navigation.
const PER_PAGE: usize = 45;
const BACK_SLOT: i16 = 45;
const PREV_SLOT: i16 = 48;
const ADD_SLOT: i16 = 49;
const NEXT_SLOT: i16 = 50;
const LIST_CLOSE_SLOT: i16 = 53;

enum Values {
    Bool,
    Millis(&'static [i64]),
    Text(&'static [&'static str]),
    /// A threshold where 0 means off.
    Limit(&'static [i64]),
    /// Presets for a list-valued setting: (label, the keys it writes as a JSON array).
    Ranks(&'static [(&'static str, &'static [&'static str])]),
}

/// `/jsettings` presets for `auto_dodge.ranks`: escalating network ranks to dodge in a
/// Duels prequeue. config.yml can still hold any other combination.
const DODGE_RANK_PRESETS: &[(&str, &[&str])] = &[
    ("Off", &[]),
    ("MVP++", &["mvppp"]),
    ("MVP++ & YT", &["mvppp", "yt"]),
    ("MVP+ and up", &["mvp", "mvppp", "yt"]),
    ("VIP and up", &["vip", "mvp", "mvppp", "yt"]),
    ("Everyone", &["non", "vip", "mvp", "mvppp", "yt"]),
];

struct Setting {
    slot: i16,
    /// Key in config.yml, then an optional sub-key.
    path: &'static [&'static str],
    name: &'static str,
    about: &'static str,
    item: i16,
    values: Values,
    /// Index into the values of the default, for shift-click.
    default: usize,
}

const fn toggle(
    slot: i16,
    path: &'static [&'static str],
    name: &'static str,
    about: &'static str,
    item: i16,
    on: bool,
) -> Setting {
    Setting {
        slot,
        path,
        name,
        about,
        item,
        values: Values::Bool,
        default: on as usize,
    }
}

const fn choice(
    slot: i16,
    path: &'static [&'static str],
    name: &'static str,
    about: &'static str,
    item: i16,
    values: Values,
    default: usize,
) -> Setting {
    Setting {
        slot,
        path,
        name,
        about,
        item,
        values,
        default,
    }
}

const SETTINGS: &[Setting] = &[
    // Row 1: end of game.
    toggle(
        10,
        &["auto_gg", "enabled"],
        "Auto GG",
        "Says your GG message when a game ends.",
        399,
        false,
    ),
    choice(
        11,
        &["auto_gg", "message"],
        "Auto GG Message",
        "What Auto GG says.",
        386,
        Values::Text(&["gg", "GG", "gg wp", "Good game!", "gf"]),
        0,
    ),
    choice(
        13,
        &["auto_gg", "delay"],
        "Auto GG Delay",
        "How long Auto GG waits after the game ends.",
        347,
        Values::Millis(&[0, 500, 1000, 1500, 2000, 3000, 5000]),
        3,
    ),
    toggle(
        15,
        &["auto_requeue", "enabled"],
        "Auto Requeue",
        "Queues the same mode again when a game ends.",
        356,
        false,
    ),
    choice(
        16,
        &["auto_requeue", "delay"],
        "Auto Requeue Delay",
        "How long auto requeue waits after the game ends.",
        154,
        Values::Millis(&[1000, 2000, 3000, 5000, 10000]),
        2,
    ),
    // Row 2: stat checks and dodging.
    toggle(
        19,
        &["queue_stats", "bw"],
        "Bed Wars Queue Stats",
        "Checks players' stats as they chat in your Bed Wars prequeue, and everyone's when the game starts.",
        355,
        true,
    ),
    toggle(
        20,
        &["queue_stats", "skywars"],
        "SkyWars Queue Stats",
        "Checks everyone's stats when your SkyWars game starts.",
        381,
        false,
    ),
    toggle(
        21,
        &["queue_stats", "duels"],
        "Duels Queue Stats",
        "Checks your opponent's stats when a duel starts.",
        276,
        false,
    ),
    toggle(
        23,
        &["auto_dodge", "enabled"],
        "Auto Dodge",
        "Requeues out of a Bed Wars prequeue when someone who chats is over your limits.",
        288,
        false,
    ),
    choice(
        24,
        &["auto_dodge", "fkdr"],
        "Dodge FKDR",
        "Dodge players with at least this FKDR.",
        267,
        Values::Limit(&[0, 3, 5, 8, 10, 15, 20]),
        4,
    ),
    choice(
        25,
        &["auto_dodge", "stars"],
        "Dodge Stars",
        "Dodge players with at least this many stars.",
        371,
        Values::Limit(&[0, 100, 200, 300, 500, 800, 1000]),
        0,
    ),
    choice(
        26,
        &["auto_dodge", "ranks"],
        "Dodge Ranks",
        "Leave a Duels prequeue when a hidden opponent has one of these network ranks (read from their scoreboard colour, no stats needed). Works in Bed Wars Duels and Bed Rush too.",
        152,
        Values::Ranks(DODGE_RANK_PRESETS),
        0,
    ),
    toggle(
        22,
        &["auto_dodge", "nicks"],
        "Dodge Nicks",
        "Leave a Duels prequeue when one of your opponents is nicked.",
        397,
        false,
    ),
    toggle(
        18,
        &["auto_dodge", "requeue"],
        "Dodge Requeue",
        "After a rank or nick dodge, leave to the lobby and re-queue the same game.",
        356,
        false,
    ),
    // Row 3: what you see.
    toggle(
        28,
        &["rank_tracker"],
        "Prequeue Ranks",
        "Tells you the rank of each hidden player in your prequeue.",
        397,
        true,
    ),
    toggle(
        29,
        &["tab_stats"],
        "Tab Stats",
        "Shows level and FKDR/KDR/WLR tags in the tab list.",
        340,
        true,
    ),
    toggle(
        30,
        &["tab_branding"],
        "Tab Header Branding",
        "Adds \"through JagProx!\" to the tab list header.",
        425,
        true,
    ),
    toggle(
        31,
        &["tab_map"],
        "Map in Tab",
        "Shows the current map under the tab list.",
        395,
        true,
    ),
    toggle(
        32,
        &["hide_mod_api"],
        "Keep Freelook",
        "Hides Hypixel's Mod API hello, which makes Lunar and Feather turn Freelook off.",
        20,
        true,
    ),
    toggle(
        33,
        &["clickable_names"],
        "Clickable Names",
        "Click a name in chat for stats, /wdr, a note or an alert.",
        69,
        true,
    ),
    toggle(
        34,
        &["record_games"],
        "Record Games",
        "Records your games and uploads them to the JagProx website for 30 days, so anyone can /jreplay them.",
        84,
        false,
    ),
    // Row 4: other.
    toggle(
        37,
        &["discord_rpc", "enabled"],
        "Discord Rich Presence",
        "Shows that you're playing on your Discord profile.",
        368,
        false,
    ),
    toggle(
        39,
        &["auto_broadcast"],
        "Auto Broadcast",
        "Broadcasts every game so friends can /watch you.",
        345,
        false,
    ),
    toggle(
        41,
        &["stats_telemetry"],
        "Stats Telemetry",
        "Shares the win counts of players you /sc with the JagProx website.",
        339,
        false,
    ),
    toggle(
        43,
        &["debug_mode"],
        "Debug Logging",
        "Extra DEBUG lines in the launcher log.",
        331,
        false,
    ),
];

/// A list page, opened from the bottom row of the main menu.
struct List {
    slot: i16,
    name: &'static str,
    item: i16,
    damage: i16,
    /// Shown in chat when the player clicks Add.
    prompt: &'static str,
    /// The command the typed line completes.
    add: &'static str,
    /// Entries are player names (heads, click for player actions).
    players: bool,
}

const LISTS: &[List] = &[
    List {
        slot: 46,
        name: "Aliases",
        item: 387,
        damage: 0,
        players: false,
        prompt: "Type: <name> <command>, e.g. bw4 /play bedwars_four_four",
        add: "/alias add",
    },
    List {
        slot: 47,
        name: "Nicknames",
        item: 421,
        damage: 0,
        players: true,
        prompt: "Type: <player> <nickname>",
        add: "/nickname add",
    },
    List {
        slot: 48,
        name: "Alerts",
        item: 25,
        damage: 0,
        players: true,
        prompt: "Type the player to be alerted about",
        add: "/alert add",
    },
    List {
        slot: 50,
        name: "Super Friends",
        item: 354,
        damage: 0,
        players: true,
        prompt: "Type: <player> <games...>, e.g. Steve bedwars duels",
        add: "/superf add",
    },
    List {
        slot: 51,
        name: "Player Notes",
        item: 323,
        damage: 0,
        players: true,
        prompt: "Type: <player> <note>",
        add: "/note",
    },
    List {
        slot: 52,
        name: "Watch List",
        item: 397,
        damage: 3,
        players: true,
        prompt: "Type the player who may always watch your broadcasts",
        add: "/bc allow",
    },
];

/// The entries of a list: (key, detail).
fn entries(s: &Session, list: usize) -> Vec<(String, String)> {
    let config = s.proxy().config();
    let map = |key: &str| -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = config
            .get(key)
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| {
                let detail = match &v {
                    Value::String(t) => t.clone(),
                    Value::Array(a) => a
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", "),
                    other => other.to_string(),
                };
                (k, detail)
            })
            .collect();
        v.sort_by_key(|(k, _)| k.to_lowercase());
        v
    };
    let names = |key: &str| -> Vec<(String, String)> {
        config
            .get(key)
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str().map(|n| (n.to_string(), String::new())))
            .collect()
    };
    match list {
        0 => s.proxy().aliases().all(),
        1 => map("nicknames"),
        2 => names("tab_alerts"),
        3 => map("super_friends"),
        4 => map("player_notes"),
        _ => names("watch_list"),
    }
}

fn remove_command(list: usize, key: &str) -> String {
    match list {
        0 => format!("/alias remove {}", key.trim_start_matches('/')),
        1 => format!("/nickname remove {key}"),
        2 => format!("/alert remove {key}"),
        3 => format!("/superf remove {key}"),
        4 => format!("/note remove {key}"),
        _ => format!("/bc disallow {key}"),
    }
}

impl Setting {
    fn values(&self) -> Vec<Value> {
        match self.values {
            Values::Bool => vec![json!(false), json!(true)],
            Values::Millis(list) | Values::Limit(list) => list.iter().map(|v| json!(v)).collect(),
            Values::Text(list) => list.iter().map(|v| json!(v)).collect(),
            Values::Ranks(list) => list.iter().map(|(_, keys)| json!(keys)).collect(),
        }
    }

    fn current(&self, s: &Session) -> Value {
        let value = s.proxy().config().get(self.path[0]);
        let value = match self.path.get(1) {
            Some(sub) => value.and_then(|v| v.get(*sub).cloned()),
            None => value,
        };
        value.unwrap_or_else(|| self.values()[self.default].clone())
    }

    fn show(&self, value: &Value) -> String {
        match (&self.values, value) {
            (Values::Bool, Value::Bool(true)) => "§aEnabled".into(),
            (Values::Bool, _) => "§cDisabled".into(),
            (Values::Millis(_), v) => format!("{}s", v.as_f64().unwrap_or(0.0) / 1000.0),
            (Values::Limit(_), v) if v.as_f64().unwrap_or(0.0) <= 0.0 => "Off".into(),
            (Values::Limit(_), v) => v.to_string(),
            (Values::Text(_), v) => v.as_str().unwrap_or("").to_string(),
            (Values::Ranks(list), v) => list
                .iter()
                .find(|(_, keys)| &json!(keys) == v)
                .map(|(label, _)| (*label).to_string())
                .unwrap_or_else(|| {
                    let joined = v
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .unwrap_or_default();
                    if joined.is_empty() {
                        "Off".into()
                    } else {
                        joined
                    }
                }),
        }
    }

    fn render(&self, s: &Session) -> Vec<u8> {
        let current = self.current(s);
        let on = current == json!(true);
        let mut lore = wrap(self.about);
        lore.push(String::new());
        if let Values::Bool = self.values {
            lore.push(self.show(&current));
            lore.extend([String::new(), "§eClick §7to toggle".into()]);
        } else {
            let values = self.values();
            if !values.contains(&current) {
                lore.push(format!("§d» §f{} §7(custom)", self.show(&current)));
            }
            for v in &values {
                lore.push(if *v == current {
                    format!("§d» §f{}", self.show(v))
                } else {
                    format!("§8  {}", self.show(v))
                });
            }
            lore.extend([
                String::new(),
                "§eLeft-click §7next, §eright-click §7previous".into(),
            ]);
        }
        lore.push("§eShift-click §7to reset".into());
        let color = match self.values {
            Values::Bool if on => "§a",
            Values::Bool => "§c",
            _ => "§d",
        };
        item(
            self.item,
            0,
            &format!("{color}{}", self.name),
            &lore,
            on,
            None,
        )
    }
}

/// Gray lore lines of at most ~40 characters; tooltips don't wrap by themselves.
fn wrap(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match lines.last_mut() {
            Some(line) if line.len() + word.len() < 42 => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(format!("§7{word}")),
        }
    }
    lines
}

fn custom_gg_item(s: &Session) -> Vec<u8> {
    let current = SETTINGS
        .iter()
        .find(|x| x.path == ["auto_gg", "message"])
        .map(|x| x.current(s))
        .unwrap_or_default();
    let mut lore = wrap("Type your own Auto GG message in chat.");
    lore.extend([
        String::new(),
        format!("§7Current: §f{}", current.as_str().unwrap_or("gg")),
        String::new(),
        "§eClick §7to type one".into(),
    ]);
    item(421, 0, "§dCustom Auto GG Message", &lore, false, None) // name tag
}

fn list_button(s: &Session, list: &List, index: usize) -> Vec<u8> {
    let count = entries(s, index).len();
    let lore = [
        format!("§7{count} entr{}", if count == 1 { "y" } else { "ies" }),
        String::new(),
        "§eClick §7to open".into(),
    ];
    item(
        list.item,
        list.damage,
        &format!("§d{}", list.name),
        &lore,
        false,
        None,
    )
}

/// A 1.8 item stack with a display name, lore, if `glint` the enchanted shine, and
/// for a player head (397:3) its owner.
pub fn item(
    id: i16,
    damage: i16,
    name: &str,
    lore: &[String],
    glint: bool,
    owner: Option<&str>,
) -> Vec<u8> {
    fn nbt_str(w: &mut Vec<u8>, s: &str) {
        w.u16(s.len() as u16);
        w.put(s.as_bytes());
    }
    let mut w = Vec::new();
    w.i16(id);
    w.i8(1);
    w.i16(damage);
    w.u8(10); // root compound
    nbt_str(&mut w, "");
    w.u8(10);
    nbt_str(&mut w, "display");
    w.u8(8);
    nbt_str(&mut w, "Name");
    nbt_str(&mut w, name);
    w.u8(9);
    nbt_str(&mut w, "Lore");
    w.u8(8);
    w.i32(lore.len() as i32);
    for line in lore {
        nbt_str(&mut w, line);
    }
    w.u8(0); // end display
    if glint {
        // An empty enchantment list shines without listing any enchantment.
        w.u8(9);
        nbt_str(&mut w, "ench");
        w.u8(10);
        w.i32(0);
    }
    if let Some(owner) = owner {
        w.u8(8);
        nbt_str(&mut w, "SkullOwner");
        nbt_str(&mut w, owner);
    }
    w.u8(0); // end root
    w
}

/// Opens the main menu.
pub fn open(s: &Session) {
    s.state().menu = None;
    show(s);
}

/// Opens a read-only page: `items` by slot, around them the filler and a close button.
pub fn open_page(s: &Session, title: &str, items: Vec<(i16, Vec<u8>)>) {
    let mut page = vec![filler(); SIZE as usize];
    page[CLOSE_SLOT as usize] = close_item();
    for (slot, item) in items {
        page[slot as usize] = item;
    }
    s.state().page = Some(page);
    open_window(s, title);
}

fn filler() -> Vec<u8> {
    item(160, 15, " ", &[], false, None) // black stained glass pane
}

fn close_item() -> Vec<u8> {
    item(166, 0, "§cClose", &[], false, None) // barrier
}

/// (Re)opens the window for the current page; a new title needs a new window.
fn show(s: &Session) {
    s.state().page = None;
    let title = match s.state().menu {
        None => "§5§lJagProx §8Settings".to_string(),
        Some((list, _)) => format!("§5§lJagProx §8» {}", LISTS[list].name),
    };
    open_window(s, &title);
}

fn open_window(s: &Session, title: &str) {
    let mut p = Vec::new();
    p.varint(OPEN_WINDOW);
    p.u8(WINDOW);
    p.string("minecraft:chest");
    p.string(&json!({ "text": title }).to_string());
    p.u8(SIZE as u8);
    s.send_to_client(p);
    refresh(s);
}

fn main_items(s: &Session, filler: &[u8], close: &[u8]) -> Vec<Vec<u8>> {
    (0..SIZE)
        .map(|slot| {
            if let Some(setting) = SETTINGS.iter().find(|x| x.slot == slot) {
                setting.render(s)
            } else if let Some(i) = LISTS.iter().position(|l| l.slot == slot) {
                list_button(s, &LISTS[i], i)
            } else if slot == CLOSE_SLOT {
                close.to_vec()
            } else if slot == CUSTOM_GG_SLOT {
                custom_gg_item(s)
            } else {
                filler.to_vec()
            }
        })
        .collect()
}

fn list_items(s: &Session, list: usize, page: usize, filler: &[u8], close: &[u8]) -> Vec<Vec<u8>> {
    let info = &LISTS[list];
    let all = entries(s, list);
    let mut out: Vec<Vec<u8>> = all
        .iter()
        .skip(page * PER_PAGE)
        .take(PER_PAGE)
        .map(|(key, detail)| {
            let mut lore = if detail.is_empty() {
                Vec::new()
            } else {
                wrap(detail)
            };
            if !lore.is_empty() {
                lore.push(String::new());
            }
            if info.players {
                lore.push("§eClick §7for stats, /wdr, note…".into());
                lore.push("§eShift-click §7to remove".into());
                item(397, 3, &format!("§d{key}"), &lore, false, Some(key))
            } else {
                lore.push("§eClick §7to run".into());
                lore.push("§eShift-click §7to delete".into());
                item(339, 0, &format!("§d{key}"), &lore, false, None)
            }
        })
        .collect();
    out.resize(PER_PAGE, filler.to_vec());
    for slot in PER_PAGE as i16..SIZE {
        out.push(match slot {
            BACK_SLOT => item(262, 0, "§7« Back", &[], false, None),
            PREV_SLOT if page > 0 => item(262, 0, "§7Previous page", &[], false, None),
            ADD_SLOT => item(
                388,
                0,
                &format!("§aAdd to {}", info.name),
                &wrap(info.prompt),
                false,
                None,
            ),
            NEXT_SLOT if all.len() > (page + 1) * PER_PAGE => {
                item(262, 0, "§7Next page", &[], false, None)
            }
            LIST_CLOSE_SLOT => close.to_vec(),
            _ => filler.to_vec(),
        });
    }
    out
}

/// Sends the whole window: our items, then the player's inventory as Hypixel last
/// sent it, which undoes whatever the client predicted the click would do.
fn refresh(s: &Session) {
    let (menu, page) = {
        let st = s.state();
        (st.menu, st.page.clone())
    };
    let items = match (page, menu) {
        (Some(page), _) => page,
        (None, None) => main_items(s, &filler(), &close_item()),
        (None, Some((list, page))) => list_items(s, list, page, &filler(), &close_item()),
    };
    let mut p = Vec::new();
    p.varint(WINDOW_ITEMS);
    p.u8(WINDOW);
    p.i16(SIZE + 36);
    for item in &items {
        p.put(item);
    }
    {
        let game = s.feed().game();
        // Chest slots 54.. are the player's inventory, window-0 slots 9..=44.
        for slot in 9..=44 {
            p.put(game.inventory_slot(slot).unwrap_or(&(-1i16).to_be_bytes()));
        }
    }
    s.send_to_client(p);
    // Empty the cursor, which the client filled with the clicked item.
    let mut p = Vec::new();
    p.varint(SET_SLOT);
    p.i8(-1);
    p.i16(-1);
    p.i16(-1);
    s.send_to_client(p);
}

/// Handles a click in or the closing of our window; false for any other packet,
/// which then goes on to Hypixel.
pub fn on_client_packet(s: &Session, id: i32, payload: &[u8]) -> bool {
    let mut r = payload;
    let _ = r.varint();
    if r.u8().ok() != Some(WINDOW) {
        return false;
    }
    if id == CLICK_WINDOW
        && let (Ok(slot), Ok(button), Ok(_action), Ok(mode)) = (r.i16(), r.i8(), r.i16(), r.i8())
    {
        if s.state().page.is_some() {
            if slot == CLOSE_SLOT && mode == 0 {
                close(s);
            } else {
                refresh(s);
            }
            return true;
        }
        let menu = s.state().menu;
        match menu {
            None => click(s, slot, button, mode),
            Some((list, page)) => list_click(s, list, page, slot, button, mode),
        }
    }
    true
}

fn click(s: &Session, slot: i16, button: i8, mode: i8) {
    if mode == 0 {
        if slot == CLOSE_SLOT {
            return close(s);
        }
        if slot == CUSTOM_GG_SLOT {
            return prompt(s, "/jsettings gg", "Type your Auto GG message");
        }
        if let Some(i) = LISTS.iter().position(|l| l.slot == slot) {
            s.state().menu = Some((i, 0));
            return show(s);
        }
    }
    // Mode 0 is a plain click, 1 a shift-click; drags, number keys, drops and the
    // double-click that follows a click only get the window resynced.
    let step = match (mode, button) {
        (0, 0) => Some(1),
        (0, 1) => Some(-1),
        (1, _) => None,
        _ => return refresh(s),
    };
    if let Some(setting) = SETTINGS.iter().find(|x| x.slot == slot) {
        let values = setting.values();
        let value = match step {
            None => values[setting.default].clone(),
            Some(by) => next(&values, &setting.current(s), by),
        };
        set(s, setting, value);
    }
    refresh(s);
}

fn list_click(s: &Session, list: usize, page: usize, slot: i16, button: i8, mode: i8) {
    let info = &LISTS[list];
    if let Ok(i) = usize::try_from(slot)
        && i < PER_PAGE
    {
        let entry = entries(s, list).into_iter().nth(page * PER_PAGE + i);
        match (entry, mode, button) {
            (Some((key, _)), 1, _) => {
                commands::handle(s, &remove_command(list, &key));
            }
            (Some((key, _)), 0, 0) => {
                close(s);
                if info.players {
                    commands::player_actions(s, &key);
                } else {
                    commands::handle(s, &key);
                }
                return;
            }
            _ => {}
        }
        return refresh(s);
    }
    if mode != 0 {
        return refresh(s);
    }
    match slot {
        BACK_SLOT => {
            s.state().menu = None;
            show(s);
        }
        PREV_SLOT if page > 0 => {
            s.state().menu = Some((list, page - 1));
            refresh(s);
        }
        NEXT_SLOT if entries(s, list).len() > (page + 1) * PER_PAGE => {
            s.state().menu = Some((list, page + 1));
            refresh(s);
        }
        ADD_SLOT => prompt(s, info.add, info.prompt),
        LIST_CLOSE_SLOT => close(s),
        _ => refresh(s),
    }
}

fn close(s: &Session) {
    let mut p = Vec::new();
    p.varint(CLOSE_WINDOW_CB);
    p.u8(WINDOW);
    s.send_to_client(p);
}

/// Closes the menu so the player can type: the next chat line completes `command`.
fn prompt(s: &Session, command: &str, text: &str) {
    close(s);
    s.state().chat_prompt = Some(command.to_string());
    s.chat(&format!("§d{text} §7(or §fcancel§7)"));
}

/// The chat line after a menu prompt completes its command, then the menu reopens.
/// Returns true if it was taken (and must not reach Hypixel); commands still go
/// through.
pub fn take_chat(s: &Session, message: &str) -> bool {
    if message.starts_with('/') {
        return false;
    }
    let Some(command) = s.state().chat_prompt.take() else {
        return false;
    };
    let line = message.trim();
    if line.eq_ignore_ascii_case("cancel") || line.is_empty() {
        s.chat("§7Cancelled.");
    } else {
        commands::handle(s, &format!("{command} {line}"));
    }
    show(s);
    true
}

/// `/jsettings gg <message>`: a custom Auto GG message.
pub fn set_gg_message(s: &Session, message: &str) {
    let message: String = message.trim().chars().take(MAX_GG_LEN).collect();
    if message.is_empty() {
        s.chat("§cUsage: /jsettings gg <message>");
        return;
    }
    if let Some(setting) = SETTINGS.iter().find(|x| x.path == ["auto_gg", "message"]) {
        set(s, setting, json!(message));
    }
    s.chat(&format!("§aAuto GG will now say §f{message}"));
}

/// The value `by` steps from `current`, wrapping; an unknown value starts at an end.
fn next(values: &[Value], current: &Value, by: isize) -> Value {
    let n = values.len() as isize;
    let i = match values.iter().position(|v| v == current) {
        Some(i) => (i as isize + by).rem_euclid(n),
        None if by > 0 => 0,
        None => n - 1,
    };
    values[i as usize].clone()
}

fn set(s: &Session, setting: &Setting, value: Value) {
    let key = setting.path[0];
    let sub = setting.path.get(1).copied();
    let v = value.clone();
    save(s, key, move |c| match sub {
        None => {
            c.insert(key.into(), v);
        }
        Some(sub) => {
            let entry = c.entry(key).or_insert_with(|| json!({}));
            if !entry.is_object() {
                *entry = json!({});
            }
            entry[sub] = v;
        }
    });
    // Settings something else holds a copy of.
    match setting.path {
        ["discord_rpc", "enabled"] => {
            let _ = s
                .proxy()
                .events()
                .send(ProxyEvent::DiscordRpc(value == json!(true)));
        }
        ["debug_mode"] => crate::log::set_debug(value == json!(true)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_wraps_both_ways_and_starts_unknown_values_at_an_end() {
        let values = [json!(0), json!(500), json!(1000)];
        assert_eq!(next(&values, &json!(1000), 1), json!(0));
        assert_eq!(next(&values, &json!(0), -1), json!(1000));
        assert_eq!(next(&values, &json!(500), 1), json!(1000));
        assert_eq!(next(&values, &json!(42), 1), json!(0));
        assert_eq!(next(&values, &json!(42), -1), json!(1000));
    }

    #[test]
    fn items_are_valid_slots_and_slots_are_unique() {
        let bytes = item(
            1,
            0,
            "§aName",
            &["a".into(), "b".into()],
            true,
            Some("Notch"),
        );
        let mut r = &bytes[..];
        assert_eq!(
            mcproto::world::read_slot(&mut r).unwrap().len(),
            bytes.len()
        );
        assert!(r.is_empty());
        let mut used: Vec<i16> = SETTINGS.iter().map(|x| x.slot).collect();
        used.extend(LISTS.iter().map(|l| l.slot));
        used.extend([CLOSE_SLOT, CUSTOM_GG_SLOT]);
        for (i, slot) in used.iter().enumerate() {
            assert!(*slot < SIZE);
            assert!(!used[i + 1..].contains(slot), "slot {slot} used twice");
        }
        assert!(SETTINGS.iter().all(|a| a.default < a.values().len()));
    }

    #[tokio::test]
    async fn clicks_cycle_and_reset_a_setting() {
        let (s, _rx) = Session::for_test("Tester");
        let delay = &SETTINGS[2];
        assert_eq!(delay.current(&s), json!(1500));
        click(&s, delay.slot, 0, 0);
        assert_eq!(delay.current(&s), json!(2000));
        click(&s, delay.slot, 1, 0);
        click(&s, delay.slot, 1, 0);
        assert_eq!(delay.current(&s), json!(1000));
        click(&s, delay.slot, 0, 1);
        assert_eq!(delay.current(&s), json!(1500));
        let gg = &SETTINGS[0];
        click(&s, gg.slot, 1, 0);
        assert_eq!(gg.current(&s), json!(true));
    }

    #[tokio::test]
    async fn custom_gg_message_is_the_next_chat_line() {
        let (s, _rx) = Session::for_test("Tester");
        let message = &SETTINGS[1];
        assert!(!take_chat(&s, "hello"), "nothing pending: normal chat");
        click(&s, CUSTOM_GG_SLOT, 0, 0);
        assert!(!take_chat(&s, "/p list"), "commands still go through");
        assert!(take_chat(&s, "  gg ez wp  "));
        assert_eq!(message.current(&s), json!("gg ez wp"));
        assert!(!take_chat(&s, "hello"), "only one line is taken");
    }

    #[tokio::test]
    async fn list_pages_add_and_remove_through_their_commands() {
        let (s, _rx) = Session::for_test("Tester");
        let notes = LISTS.iter().position(|l| l.name == "Player Notes").unwrap();
        click(&s, LISTS[notes].slot, 0, 0);
        assert_eq!(s.state().menu, Some((notes, 0)));
        list_click(&s, notes, 0, ADD_SLOT, 0, 0);
        assert!(take_chat(&s, "Notch cheats"));
        assert_eq!(entries(&s, notes), vec![("Notch".into(), "cheats".into())]);
        list_click(&s, notes, 0, 0, 0, 1);
        assert!(entries(&s, notes).is_empty());
        list_click(&s, notes, 0, BACK_SLOT, 0, 0);
        assert_eq!(s.state().menu, None);
    }
}
