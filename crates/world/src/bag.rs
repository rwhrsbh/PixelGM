//! The party's bag as a grid, the way an old dungeon crawler keeps it: each thing takes a
//! block of cells by its shape — a ring one, a sword one by three, a coat of mail two by
//! three — and lies where it was put. Weapons, armour and shields in the bag can be put on a
//! hero, and what a hero wears can be taken off into the bag.

use serde_json::json;
use crate::model::World;
use crate::story::{Bag, Item};
use rules::{Character, srd, tr};
use serde::{Deserialize, Serialize};

pub const BAG_W: u8 = 12;
pub const BAG_H: u8 = 8;

/// Where on a hero a thing is worn.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Slot {
    /// The weapon in hand: the first of the hero's weapons.
    Main,
    /// The weapon carried to switch to: the second.
    Spare,
    Shield,
    Body,
}

impl Slot {
    pub const ALL: [Slot; 4] = [Slot::Main, Slot::Spare, Slot::Shield, Slot::Body];
}

/// A thing picked up: from the bag, or off a hero.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub enum Held {
    Item(usize),
    Worn(usize, Slot),
}

/// Where a thing is put down: the cell of the bag its top left corner goes in, or on a hero.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    Bag(u8, u8),
    Worn(usize, Slot),
}

/// What kind of gear an index of the rules names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gear {
    Weapon,
    Armor,
    Shield,
}

pub fn gear_kind(index: &str) -> Option<Gear> {
    let index = rules::gear(index).0;
    if index == "shield" {
        Some(Gear::Shield)
    } else if srd().weapons.contains_key(index) {
        Some(Gear::Weapon)
    } else if srd().armors.contains_key(index) {
        Some(Gear::Armor)
    } else {
        None
    }
}

/// The rules' name of a piece of gear, in the language asked for.
pub fn gear_name(index: &str, russian: bool) -> String {
    let data = srd();
    let (index, better) = rules::gear(index);
    let english = data.weapons.get(index).map(|w| w.name.as_str()).or_else(|| data.armors.get(index).map(|a| a.name.as_str())).unwrap_or(if index == "shield" { "Shield" } else { index });
    if better > 0 { format!("{} +{better}", tr(russian, english)) } else { tr(russian, english).to_string() }
}

/// The gear a name the master wrote stands for, in either language: "Longsword", "длинный меч".
pub fn gear_named(name: &str) -> Option<String> {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return None;
    }
    if ["shield", "щит"].contains(&wanted.as_str()) {
        return Some("shield".into());
    }
    let data = srd();
    let names = data.weapons.values().map(|w| (&w.index, &w.name)).chain(data.armors.values().map(|a| (&a.index, &a.name)));
    for (index, english) in names {
        if english.to_lowercase() == wanted || tr(true, english).to_lowercase() == wanted {
            return Some(index.clone());
        }
    }
    None
}

/// The gear of the rules a thing of the master's works as: the index it named, or a guess
/// from what the thing is called. A sword of its own name still cuts like a sword.
pub fn gear_like(name: &str, kind: &str, named: &str) -> Option<String> {
    let data = srd();
    let asked = named.trim().to_lowercase().replace([' ', '_'], "-");
    if asked == "shield" || data.weapons.contains_key(&asked) || data.armors.contains_key(&asked) {
        return Some(asked);
    }
    if let Some(index) = gear_named(named).or_else(|| gear_named(name)) {
        return Some(index);
    }
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    let kind = kind.trim().to_lowercase();
    let guess = if has(&["shield", "щит"]) {
        "shield"
    } else if kind == "armor" || kind == "armour" || has(&["armor", "armour", "mail", "plate", "cuirass", "доспех", "кольчуг", "кирас", "латы", "брон", "панцир"]) {
        if has(&["leather", "кожан"]) {
            "leather-armor"
        } else if has(&["plate", "латы", "латн"]) {
            "plate-armor"
        } else if has(&["cuirass", "кирас", "breastplate", "нагрудн", "панцир"]) {
            "breastplate"
        } else {
            "chain-mail"
        }
    } else if kind == "weapon" || has(&["sword", "меч", "blade", "клинок", "axe", "топор", "dagger", "кинжал", "нож", "mace", "булав", "club", "дубин", "spear", "копь", "bow", "лук", "hammer", "молот", "staff", "посох"]) {
        if has(&["dagger", "кинжал", "knife", "нож"]) {
            "dagger"
        } else if has(&["greatsword", "двуруч"]) {
            "greatsword"
        } else if has(&["short", "корот"]) && has(&["sword", "меч"]) {
            "shortsword"
        } else if has(&["axe", "топор", "секир"]) {
            "battleaxe"
        } else if has(&["crossbow", "арбалет"]) {
            "crossbow-light"
        } else if has(&["bow", "лук"]) {
            "shortbow"
        } else if has(&["hammer", "молот"]) {
            "warhammer"
        } else if has(&["mace", "булав"]) {
            "mace"
        } else if has(&["spear", "копь"]) {
            "spear"
        } else if has(&["staff", "посох"]) {
            "quarterstaff"
        } else if has(&["club", "дубин", "палиц"]) {
            "club"
        } else {
            "longsword"
        }
    } else {
        return None;
    };
    (guess == "shield" || data.weapons.contains_key(guess) || data.armors.contains_key(guess)).then(|| guess.to_string())
}

/// Things kept at hand, a key each.
pub const QUICK_SLOTS: usize = 6;

const WORDS_1X1: [&str; 30] = [
    "potion", "vial", "flask", "coin", "ring", "key", "gem", "jewel", "amulet", "hair", "tooth", "fang", "seed", "stone", "pebble", "зель", "флакон", "монет", "кольц", "ключ",
    "самоцвет", "камен", "камуш", "амулет", "шерст", "клык", "зуб", "семя", "перо", "feather",
];
const WORDS_1X2: [&str; 14] = ["scroll", "letter", "map", "wand", "torch", "candle", "dagger", "свит", "письм", "карт", "жезл", "факел", "свеч", "кинжал"];
const WORDS_2X2: [&str; 14] = ["book", "tome", "rope", "helm", "box", "bag", "pouch", "head", "книг", "том", "верёв", "веревк", "шлем", "шкатул"];
const WORDS_2X3: [&str; 6] = ["cloak", "armor", "armour", "плащ", "доспех", "кольчуг"];
const WORDS_1X3: [&str; 6] = ["sword", "club", "меч", "дубин", "посох", "staff"];

impl Item {
    /// How many cells across and down the thing takes.
    /// The cells it takes in the bag as it lies: on its side, across and down are swapped.
    pub fn size(&self) -> (u8, u8) {
        let (w, h) = self.upright_size();
        if self.turned { (h, w) } else { (w, h) }
    }

    /// The cells it takes standing up, as it was drawn.
    pub fn upright_size(&self) -> (u8, u8) {
        if let Some(size) = self.size_cells {
            return size;
        }
        if let Some(index) = &self.gear {
            return gear_size(index);
        }
        let name = self.name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        if has(&WORDS_2X3) {
            (2, 3)
        } else if has(&WORDS_1X3) {
            (1, 3)
        } else if has(&WORDS_2X2) {
            (2, 2)
        } else if has(&WORDS_1X2) {
            (1, 2)
        } else if has(&WORDS_1X1) {
            (1, 1)
        } else {
            (1, 2)
        }
    }
}

