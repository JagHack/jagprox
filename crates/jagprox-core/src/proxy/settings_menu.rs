//! `/jsettings` (or `/jagprox settings`): config.yml as an in-game chest menu. Left
//! click steps a setting forward, right click back, shift-click resets it. The window
//! only exists on the player's client, so none of its packets reach Hypixel.

use mcproto::buf::{Read, Write};
use mcproto::world::id::{SET_SLOT, WINDOW_ITEMS};
use serde_json::{Value, json};

use super::ProxyEvent;
use super::commands::save;
use super::session::Session;

/// Serverbound packets of our window, dropped before they reach Hypixel.
pub const CLOSE_WINDOW: i32 = 0x0D;
pub const CLICK_WINDOW: i32 = 0x0E;
const OPEN_WINDOW: i32 = 0x2D;
const CLOSE_WINDOW_CB: i32 = 0x2E;

/// Vanilla-style servers number their windows 1..=100, so ours never collides.
const WINDOW: u8 = 127;
const SIZE: i16 = 45;
const CLOSE_SLOT: i16 = 40;
const CUSTOM_GG_SLOT: i16 = 12;
/// `/ac ` plus the message must fit Hypixel's 100-character chat limit.
const MAX_GG_LEN: usize = 96;

enum Values {
    Bool,
    Millis(&'static [i64]),
    Text(&'static [&'static str]),
}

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

const SETTINGS: &[Setting] = &[
    Setting {
        slot: 10,
        path: &["auto_gg", "enabled"],
        name: "Auto GG",
        about: "Says your GG message when a game ends.",
        item: 399, // nether star
        values: Values::Bool,
        default: 0,
    },
    Setting {
        slot: 11,
        path: &["auto_gg", "message"],
        name: "Auto GG Message",
        about: "What Auto GG says.",
        item: 386, // book and quill
        values: Values::Text(&["gg", "GG", "gg wp", "Good game!", "gf"]),
        default: 0,
    },
    Setting {
        slot: 13,
        path: &["auto_gg", "delay"],
        name: "Auto GG Delay",
        about: "How long Auto GG waits after the game ends.",
        item: 347, // clock
        values: Values::Millis(&[0, 500, 1000, 1500, 2000, 3000, 5000]),
        default: 3,
    },
    Setting {
        slot: 15,
        path: &["rank_tracker"],
        name: "Prequeue Ranks",
        about: "Tells you the rank of each hidden player in your prequeue.",
        item: 397, // skull
        values: Values::Bool,
        default: 1,
    },
    Setting {
        slot: 16,
        path: &["tab_stats"],
        name: "Tab Stats",
        about: "Shows level and FKDR/KDR/WLR tags in the tab list.",
        item: 340, // book
        values: Values::Bool,
        default: 1,
    },
    Setting {
        slot: 19,
        path: &["queue_stats", "bw"],
        name: "Bed Wars Queue Stats",
        about: "Checks players' stats as they chat in your Bed Wars prequeue, and everyone's when the game starts.",
        item: 355, // bed
        values: Values::Bool,
        default: 1,
    },
    Setting {
        slot: 20,
        path: &["queue_stats", "skywars"],
        name: "SkyWars Queue Stats",
        about: "Checks everyone's stats when your SkyWars game starts.",
        item: 381, // eye of ender
        values: Values::Bool,
        default: 0,
    },
    Setting {
        slot: 21,
        path: &["queue_stats", "duels"],
        name: "Duels Queue Stats",
        about: "Checks your opponent's stats when a duel starts.",
        item: 276, // diamond sword
        values: Values::Bool,
        default: 0,
    },
    Setting {
        slot: 23,
        path: &["tab_branding"],
        name: "Tab Header Branding",
        about: "Adds \"through JagProx!\" to the tab list header.",
        item: 323, // sign
        values: Values::Bool,
        default: 1,
    },
    Setting {
        slot: 24,
        path: &["tab_map"],
        name: "Map in Tab",
        about: "Shows the current map under the tab list.",
        item: 395, // map
        values: Values::Bool,
        default: 1,
    },
    Setting {
        slot: 25,
        path: &["hide_mod_api"],
        name: "Keep Freelook",
        about: "Hides Hypixel's Mod API hello, which makes Lunar and Feather turn Freelook off.",
        item: 20, // glass
        values: Values::Bool,
        default: 1,
    },
    Setting {
        slot: 28,
        path: &["discord_rpc", "enabled"],
        name: "Discord Rich Presence",
        about: "Shows that you're playing on your Discord profile.",
        item: 368, // ender pearl
        values: Values::Bool,
        default: 0,
    },
    Setting {
        slot: 30,
        path: &["auto_broadcast"],
        name: "Auto Broadcast",
        about: "Broadcasts every game so friends can /watch you.",
        item: 345, // compass
        values: Values::Bool,
        default: 0,
    },
    Setting {
        slot: 32,
        path: &["stats_telemetry"],
        name: "Stats Telemetry",
        about: "Shares the win counts of players you /sc with the JagProx website.",
        item: 339, // paper
        values: Values::Bool,
        default: 0,
    },
    Setting {
        slot: 34,
        path: &["debug_mode"],
        name: "Debug Logging",
        about: "Extra DEBUG lines in the launcher log.",
        item: 331, // redstone
        values: Values::Bool,
        default: 0,
    },
];