pub fn gear_size(index: &str) -> (u8, u8) {
    let data = srd();
    let index = rules::gear(index).0;
    if index == "shield" {
        return (2, 2);
    }
    if data.armors.contains_key(index) {
        return (2, 3);
    }
    let Some(weapon) = data.weapons.get(index) else { return (1, 2) };
    let i = weapon.index.as_str();
    if i.contains("bow") || i.contains("axe") && weapon.two_handed || i == "maul" || i == "warhammer" || i == "glaive" || i == "halberd" {
        (2, 3)
    } else if i.contains("spear") || i.contains("pike") || i.contains("lance") || i.contains("staff") || i == "trident" || i == "javelin" {
        (1, 4)
    } else if i == "dagger" || i == "sickle" || i == "dart" || i == "sling" || i.contains("hammer") && !weapon.two_handed || i == "club" {
        (1, 2)
    } else if i.contains("axe") || i.contains("mace") || i == "morningstar" || i == "flail" || i.contains("pick") {
        (2, 2)
    } else {
        (1, 3)
    }
}

/// The cells a thing of `size` covers with its corner at `at`.
fn covers(at: (u8, u8), size: (u8, u8), cell: (u8, u8)) -> bool {
    cell.0 >= at.0 && cell.0 < at.0 + size.0 && cell.1 >= at.1 && cell.1 < at.1 + size.1
}

impl Bag {
    /// Whether a thing of `size` fits at `at`, leaving out the item `ignore`.
    pub fn fits(&self, size: (u8, u8), at: (u8, u8), ignore: Option<usize>) -> bool {
        if at.0 + size.0 > BAG_W || at.1 + size.1 > BAG_H {
            return false;
        }
        !self.inventory.iter().enumerate().any(|(i, other)| {
            Some(i) != ignore
                && other.at.is_some_and(|o| {
                    let s = other.size();
                    at.0 < o.0 + s.0 && o.0 < at.0 + size.0 && at.1 < o.1 + s.1 && o.1 < at.1 + size.1
                })
        })
    }

    /// The first place a thing of `size` fits, down each column from the left.
    pub fn free_spot(&self, size: (u8, u8), ignore: Option<usize>) -> Option<(u8, u8)> {
        (0..BAG_W).flat_map(|x| (0..BAG_H).map(move |y| (x, y))).find(|at| self.fits(size, *at, ignore))
    }

    /// The things that lie, wholly or partly, where a thing of `size` would go.
    pub fn overlapped(&self, size: (u8, u8), at: (u8, u8), ignore: Option<usize>) -> Vec<usize> {
        self.inventory
            .iter()
            .enumerate()
            .filter(|(i, other)| {
                Some(*i) != ignore
                    && other.at.is_some_and(|o| {
                        let s = other.size();
                        at.0 < o.0 + s.0 && o.0 < at.0 + size.0 && at.1 < o.1 + s.1 && o.1 < at.1 + size.1
                    })
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// The item lying on a cell of the bag.
    pub fn item_at(&self, cell: (u8, u8)) -> Option<usize> {
        self.inventory.iter().position(|item| item.at.is_some_and(|at| covers(at, item.size(), cell)))
    }

    /// Gives every thing that has no place in the bag the first place it fits. What does not
    /// fit stays without one and is shown beside the bag.
    pub fn pack(&mut self) {
        for i in 0..self.inventory.len() {
            let misplaced = self.inventory[i].at.is_none_or(|at| !self.fits(self.inventory[i].size(), at, Some(i)));
            if misplaced {
                self.inventory[i].at = None;
                self.inventory[i].at = self.free_spot(self.inventory[i].size(), Some(i));
            }
        }
    }

    /// A piece of gear into the bag, where it fits or beside it.
    pub fn stow(&mut self, index: &str) {
        let plain = Item { name: gear_name(index, false), description: String::new(), count: 1, gear: Some(index.to_string()), at: None, ..Default::default() };
        // A thing of the master's own comes back as it was.
        let item = match self.worn_as.iter().position(|i| i.gear.as_deref() == Some(index)) {
            Some(n) => Item { at: None, count: 1, ..self.worn_as.remove(n) },
            None => plain,
        };
        self.inventory.push(item);
        let last = self.inventory.len() - 1;
        self.inventory[last].at = self.free_spot(self.inventory[last].size(), Some(last));
    }
}

impl World {
    /// The light a hero holds, if any.
    pub fn held_light(&self, hero: usize) -> Option<&Item> {
        self.story.bags.get(hero)?.held.as_ref()
    }

    /// Every hero has a bag; what a save from before bags were each hero's own carried goes
    /// into the first one.
    pub fn ensure_bags(&mut self) {
        let wanted = self.party.len().max(1);
        if self.story.bags.len() < wanted {
            self.story.bags.resize_with(wanted, Bag::default);
        }
        if !self.story.inventory.is_empty() {
            let old = std::mem::take(&mut self.story.inventory);
            self.story.bags[0].inventory.extend(old);
            self.story.bags[0].pack();
        }
        // Weapons and armour handed over before the game knew what they work as.
        for item in self.story.bags.iter_mut().flat_map(|b| b.inventory.iter_mut()).filter(|i| i.gear.is_none() && matches!(i.kind.as_str(), "weapon" | "armor" | "armour")) {
            item.gear = gear_like(&item.name, &item.kind, "");
        }
    }
}

/// Why the party cannot sleep here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestTrouble {
    NotSafe,
    NoRation,
}

/// What using a thing came to.
#[derive(Debug, PartialEq)]
pub enum Used {
    /// It healed a hero by this much, and one of it is gone.
    Healed(i32),
    /// The game has no rule for it: the master decides what happens.
    Ask,
}

impl World {
    /// Uses one of a thing from the bag on a hero. Something that heals heals by its dice;
    /// anything else is the master's to tell.
    pub fn use_item(&mut self, hero: usize, i: usize, rng: &mut rules::Rng) -> Used {
        self.ensure_bags();
        let Some(item) = self.story.bags.get(hero).and_then(|b| b.inventory.get(i)) else { return Used::Ask };
        let Some(dice) = rules::Dice::parse(&item.heal, 0).filter(|_| !item.heal.trim().is_empty()) else { return Used::Ask };
        let Some(target) = self.party.get_mut(hero) else { return Used::Ask };
        let before = target.hp;
        target.hp = (target.hp + dice.roll(rng).max(1)).min(target.max_hp);
        let healed = target.hp - before;
        let bag = &mut self.story.bags[hero].inventory;
        if bag[i].count > 1 {
            bag[i].count -= 1;
        } else {
            bag.remove(i);
        }
        Used::Healed(healed)
    }

    /// A hero who joins sets out with a little money and food for two nights.
    pub fn outfit(&mut self, hero: usize) {
        self.ensure_bags();
        let ration = Item { name: self.ration_name().to_string(), description: String::new(), count: 2, kind: "food".into(), ..Default::default() };
        if let Some(bag) = self.story.bags.get_mut(hero) {
            bag.gold += 15;
            bag.receive(ration);
        }
    }

    /// What the game itself gives and draws (the rations every hero sets out with, coins,
    /// the gear of the rules), as against what the master makes and must draw.
    pub fn is_standard(&self, item: &Item) -> bool {
        item.gear.is_some() || is_ration(&item.name) || item.kind == "gold" || item.name == self.gold_name()
    }

    fn ration_name(&self) -> &'static str {
        if self.language.to_lowercase().starts_with("ru") || self.language.to_lowercase().contains("рус") { "Паёк" } else { "Ration" }
    }

    pub fn gold_name(&self) -> &'static str {
        if self.language.to_lowercase().starts_with("ru") || self.language.to_lowercase().contains("рус") { "Золото" } else { "Gold" }
    }

    /// Lays coins from a hero's purse on the ground of a cell, as a heap to be picked up.
    pub fn drop_gold(&mut self, hero: usize, amount: u32, cell: (usize, usize)) -> bool {
        self.ensure_bags();
        let name = self.gold_name().to_string();
        let Some(bag) = self.story.bags.get_mut(hero) else { return false };
        let amount = amount.min(bag.gold);
        if amount == 0 {
            return false;
        }
        bag.gold -= amount;
        let here = self.current.clone();
        let Some(place) = self.locations.get_mut(&here) else { return false };
        match place.items.iter_mut().find(|l| l.item.kind == "gold" && (l.x, l.y) == cell) {
            Some(heap) => heap.item.count += amount,
            None => place.items.push(crate::model::Lying { item: Item { name, count: amount, kind: "gold".into(), ..Default::default() }, x: cell.0, y: cell.1 }),
        }
        true
    }

    /// Whether the party may sleep here, and what stops it: something hostile in the place,
    /// or a hero with nothing to eat (where the world asks for rations).
    pub fn can_rest_long(&self) -> Result<(), RestTrouble> {
        if self.hostiles().next().is_some() {
            return Err(RestTrouble::NotSafe);
        }
        if self.table.difficulty != crate::model::Difficulty::Casual {
            let fed = |hero: usize| self.story.bags.get(hero).is_some_and(|b| b.inventory.iter().any(|i| i.kind == "food"));
            if (0..self.party.len()).any(|i| self.takes_part(i) && !self.party[i].dead && !fed(i)) {
                return Err(RestTrouble::NoRation);
            }
        }
        Ok(())
    }

    /// Each hero eats, where rations are asked for.
    pub fn eat_rations(&mut self) {
        if self.table.difficulty == crate::model::Difficulty::Casual {
            return;
        }
        for hero in 0..self.party.len() {
            if !self.takes_part(hero) || self.party[hero].dead {
                continue;
            }
            let Some(bag) = self.story.bags.get_mut(hero) else { continue };
            // What heals nothing is eaten first: a healing fruit is kept for a wound.
            let mut food: Vec<usize> = (0..bag.inventory.len()).filter(|i| bag.inventory[*i].kind == "food").collect();
            food.sort_by_key(|i| !bag.inventory[*i].heal.trim().is_empty());
            if let Some(i) = food.first().copied() {
                if bag.inventory[i].count > 1 {
                    bag.inventory[i].count -= 1;
                } else {
                    bag.inventory.remove(i);
                }
            }
        }
    }

    /// Lays one of a thing from the bag on the ground of a cell of this place.
    pub fn drop_item(&mut self, hero: usize, i: usize, cell: (usize, usize)) -> bool {
        self.ensure_bags();
        let Some(bag) = self.story.bags.get_mut(hero) else { return false };
        let Some(item) = bag.inventory.get(i) else { return false };
        let mut one = item.clone();
        one.count = 1;
        one.at = None;
        if item.count > 1 {
            bag.inventory[i].count -= 1;
        } else {
            bag.inventory.remove(i);
        }
        let here = self.current.clone();
        let Some(place) = self.locations.get_mut(&here) else { return false };
        place.items.push(crate::model::Lying { x: cell.0, y: cell.1, item: one });
        true
    }

    /// Picks up what lies on the ground, by its place in the list.
    /// Which of the things lying here is the one called `name` at `cell`: the n-th if it
    /// still is, otherwise wherever it is in the list now. `None` when it is gone.
    pub fn lying_at(&self, n: usize, name: &str, cell: (usize, usize)) -> Option<usize> {
        let items = &self.here().items;
        let same = |l: &crate::model::Lying| l.item.name == name && (l.x, l.y) == cell;
        if items.get(n).is_some_and(same) { Some(n) } else { items.iter().position(same) }
    }

    pub fn pick_up(&mut self, hero: usize, n: usize) -> bool {
        self.ensure_bags();
        let here = self.current.clone();
        let Some(place) = self.locations.get_mut(&here) else { return false };
        if n >= place.items.len() {
            return false;
        }
        let lying = place.items.remove(n);
        match self.story.bags.get_mut(hero) {
            // Coins go into the purse, not the bag.
            Some(bag) if lying.item.kind == "gold" => bag.gold = bag.gold.saturating_add(lying.item.count),
            Some(bag) => bag.receive(lying.item),
            None => return false,
        }
        true
    }

    /// What lies on the ground within a cell of the party, nearest first.
    pub fn lying_near(&self) -> Option<usize> {
        let (x, y) = self.player.cell();
        self.here().items.iter().enumerate().filter(|(_, l)| (l.x as i32 - x).abs() <= 1 && (l.y as i32 - y).abs() <= 1).min_by_key(|(_, l)| (l.x as i32 - x).abs() + (l.y as i32 - y).abs()).map(|(n, _)| n)
    }
}

/// How a hero goes about a shut container.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Opening {
    /// Lift the lid, or turn the key one carries.
    Open,
    /// Pick the lock: Dexterity (Sleight of Hand).
    Pick,
    /// Break it open: Strength (Athletics), a little harder.
    Force,
}

/// What came of it.
#[derive(Debug, PartialEq)]
pub enum Opened {
    /// Open: these things went into the hero's bag.
    Took(Vec<String>),
    /// Shut fast: it needs a key, a pick or force.
    Locked,
    /// The try failed: the roll, its total and what it needed.
    Failed { roll: i32, total: i32, needed: i32 },
}

impl World {
    /// A hero goes at a container here.
    pub fn open_chest(&mut self, hero: usize, prop: &str, how: Opening, rng: &mut rules::Rng) -> Option<Opened> {
        self.ensure_bags();
        let here = self.current.clone();
        let hero_now = self.party.get(hero)?.clone();
        let has_key = |key: &str, bag: &Bag| !key.is_empty() && bag.inventory.iter().any(|i| i.name.to_lowercase().contains(&key.to_lowercase()) || key.to_lowercase().contains(&i.name.to_lowercase()));
        let bag_now = self.story.bags.get(hero)?.clone();
        let chest = self.locations.get_mut(&here)?.props.iter_mut().find(|p| p.id == prop)?.chest.as_mut()?;
        if !chest.open && chest.lock > 0 {
            match how {
                Opening::Open if has_key(&chest.key, &bag_now) => {}
                Opening::Open => return Some(Opened::Locked),
                Opening::Pick | Opening::Force => {
                    let (ability, skill, needed) = if how == Opening::Pick { (rules::Ability::Dex, "sleight-of-hand", chest.lock) } else { (rules::Ability::Str, "athletics", chest.lock + 2) };
                    let roll = rng.die(20) as i32;
                    let total = roll + hero_now.check_bonus(ability, Some(skill));
                    if total < needed {
                        return Some(Opened::Failed { roll, total, needed });
                    }
                }
            }
        }
        chest.open = true;
        let items = std::mem::take(&mut chest.items);
        let names = items.iter().map(|i| i.name.clone()).collect();
        let bag = self.story.bags.get_mut(hero)?;
        for item in items {
            bag.receive(item);
        }
        Some(Opened::Took(names))
    }

    /// The best eye among the heroes here, as a number to beat: ten and their Perception.
    fn passive_perception(&self) -> i32 {
        // In the dark, an eye that cannot see in it is five worse.
        (0..self.party.len()).filter(|i| !self.party[*i].dead && self.takes_part(*i)).map(|i| 10 + self.party[i].check_bonus(rules::Ability::Wis, Some("perception")) - if self.sees(i) { 0 } else { 5 }).max().unwrap_or(10)
    }

    /// Whether a hero can see here: by daylight or dusk, by a light someone with it holds,
    /// or by eyes made for the dark.
    pub fn sees(&self, hero: usize) -> bool {
        let dark = self.here().light == "dark";
        if !dark {
            return true;
        }
        let race = self.party.get(hero).map(|h| h.race.to_lowercase()).unwrap_or_default();
        let darkvision = ["dwarf", "elf", "gnome", "half-elf", "half-orc", "tiefling", "drow", "orc"].iter().any(|r| race.contains(r));
        let lit = (0..self.party.len()).any(|i| self.takes_part(i) && self.held_light(i).is_some());
        darkvision || lit
    }