impl Setting {
    fn values(&self) -> Vec<Value> {
        match self.values {
            Values::Bool => vec![json!(false), json!(true)],
            Values::Millis(list) => list.iter().map(|v| json!(v)).collect(),
            Values::Text(list) => list.iter().map(|v| json!(v)).collect(),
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
            (Values::Text(_), v) => v.as_str().unwrap_or("").to_string(),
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
        item(self.item, 0, &format!("{color}{}", self.name), &lore, on)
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
    item(421, 0, "§dCustom Auto GG Message", &lore, false) // name tag
}

/// A 1.8 item stack with a display name, lore and, if `glint`, the enchanted shine.
fn item(id: i16, damage: i16, name: &str, lore: &[String], glint: bool) -> Vec<u8> {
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
    w.u8(0); // end root
    w
}

/// Opens the menu.
pub fn open(s: &Session) {
    let mut p = Vec::new();
    p.varint(OPEN_WINDOW);
    p.u8(WINDOW);
    p.string("minecraft:chest");
    p.string(&json!({ "text": "§5§lJagProx §8Settings" }).to_string());
    p.u8(SIZE as u8);
    s.send_to_client(p);
    refresh(s);
}

/// Sends the whole window: our items, then the player's inventory as Hypixel last
/// sent it, which undoes whatever the client predicted the click would do.
fn refresh(s: &Session) {
    let filler = item(160, 15, " ", &[], false); // black stained glass pane
    let close = item(166, 0, "§cClose", &[], false); // barrier
    let mut p = Vec::new();
    p.varint(WINDOW_ITEMS);
    p.u8(WINDOW);
    p.i16(SIZE + 36);
    for slot in 0..SIZE {
        match SETTINGS.iter().find(|x| x.slot == slot) {
            Some(setting) => p.put(&setting.render(s)),
            None if slot == CLOSE_SLOT => p.put(&close),
            None if slot == CUSTOM_GG_SLOT => p.put(&custom_gg_item(s)),
            None => p.put(&filler),
        }
    }
    {
        let game = s.game_handle();
        let game = game.lock().unwrap_or_else(|e| e.into_inner());
        // Chest slots 27.. are the player's inventory, window-0 slots 9..=44.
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
        click(s, slot, button, mode);
    }
    true
}

fn click(s: &Session, slot: i16, button: i8, mode: i8) {
    if slot == CLOSE_SLOT && mode == 0 {
        return close(s);
    }
    if slot == CUSTOM_GG_SLOT && mode == 0 {
        close(s);
        s.state().awaiting_gg_message = true;
        s.chat("§dType your Auto GG message in chat §7(or §fcancel§7).");
        return;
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

fn close(s: &Session) {
    let mut p = Vec::new();
    p.varint(CLOSE_WINDOW_CB);
    p.u8(WINDOW);
    s.send_to_client(p);
}

/// The chat line after "Custom Auto GG Message" becomes the message. Returns true
/// if it was taken (and must not reach Hypixel); commands still go through.
pub fn take_chat(s: &Session, message: &str) -> bool {
    if message.starts_with('/') || !std::mem::take(&mut s.state().awaiting_gg_message) {
        return false;
    }
    let message = message.trim();
    if message.eq_ignore_ascii_case("cancel") || message.is_empty() {
        s.chat("§7Auto GG message unchanged.");
    } else {
        let message: String = message.chars().take(MAX_GG_LEN).collect();
        if let Some(setting) = SETTINGS.iter().find(|x| x.path == ["auto_gg", "message"]) {
            set(s, setting, json!(message));
        }
        s.chat(&format!("§aAuto GG will now say §f{message}"));
    }
    open(s);
    true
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
        let bytes = item(1, 0, "§aName", &["a".into(), "b".into()], true);
        let mut r = &bytes[..];
        assert_eq!(
            mcproto::world::read_slot(&mut r).unwrap().len(),
            bytes.len()
        );
        assert!(r.is_empty());
        for (i, a) in SETTINGS.iter().enumerate() {
            assert!(a.slot < SIZE && a.slot != CLOSE_SLOT && a.slot != CUSTOM_GG_SLOT);
            assert!(SETTINGS[i + 1..].iter().all(|b| b.slot != a.slot));
            assert!(a.default < a.values().len());
        }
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
}