    /// What the party notices of the secrets around it, and the traps it walks into. Each
    /// found thing is told once and does what it was made to do. Gives the notes to show.
    pub fn notice(&mut self) -> Vec<String> {
        let (px, py) = self.player.cell();
        let eye = self.passive_perception();
        let here = self.current.clone();
        let Some(place) = self.locations.get_mut(&here) else { return Vec::new() };
        let mut fired: Vec<(String, Vec<crate::story::Effect>, bool)> = Vec::new();
        for secret in place.secrets.iter_mut().filter(|s| !s.found) {
            let (dx, dy) = ((secret.x as i32 - px).abs(), (secret.y as i32 - py).abs());
            let under = dx == 0 && dy == 0;
            let near = dx <= 2 && dy <= 2;
            let trap = secret.kind == "trap";
            // A plate, a tripwire in plain sight, a rune on the floor: what it does, it does
            // when stepped on, seen or not.
            if secret.kind == "plate" {
                if under {
                    secret.found = true;
                    fired.push((secret.note.clone(), secret.effects.clone(), false));
                }
                continue;
            }
            if near && eye >= secret.dc {
                // Seen in time: a trap is marked and avoided; anything else is found.
                secret.found = true;
                fired.push((secret.note.clone(), if trap { Vec::new() } else { secret.effects.clone() }, trap));
            } else if trap && under {
                secret.found = true;
                fired.push((secret.note.clone(), secret.effects.clone(), false));
            }
        }
        let mut told = Vec::new();
        for (note, effects, marked) in fired {
            if marked {
                if let Some(secret) = self.locations.get(&here).and_then(|p| p.secrets.iter().find(|s| s.note == note)).cloned() {
                    self.apply(&[crate::story::Effect::Mark { id: String::new(), x: secret.x as i64, y: secret.y as i64, kind: "trap".into(), color: "#c03020".into() }], None);
                    self.disarmable(&here, &secret);
                }
            } else {
                self.apply(&effects, None);
            }
            told.push(note);
        }
        told
    }
}

impl World {
    /// A trap that was seen can be dealt with: a careful hand takes it apart, a clumsy one
    /// sets it off. It stands on its cell as a thing to act on until it is done.
    fn disarmable(&mut self, place: &str, secret: &crate::model::Secret) {
        let russian = self.language.to_lowercase().starts_with("ru") || self.language.contains("усск");
        let id = format!("trap_{}_{}", secret.x, secret.y);
        let gone = [json!({ "op": "remove", "id": "self" }), json!({ "op": "clean", "x": secret.x, "y": secret.y })];
        let sprung: Vec<serde_json::Value> = secret.effects.iter().filter_map(|e| serde_json::to_value(e).ok()).chain(gone.iter().cloned()).collect();
        let (label, name, trying, done, failed) = if russian {
            ("Обезвредить", "Ловушка", "Вы осторожно беретесь за механизм.", "Механизм разобран, ловушка больше не опасна.", "Рука дрогнула — ловушка срабатывает!")
        } else {
            ("Disarm it", "Trap", "You set to work on the mechanism, carefully.", "Taken apart: the trap is harmless now.", "A slip of the hand, and the trap goes off!")
        };
        let check = json!({ "op": "check", "ability": "dex", "skill": "sleight-of-hand", "dc": secret.dc.max(10),
            "success": { "narration": done, "effects": gone }, "failure": { "narration": failed, "effects": sprung } });
        let draft = crate::story::ActionDraft { label: label.to_string(), outcome: trying.to_string(), effects: vec![check], ..Default::default() };
        let actions = crate::story::read_actions(&[draft], &mut Vec::new());
        let Some(location) = self.locations.get_mut(place) else { return };
        if location.props.iter().any(|p| p.id == id) {
            return;
        }
        location.props.push(crate::model::Prop { id, name: name.to_string(), description: secret.note.clone(), x: secret.x, y: secret.y, blocking: false, sprite: crate::base::MARKER_SPRITE.to_string(), actions, body: None, chest: None, size: 1 });
    }

    /// Takes things from a hero: "all" of it, the "gear" it wields and wears, or the things
    /// named. What is worn is taken off first. Gives what was taken, each as itself.
    pub fn seize_from(&mut self, hero: usize, what: &str, names: &[String]) -> Vec<Item> {
        self.ensure_bags();
        let (Some(character), Some(bag)) = (self.party.get_mut(hero), self.story.bags.get_mut(hero)) else { return Vec::new() };
        let what = what.trim().to_lowercase();
        let all = matches!(what.as_str(), "all" | "everything" | "все" | "всё");
        let gear = all || matches!(what.as_str(), "gear" | "weapons" | "arms" | "снаряжение" | "оружие");
        let wanted: Vec<String> = names.iter().map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).collect();
        let named = |name: &str| {
            let name = name.to_lowercase();
            wanted.iter().any(|w| name == *w || name.contains(w.as_str()) || w.contains(name.as_str()))
        };
        // What is worn comes off into the bag, to be taken from there.
        // A weapon taken off the main hand lets the spare one take its place: round again
        // until nothing more comes off.
        let mut more = true;
        while more {
            more = false;
            for slot in Slot::ALL {
                let Some(index) = worn(character, slot) else { continue };
                let shown = bag.worn_as.iter().find(|i| i.gear.as_deref() == Some(index.as_str())).map_or_else(|| gear_name(&index, false), |i| i.name.clone());
                if (gear || named(&shown) || named(&gear_name(&index, true))) && let Some(index) = take_off(character, slot) {
                    bag.stow(&index);
                    more = true;
                }
            }
        }
        if let Some(light) = bag.held.take() {
            if all || named(&light.name) {
                bag.inventory.push(light);
            } else {
                bag.held = Some(light);
            }
        }
        let is_gear = |item: &Item| item.gear.is_some() || matches!(item.kind.as_str(), "weapon" | "armor" | "armour" | "shield");
        let (taken, kept): (Vec<Item>, Vec<Item>) = std::mem::take(&mut bag.inventory).into_iter().partition(|item| all || (gear && is_gear(item)) || named(&item.name));
        bag.inventory = kept;
        bag.pack();
        let gone: Vec<String> = taken.iter().map(|i| i.name.clone()).collect();
        bag.quick.iter_mut().filter(|q| gone.contains(q)).for_each(String::clear);
        taken.into_iter().map(|item| Item { at: None, turned: false, ..item }).collect()
    }

    /// Puts the things kept for a container into it, wherever it now is.
    pub fn deliver_seized(&mut self) {
        let waiting = std::mem::take(&mut self.seized);
        for held in waiting {
            let places: Vec<String> = if held.place.is_empty() { self.locations.keys().cloned().collect() } else { vec![held.place.clone()] };
            let place = places.into_iter().find(|place| self.locations.get(place).is_some_and(|l| l.props.iter().any(|p| p.id == held.id)));
            let found = place.and_then(|place| self.locations.get_mut(&place)).and_then(|l| l.props.iter_mut().find(|p| p.id == held.id));
            match found {
                Some(prop) => prop.chest.get_or_insert_with(Default::default).items.extend(held.items),
                None => self.seized.push(held),
            }
        }
    }

    /// What has come over a hero and has not run out.
    pub fn statuses_of(&self, hero: &str) -> impl Iterator<Item = &crate::model::Status> {
        let now = self.clock;
        self.statuses.iter().filter(move |s| s.hero == hero && s.until.is_none_or(|u| u > now))
    }

    /// Whether something keeps the hero from walking: bound, asleep, paralysed.
    pub fn held_still(&self, hero: usize) -> bool {
        self.party.get(hero).is_some_and(|h| self.statuses_of(&h.name).any(|s| s.hold || s.condition.is_some_and(|c| c.holds())))
    }

    /// The conditions of the rules on a hero (by name) or a creature (by id).
    pub fn conditions_of(&self, who: &str) -> Vec<rules::Condition> {
        let mut found: Vec<rules::Condition> = self.statuses_of(who).filter_map(|s| s.condition).collect();
        found.dedup();
        found
    }
}

/// What a hero wears in a slot.
pub fn worn(hero: &Character, slot: Slot) -> Option<String> {
    match slot {
        Slot::Main => hero.weapons.first().cloned(),
        Slot::Spare => hero.weapons.get(1).cloned(),
        Slot::Shield => hero.shield.then(|| "shield".to_string()),
        Slot::Body => hero.armor.clone(),
    }
}

fn may_wear(hero: &Character, slot: Slot, index: &str) -> bool {
    let two_handed = |i: &str| srd().weapons.get(rules::gear(i).0).is_some_and(|w| w.two_handed);
    match (slot, gear_kind(index)) {
        // A two-handed weapon in hand leaves no hand for a shield, and the other way round.
        (Slot::Main, Some(Gear::Weapon)) => !(hero.shield && two_handed(index)),
        (Slot::Spare, Some(Gear::Weapon)) => true,
        (Slot::Shield, Some(Gear::Shield)) => !hero.weapons.first().is_some_and(|w| two_handed(w)),
        (Slot::Body, Some(Gear::Armor)) => true,
        _ => false,
    }
}

fn take_off(hero: &mut Character, slot: Slot) -> Option<String> {
    match slot {
        Slot::Main if !hero.weapons.is_empty() => Some(hero.weapons.remove(0)),
        Slot::Spare if hero.weapons.len() > 1 => Some(hero.weapons.remove(1)),
        Slot::Shield if hero.shield => {
            hero.shield = false;
            Some("shield".into())
        }
        Slot::Body => hero.armor.take(),
        _ => None,
    }
}

fn put_on(hero: &mut Character, slot: Slot, index: String) {
    match slot {
        Slot::Main => hero.weapons.insert(0, index),
        Slot::Spare => hero.weapons.insert(1.min(hero.weapons.len()), index),
        Slot::Shield => hero.shield = true,
        Slot::Body => hero.armor = Some(index),
    }
}

impl World {
    /// Moves a thing from where it was picked up to where it is put. Nothing changes when the
    /// move cannot be made: a thing that does not fit, gear that does not go in that slot.
    /// A thing put where another is worn swaps with it.
    pub fn arrange(&mut self, bag: usize, held: &Held, to: Spot) -> bool {
        self.ensure_bags();
        // Only one's own gear goes in and out of one's own bag.
        let own = |h: usize| h == bag;
        if matches!(held, Held::Worn(h, _) if !own(*h)) || matches!(to, Spot::Worn(h, _) if !own(h)) || bag >= self.story.bags.len() {
            return false;
        }
        // In a fight a hero changes gear only on their own turn: one thing for free, a
        // second for the action; armour takes too long to put on between blows.
        let gear = matches!(held, Held::Worn(..)) || matches!(to, Spot::Worn(..));
        let id = format!("hero_{bag}");
        let fighting = self.fight.as_ref().is_some_and(|f| f.index_of(&id).is_some());
        if fighting && gear {
            let armour = matches!(held, Held::Worn(_, Slot::Body)) || matches!(to, Spot::Worn(_, Slot::Body));
            let allowed = self.fight.as_ref().is_some_and(|f| f.actor().id == id && f.can_handle());
            if armour || !allowed {
                return false;
            }
        }
        // Cursed gear stays on: nothing comes off its slot, and nothing takes its place.
        let cursed = |h: usize, slot: Slot| {
            let Some(index) = self.party.get(h).and_then(|hero| worn(hero, slot)) else { return false };
            self.story.bags.get(h).is_some_and(|b| b.worn_as.iter().any(|i| i.cursed && i.gear.as_deref() == Some(index.as_str())))
        };
        if matches!(held, Held::Worn(h, slot) if cursed(*h, *slot)) || matches!(to, Spot::Worn(h, slot) if cursed(h, slot)) {
            return false;
        }
        let party = &mut self.party;
        let story = &mut self.story.bags[bag];
        let done = arrange_in(party, story, held, to);
        if done && fighting && gear {
            if let (Some(fight), Some(hero)) = (self.fight.as_mut(), self.party.get(bag)) {
                fight.handle();
                fight.refit(&id, hero);
            }
        }
        done
    }

    /// Lays a thing of a hero's bag on its side, or stands it up again, as in the old
    /// games' grids. Where it lies, if it still fits there; otherwise wherever it fits, or
    /// beside the bag. `false` for a thing that is the same either way.
    pub fn turn_item(&mut self, hero: usize, i: usize) -> bool {
        self.ensure_bags();
        let Some(bag) = self.story.bags.get_mut(hero) else { return false };
        let Some(item) = bag.inventory.get_mut(i) else { return false };
        let (w, h) = item.upright_size();
        if w == h {
            return false;
        }
        item.turned = !item.turned;
        let size = item.size();
        let at = item.at;
        if at.is_none_or(|at| !bag.fits(size, at, Some(i))) {
            bag.inventory[i].at = None;
            bag.inventory[i].at = bag.free_spot(size, Some(i));
        }
        true
    }

    /// Puts a thing of a hero's bag on a quick slot, by its name; an empty name clears it.
    pub fn set_quick(&mut self, hero: usize, slot: usize, name: &str) {
        self.ensure_bags();
        let Some(bag) = self.story.bags.get_mut(hero) else { return };
        if slot >= QUICK_SLOTS {
            return;
        }
        bag.quick.resize(QUICK_SLOTS, String::new());
        // A thing sits on one slot only.
        for other in bag.quick.iter_mut().filter(|q| q.as_str() == name) {
            other.clear();
        }
        bag.quick[slot] = name.trim().to_string();
    }

    /// The thing on a quick slot, as its place in the bag, if the hero still has one.
    pub fn quick_item(&self, hero: usize, slot: usize) -> Option<usize> {
        let bag = self.story.bags.get(hero)?;
        let name = bag.quick.get(slot).filter(|n| !n.is_empty())?;
        bag.inventory.iter().position(|i| &i.name == name)
    }

    /// Heroes carry two weapons in reach; what else they started with goes into their bag.
    pub fn tidy_gear(&mut self) {
        self.ensure_bags();
        for h in 0..self.party.len() {
            while self.party[h].weapons.len() > 2 {
                let extra = self.party[h].weapons.remove(2);
                self.story.bags[h].stow(&extra);
            }
            self.story.bags[h].pack();
        }
    }
}

fn arrange_in(party: &mut [Character], story: &mut Bag, held: &Held, to: Spot) -> bool {
    {
        match (held.clone(), to) {
            (Held::Item(i), Spot::Bag(x, y)) => {
                let Some(item) = story.inventory.get(i) else { return false };
                let size = item.size();
                if x + size.0 > BAG_W || y + size.1 > BAG_H {
                    return false;
                }
                // Put down on one other thing, it takes that one's place, which is lifted out.
                match story.overlapped(size, (x, y), Some(i)).as_slice() {
                    [] => {}
                    [other] => story.inventory[*other].at = None,
                    _ => return false,
                }
                story.inventory[i].at = Some((x, y));
                true
            }
            (Held::Item(i), Spot::Worn(h, Slot::Shield)) if story.inventory.get(i).is_some_and(|item| item.light > 0) && h < party.len() => {
                // A torch or a lamp is carried in the hand a shield would be.
                let before = story.inventory[i].at;
                let mut item = story.inventory.remove(i);
                if item.count > 1 {
                    let mut rest = item.clone();
                    rest.count -= 1;
                    story.inventory.insert(i, rest);
                    item.count = 1;
                }
                item.at = None;
                if party[h].shield {
                    party[h].shield = false;
                    story.stow("shield");
                }
                if let Some(mut old) = story.held.take() {
                    old.at = before.filter(|spot| story.fits(old.size(), *spot, None));
                    story.inventory.push(old);
                }
                story.held = Some(item);
                story.pack();
                true
            }
            (Held::Item(i), Spot::Worn(h, slot)) => {
                let Some(index) = story.inventory.get(i).and_then(|item| item.gear.clone()) else { return false };
                let Some(hero) = party.get_mut(h) else { return false };
                let mut trial = hero.clone();
                let old = take_off(&mut trial, slot);
                if !may_wear(&trial, slot, &index) {
                    return false;
                }
                // What was worn goes where the new thing lay, or wherever it fits.
                let had = story.inventory.remove(i);
                if let Some(old) = &old {
                    story.stow(old);
                    let last = story.inventory.len() - 1;
                    if let Some(at) = had.at
                        && story.fits(gear_size(old), at, Some(last))
                    {
                        story.inventory[last].at = Some(at);
                    }
                }
                if !had.name.eq_ignore_ascii_case(&gear_name(&index, false)) {
                    story.worn_as.push(had);
                }
                put_on(&mut trial, slot, index);
                *party.get_mut(h).expect("checked above") = trial;
                true
            }
            (Held::Worn(h, slot), Spot::Bag(x, y)) if slot == Slot::Shield && story.held.is_some() => {
                // A light taken out of the hand goes back into the bag.
                let _ = h;
                let size = story.held.as_ref().map_or((1, 1), Item::size);
                if x + size.0 > BAG_W || y + size.1 > BAG_H || story.overlapped(size, (x, y), None).len() > 1 {
                    return false;
                }
                if let Some(other) = story.overlapped(size, (x, y), None).first() {
                    story.inventory[*other].at = None;
                }
                let Some(mut item) = story.held.take() else { return false };
                item.at = Some((x, y));
                story.inventory.push(item);
                true
            }
            (Held::Worn(h, slot), Spot::Bag(x, y)) => {
                let Some(index) = party.get(h).and_then(|hero| worn(hero, slot)) else { return false };
                let size = gear_size(&index);
                if x + size.0 > BAG_W || y + size.1 > BAG_H {
                    return false;
                }
                match story.overlapped(size, (x, y), None).as_slice() {
                    [] => {}
                    [other] => story.inventory[*other].at = None,
                    _ => return false,
                }
                let hero = party.get_mut(h).expect("checked above");
                take_off(hero, slot);
                story.stow(&index);
                if let Some(item) = story.inventory.last_mut() {
                    item.at = Some((x, y));
                }
                true
            }
            (Held::Worn(h, from), Spot::Worn(to_hero, to)) if h == to_hero => {
                // Between the two weapon slots the weapons change places.
                let Some(hero) = party.get_mut(h) else { return false };
                if matches!((from, to), (Slot::Main, Slot::Spare) | (Slot::Spare, Slot::Main)) && hero.weapons.len() > 1 {
                    hero.weapons.swap(0, 1);
                    return true;
                }
                false
            }
            _ => false,
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        let draft: crate::WorldDraft = serde_json::from_str(&crate::fake::world("bag")).unwrap();
        let mut w = crate::build_world(&draft, "bag", "English").unwrap().0;
        let fighter = srd().class("fighter").unwrap();
        let skills: Vec<String> = fighter.skill_options.iter().take(fighter.skill_picks).cloned().collect();
        w.party.push(Character::create("Ann", "", "human", "fighter", [15, 14, 13, 12, 10, 8], &skills, &[]).unwrap());
        w.ensure_bags();
        w
    }

    fn named(name: &str) -> Item {
        Item { name: name.into(), description: String::new(), count: 1, gear: gear_named(name), at: None, ..Default::default() }
    }

    #[test]
    fn things_take_cells_by_their_shape() {
        assert_eq!(named("Ash ring").size(), (1, 1));
        assert_eq!(named("Old map").size(), (1, 2));
        assert_eq!(named("Longsword").size(), (1, 3));
        assert_eq!(named("Chain mail").size(), (2, 3));
        assert_eq!(named("Shield").size(), (2, 2));
        assert_eq!(named("Зелье лечения").size(), (1, 1));
    }

    #[test]
    fn the_masters_words_for_gear_are_read_in_either_language() {
        assert_eq!(gear_named("longsword").as_deref(), Some("longsword"));
        assert_eq!(gear_named("Щит").as_deref(), Some("shield"));
        assert_eq!(gear_named("A strange idol"), None);
    }

    #[test]
    fn things_given_fill_the_bag_down_each_column_and_never_overlap() {
        let mut w = world();
        for name in ["Longsword", "Ash ring", "Chain mail", "Old map", "Shield"] {
            w.story.bags[0].inventory.push(named(name));
        }
        w.story.bags[0].pack();
        let at: Vec<_> = w.story.bags[0].inventory.iter().map(|i| i.at.unwrap()).collect();
        assert_eq!(at, [(0, 0), (0, 3), (0, 4), (1, 0), (1, 2)]);
        for x in 0..BAG_W {
            for y in 0..BAG_H {
                let on = w.story.bags[0].inventory.iter().filter(|i| covers(i.at.unwrap(), i.size(), (x, y))).count();
                assert!(on <= 1, "two things on {x},{y}");
            }
        }
    }

    #[test]
    fn a_thing_moves_only_where_it_fits() {
        let mut w = world();
        w.story.bags[0].inventory = vec![named("Longsword"), named("Ash ring")];
        w.story.bags[0].pack();
        assert!(!w.arrange(0, &Held::Item(0), Spot::Bag(11, BAG_H - 2)), "past the bottom");
        assert!(w.arrange(0, &Held::Item(0), Spot::Bag(11, BAG_H - 3)));
        assert_eq!(w.story.bags[0].item_at((11, BAG_H - 1)), Some(0));
    }

    #[test]
    fn a_sword_of_the_masters_own_is_wielded_and_comes_back_as_itself() {
        let mut w = world();
        w.apply(&crate::story::read_effects(&[serde_json::json!({ "op": "give", "name": "Керамический меч Стража", "kind": "weapon" })], &mut Vec::new()), None);
        let i = w.story.bags[0].inventory.iter().position(|i| i.name == "Керамический меч Стража").unwrap();
        assert_eq!(w.story.bags[0].inventory[i].gear.as_deref(), Some("longsword"));
        assert!(w.arrange(0, &Held::Item(i), Spot::Worn(0, Slot::Main)));
        assert_eq!(w.party[0].weapons[0], "longsword");
        assert!(w.story.bags[0].inventory.iter().all(|i| i.name != "Керамический меч Стража"));
        let free = w.story.bags[0].free_spot((1, 3), None).unwrap();
        assert!(w.arrange(0, &Held::Worn(0, Slot::Main), Spot::Bag(free.0, free.1)));
        assert!(w.story.bags[0].inventory.iter().any(|i| i.name == "Керамический меч Стража"));
    }

    #[test]
    fn in_a_fight_one_thing_is_handled_for_free_and_armour_stays_on() {
        let mut w = world();
        w.apply(&crate::story::read_effects(&[serde_json::json!({ "op": "attitude", "id": "cat", "attitude": "hostile" })], &mut Vec::new()), None);
        w.start_fight(rules::Rng::seeded(1));
        let fight = w.fight.as_mut().unwrap();
        fight.turn = fight.order.iter().position(|i| *i == 0).unwrap();
        fight.combatants[0].action_left = true;
        fight.combatants[0].handled = false;
        // The two weapons change hands for free; the fighter's first strike follows.
        let second = w.party[0].weapons[1].clone();
        let free = w.story.bags[0].free_spot((1, 3), None).unwrap();
        assert!(w.arrange(0, &Held::Worn(0, Slot::Main), Spot::Bag(free.0, free.1)));
        let fight = w.fight.as_ref().unwrap();
        assert!(fight.combatants[0].handled && fight.combatants[0].action_left);
        assert_eq!(w.party[0].weapons[0], second);
        // A second handling takes the action; a third cannot be done; armour not at all.
        let i = w.story.bags[0].inventory.iter().position(|i| i.gear.is_some()).unwrap();
        assert!(w.arrange(0, &Held::Item(i), Spot::Worn(0, Slot::Spare)));
        assert!(!w.fight.as_ref().unwrap().combatants[0].action_left);
        let free = w.story.bags[0].free_spot((1, 3), None).unwrap();
        assert!(!w.arrange(0, &Held::Worn(0, Slot::Main), Spot::Bag(free.0, free.1)));
        assert!(!w.arrange(0, &Held::Worn(0, Slot::Body), Spot::Bag(0, 5)));
        // A quick slot holds a thing by name.
        w.set_quick(0, 2, "Potion");
        assert_eq!(w.quick_item(0, 2), None);
    }

    #[test]
    fn a_night_needs_safety_and_food_and_coins_lie_in_a_heap() {
        let mut w = world();
        w.outfit(0);
        assert_eq!(w.story.bags[0].gold, 15);
        assert_eq!(w.can_rest_long(), Ok(()));
        w.eat_rations();
        w.eat_rations();
        assert_eq!(w.can_rest_long(), Err(RestTrouble::NoRation));
        w.table.difficulty = crate::model::Difficulty::Casual;
        assert_eq!(w.can_rest_long(), Ok(()));
        w.apply(&crate::story::read_effects(&[serde_json::json!({ "op": "attitude", "id": "cat", "attitude": "hostile" })], &mut Vec::new()), None);
        assert_eq!(w.can_rest_long(), Err(RestTrouble::NotSafe));
        // Coins are laid down as a heap and go back into a purse, not a bag.
        assert!(w.drop_gold(0, 10, (3, 3)) && w.drop_gold(0, 99, (3, 3)));
        assert_eq!((w.story.bags[0].gold, w.here().items.last().unwrap().item.count), (0, 15));
        let n = w.here().items.len() - 1;
        let things = w.story.bags[0].inventory.len();
        assert!(w.pick_up(0, n));
        assert_eq!((w.story.bags[0].gold, w.story.bags[0].inventory.len()), (15, things));
        // The master pays and takes; the clock moves on to the hour it names.
        w.apply(&crate::story::read_effects(&[serde_json::json!({ "op": "gold", "amount": -5 }), serde_json::json!({ "op": "light", "light": "night" }), serde_json::json!({ "op": "time", "hours": 1 })], &mut Vec::new()), None);
        assert_eq!(w.story.bags[0].gold, 10);
        assert_eq!(w.time(), (1, 22, 0));
        assert_eq!((w.daylight(), w.here().light.as_str()), ("night", "night"));
    }

    #[test]
    fn armour_put_on_changes_the_heros_armour_class_and_the_old_coat_goes_in_the_bag() {
        let mut w = world();
        let before = w.party[0].ac();
        assert_eq!(w.party[0].armor.as_deref(), Some("chain-mail"));
        w.story.bags[0].inventory = vec![named("Leather armor")];
        w.story.bags[0].pack();
        assert!(w.arrange(0, &Held::Item(0), Spot::Worn(0, Slot::Body)));
        assert_eq!(w.party[0].armor.as_deref(), Some("leather-armor"));
        assert!(w.party[0].ac() < before);
        assert_eq!(w.story.bags[0].inventory.len(), 1);
        assert_eq!(w.story.bags[0].inventory[0].gear.as_deref(), Some("chain-mail"));
        assert!(w.story.bags[0].inventory[0].at.is_some());
    }

    #[test]
    fn a_weapon_taken_off_lies_where_it_was_put_and_a_ring_cannot_be_wielded() {
        let mut w = world();
        let sword = w.party[0].weapons[0].clone();
        assert!(w.arrange(0, &Held::Worn(0, Slot::Main), Spot::Bag(5, 2)));
        assert!(!w.party[0].weapons.contains(&sword));
        assert_eq!(w.story.bags[0].item_at((5, 4)), Some(0));
        w.story.bags[0].inventory.push(named("Ash ring"));
        w.story.bags[0].pack();
        assert!(!w.arrange(0, &Held::Item(1), Spot::Worn(0, Slot::Main)));
        assert!(w.arrange(0, &Held::Item(0), Spot::Worn(0, Slot::Main)));
        assert_eq!(w.party[0].weapons[0], sword);
    }

    #[test]
    fn a_shield_and_a_two_handed_weapon_do_not_go_together() {
        let mut w = world();
        assert!(w.party[0].shield);
        w.story.bags[0].inventory = vec![named("Greatsword")];
        w.story.bags[0].pack();
        assert!(!w.arrange(0, &Held::Item(0), Spot::Worn(0, Slot::Main)));
        assert!(w.arrange(0, &Held::Worn(0, Slot::Shield), Spot::Bag(6, 0)));
        assert!(w.arrange(0, &Held::Item(0), Spot::Worn(0, Slot::Main)));
    }

    #[test]
    fn a_thing_put_down_on_another_lifts_that_one_as_in_the_old_games() {
        let mut w = world();
        w.story.bags[0].inventory = vec![named("Longsword"), named("Ash ring")];
        w.story.bags[0].pack();
        let ring_at = w.story.bags[0].inventory[1].at.unwrap();
        // The ring onto the sword: the sword comes up.
        assert!(w.arrange(0, &Held::Item(1), Spot::Bag(0, 1)));
        assert_eq!(w.story.bags[0].inventory[1].at, Some((0, 1)));
        assert_eq!(w.story.bags[0].inventory[0].at, None);
        let _ = ring_at;
        // Onto two things at once, nothing happens.
        w.story.bags[0].inventory.push(named("Old map"));
        w.story.bags[0].inventory[0].at = Some((5, 0));
        w.story.bags[0].inventory[2].at = Some((5, 3));
        let map = w.story.bags[0].inventory[2].clone();
        let _ = map;
        w.story.bags[0].inventory.push(named("Chain mail"));
        w.story.bags[0].inventory[3].at = Some((8, 0));
        assert!(!w.arrange(0, &Held::Item(3), Spot::Bag(5, 1)), "over the sword and the map");
    }

    #[test]
    fn a_torch_is_carried_in_the_shield_hand_and_a_potion_heals() {
        let mut w = world();
        w.story.bags[0].inventory = vec![Item { name: "Torch".into(), count: 1, light: 4, kind: "light".into(), ..Default::default() }];
        w.story.bags[0].pack();
        assert!(w.party[0].shield);
        assert!(w.arrange(0, &Held::Item(0), Spot::Worn(0, Slot::Shield)));
        assert!(!w.party[0].shield, "the shield went into the bag");
        assert_eq!(w.held_light(0).map(|i| i.name.as_str()), Some("Torch"));
        assert!(w.story.bags[0].inventory.iter().any(|i| i.gear.as_deref() == Some("shield")));
        w.party[0].hp = 3;
        w.story.bags[0].inventory.push(Item { name: "Potion".into(), count: 2, heal: "2d4+2".into(), ..Default::default() });
        let at = w.story.bags[0].inventory.len() - 1;
        assert!(matches!(w.use_item(0, at, &mut rules::Rng::seeded(1)), Used::Healed(n) if n > 0));
        assert_eq!(w.story.bags[0].inventory[at].count, 1);
    }

    fn effects(json: serde_json::Value) -> Vec<crate::story::Effect> {
        let mut notes = Vec::new();
        crate::story::read_effects(json.as_array().unwrap(), &mut notes)
    }

    #[test]
    fn a_locked_chest_opens_to_its_key_and_yields_to_force_or_skill() {
        let mut w = world();
        let (x, y) = w.player.cell();
        w.apply(&effects(serde_json::json!([{ "op": "spawn", "kind": "prop", "id": "strongbox", "name": "Chest", "x": x + 1, "y": y, "lock": 12, "key": "Iron key", "contents": [{ "name": "Gold ring" }, { "name": "Potion", "heal": "2d4" }] }])), None);
        assert!(w.here().props.iter().any(|p| p.chest.as_ref().is_some_and(|c| c.items.len() == 2)));
        let mut rng = rules::Rng::seeded(3);
        assert_eq!(w.open_chest(0, "strongbox", Opening::Open, &mut rng), Some(Opened::Locked));
        w.story.bags[0].inventory.push(named("Iron key"));
        assert_eq!(w.open_chest(0, "strongbox", Opening::Open, &mut rng), Some(Opened::Took(vec!["Gold ring".into(), "Potion".into()])));
        assert!(w.story.bags[0].inventory.iter().any(|i| i.name == "Potion" && i.heal == "2d4"));
        // Opened, it stays open and empty.
        assert_eq!(w.open_chest(0, "strongbox", Opening::Open, &mut rng), Some(Opened::Took(vec![])));
        // Without a key, enough tries at the lock get it open.
        w.apply(&effects(serde_json::json!([{ "op": "spawn", "kind": "prop", "id": "box", "x": x, "y": y + 1, "lock": 10, "contents": [{ "name": "Coin" }] }])), None);
        let opened = (0..40).any(|_| matches!(w.open_chest(0, "box", Opening::Force, &mut rng), Some(Opened::Took(_))));
        assert!(opened);
    }

    #[test]
    fn a_hidden_door_is_seen_by_a_sharp_eye_and_a_trap_bites_whoever_steps_on_it_unseen() {
        let mut w = world();
        let (x, y) = w.player.cell();
        w.apply(&effects(serde_json::json!([
            { "op": "secret", "x": x + 1, "y": y, "dc": 5, "kind": "hidden", "note": "a draught from the wall", "effects": [{ "op": "give", "name": "Old key" }] },
            { "op": "secret", "x": x, "y": y, "dc": 30, "kind": "trap", "note": "a needle", "effects": [{ "op": "damage", "amount": "3" }] }
        ])), None);
        let before = w.party[0].hp;
        let told = w.notice();
        assert!(told.contains(&"a draught from the wall".to_string()) && told.contains(&"a needle".to_string()));
        assert!(w.story.bags[0].inventory.iter().any(|i| i.name == "Old key"));
        assert!(w.party[0].hp < before, "the trap went off underfoot");
        assert!(w.notice().is_empty(), "each is found once");
    }

    #[test]
    fn the_two_weapon_slots_swap() {
        let mut w = world();
        let (a, b) = (w.party[0].weapons[0].clone(), w.party[0].weapons[1].clone());
        assert!(w.arrange(0, &Held::Worn(0, Slot::Spare), Spot::Worn(0, Slot::Main)));
        assert_eq!(w.party[0].weapons[..2], [b, a]);
    }

    #[test]
    fn heroes_keep_two_weapons_in_reach_and_the_rest_go_in_the_bag() {
        let mut w = world();
        w.party[0].weapons.push("handaxe".into());
        w.party[0].weapons.push("dagger".into());
        w.tidy_gear();
        assert_eq!(w.party[0].weapons.len(), 2);
        assert_eq!(w.story.bags[0].inventory.iter().filter(|i| i.gear.is_some()).count(), 2);
    }
}

/// Whether a thing is the ration every hero sets out with, in either language.
pub fn is_ration(name: &str) -> bool {
    matches!(name.trim().to_lowercase().as_str(), "паёк" | "паек" | "ration" | "rations")
}

/// A thing the master has not drawn yet, as it is asked to draw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Undrawn {
    pub name: String,
    pub description: String,
    pub kind: String,
    /// Cells across and down as it stands: the picture is drawn to fill them.
    pub size: (u8, u8),
}

/// The master's picture of a thing, and the cells it says the thing takes.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ThingPicture {
    pub name: String,
    pub size: serde_json::Value,
    pub rows: Vec<String>,
}

#[derive(serde::Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ThingsDraft {
    pub things: Vec<ThingPicture>,
}

impl World {
    /// Every thing in the world that can be held: in bags and hands, on the ground, in
    /// chests, in shops and in companions' packs.
    fn every_item_mut(&mut self, mut each: impl FnMut(&mut Item)) {
        for bag in &mut self.story.bags {
            bag.inventory.iter_mut().chain(bag.held.iter_mut()).chain(bag.worn_as.iter_mut()).for_each(&mut each);
        }
        self.story.inventory.iter_mut().for_each(&mut each);
        for place in self.locations.values_mut() {
            place.items.iter_mut().map(|l| &mut l.item).for_each(&mut each);
            place.props.iter_mut().filter_map(|p| p.chest.as_mut()).flat_map(|c| c.items.iter_mut()).for_each(&mut each);
            place.creatures.iter_mut().flat_map(|c| c.stock.iter_mut().chain(c.wares.iter_mut())).for_each(&mut each);
        }
        for companion in &mut self.companions {
            companion.weapon.iter_mut().chain(companion.armor.iter_mut()).chain(companion.pack.iter_mut()).for_each(&mut each);
        }
    }

    fn every_item(&self, mut each: impl FnMut(&Item)) {
        for bag in &self.story.bags {
            bag.inventory.iter().chain(bag.held.iter()).chain(bag.worn_as.iter()).for_each(&mut each);
        }
        self.story.inventory.iter().for_each(&mut each);
        // The place the party is in before the others: what is in front of it is drawn first.
        let here = self.locations.get(&self.current);
        for place in here.into_iter().chain(self.locations.iter().filter(|(id, _)| **id != self.current).map(|(_, l)| l)) {
            place.items.iter().map(|l| &l.item).for_each(&mut each);
            place.props.iter().filter_map(|p| p.chest.as_ref()).flat_map(|c| c.items.iter()).for_each(&mut each);
            place.creatures.iter().flat_map(|c| c.stock.iter().chain(c.wares.iter())).for_each(&mut each);
        }
        for companion in &self.companions {
            companion.weapon.iter().chain(companion.armor.iter()).chain(companion.pack.iter()).for_each(&mut each);
        }
    }

    /// Things with no picture of the master's yet, the ones in the heroes' hands first, at
    /// most `most` of them and none of those in `skip` (asked already).
    pub fn undrawn_things(&self, skip: &[String], most: usize) -> Vec<Undrawn> {
        let mut found: Vec<Undrawn> = Vec::new();
        self.every_item(|item| {
            let name = item.name.trim();
            if found.len() >= most || !item.rows.is_empty() || name.is_empty() || self.is_standard(item) {
                return;
            }
            let lower = name.to_lowercase();
            if skip.iter().any(|s| s.to_lowercase() == lower) || found.iter().any(|f| f.name.to_lowercase() == lower) {
                return;
            }
            found.push(Undrawn { name: name.to_string(), description: item.description.clone(), kind: item.kind.clone(), size: item.upright_size() });
        });
        found
    }

    /// Puts the master's pictures on every thing of that name still undrawn, at the size the
    /// master gave (gear of the rules keeps its own size), and finds each a place in the bag
    /// again. Gives how many things were drawn.
    pub fn draw_things(&mut self, drawn: &[ThingPicture]) -> usize {
        let mut count = 0;
        for picture in drawn {
            let wanted = picture.name.trim().to_lowercase();
            let has_pixels = picture.rows.iter().any(|r| r.chars().any(|c| c != '0' && c != ' '));
            if wanted.is_empty() || !has_pixels {
                continue;
            }
            let size = match &picture.size {
                serde_json::Value::Array(wh) if wh.len() == 2 => wh[0].as_u64().zip(wh[1].as_u64()).map(|(w, h)| (w.clamp(1, 4) as u8, h.clamp(1, 4) as u8)),
                _ => None,
            };
            self.every_item_mut(|item| {
                if item.rows.is_empty() && item.name.trim().to_lowercase() == wanted {
                    item.rows = picture.rows.clone();
                    if item.gear.is_none()
                        && let Some(size) = size
                    {
                        item.size_cells = Some(size);
                    }
                    count += 1;
                }
            });
        }
        for bag in &mut self.story.bags {
            bag.pack();
        }
        count
    }
}
