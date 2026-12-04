//! The saved shape of a world.

use crate::party::{PendingCheck, Stats};
use crate::story::{Action, Story};
use rules::character::LevelUp;
use rules::{Character, Encounter};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Side of a map cell in pixels.
pub const TILE: u32 = 16;
/// A location fills the screen exactly: 30 by 16 cells, with a strip left for the interface.
/// The size of an ordinary place, in cells.
pub const MAP_W: usize = 30;
pub const MAP_H: usize = 16;
/// The size of a large place: a town, a forest, a warren of caves. Nothing is larger.
pub const MAX_W: usize = 60;
pub const MAX_H: usize = 32;

/// Most colours a world may use, counting the transparent index 0.
pub const PALETTE_MAX: usize = 32;

/// Palette indices are written as one character each: `0`–`9`, then `a`–`v`.
pub fn index_of(ch: char) -> Option<u8> {
    match ch {
        '0'..='9' => Some(ch as u8 - b'0'),
        'a'..='v' => Some(ch as u8 - b'a' + 10),
        _ => None,
    }
}

pub fn char_of(index: u8) -> char {
    if index < 10 { (b'0' + index) as char } else { (b'a' + index - 10) as char }
}

/// The colours of a world. Index 0 is always transparent and is not stored.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Palette {
    /// Colour of index 1, 2, … as red, green, blue.
    pub colors: Vec<[u8; 3]>,
}

impl Palette {
    /// Number of indices in use, counting index 0.
    pub fn len(&self) -> usize {
        self.colors.len() + 1
    }

    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }

    /// The colour of an index; transparent for 0 and for indices past the end.
    pub fn rgba(&self, index: u8) -> [u8; 4] {
        match index.checked_sub(1).and_then(|i| self.colors.get(i as usize)) {
            Some([r, g, b]) => [*r, *g, *b, 255],
            None => [0, 0, 0, 0],
        }
    }
}

/// A picture as rows of palette index characters, all rows the same length.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Sprite {
    pub rows: Vec<String>,
}

impl Sprite {
    pub fn width(&self) -> u32 {
        self.rows.first().map_or(0, |r| r.len() as u32)
    }

    pub fn height(&self) -> u32 {
        self.rows.len() as u32
    }

    pub fn index_at(&self, x: u32, y: u32) -> u8 {
        self.rows.get(y as usize).and_then(|r| r.as_bytes().get(x as usize)).and_then(|b| index_of(*b as char)).unwrap_or(0)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct TileDef {
    pub name: String,
    pub walkable: bool,
    pub sprite: Sprite,
    /// What can be done with every cell of this ground — cut a tree, swim the water, climb
    /// the rock — as the master wrote it: "self" for the cell's x and y is the cell acted on.
    #[serde(default)]
    pub actions: Vec<crate::story::ActionDraft>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Prop {
    pub id: String,
    pub name: String,
    pub description: String,
    pub x: usize,
    pub y: usize,
    pub blocking: bool,
    pub sprite: String,
    /// What the players can do with it without asking the game master.
    #[serde(default)]
    pub actions: Vec<Action>,
    /// When this is the body of a creature that died: the creature, to rise again if the
    /// story brings it back.
    #[serde(default)]
    pub body: Option<Box<Creature>>,
    /// When this holds things: a chest, a crate, a corpse's purse.
    #[serde(default)]
    pub chest: Option<Chest>,
    /// How many cells across and down it takes.
    #[serde(default = "one_cell")]
    pub size: u8,
}

/// What a container holds, and how it is shut.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Chest {
    pub items: Vec<crate::story::Item>,
    /// How hard the lock is to pick, or the lid to force; none when it is not locked.
    pub lock: i32,
    /// The name of the key that opens it, if any.
    pub key: String,
    pub open: bool,
}

/// Something hidden in a place: a secret door, a cache, a trap. Found by a sharp eye when
/// the party comes near, or — a trap — by stepping on it.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Secret {
    pub x: usize,
    pub y: usize,
    /// How hard it is to notice.
    pub dc: i32,
    /// "hidden" for what is found by looking, "trap" for what goes off underfoot.
    pub kind: String,
    /// What it is, in a few words, told when it is found.
    pub note: String,
    /// What finding it, or setting it off, does.
    #[serde(default)]
    pub effects: Vec<crate::story::Effect>,
    #[serde(default)]
    pub found: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Attitude {
    Friendly,
    #[default]
    Neutral,
    Hostile,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Creature {
    pub id: String,
    pub name: String,
    pub description: String,
    pub x: usize,
    pub y: usize,
    pub sprite: String,
    pub attitude: Attitude,
    #[serde(default)]
    pub actions: Vec<Action>,
    /// The SRD monster whose numbers it fights with, when it is one.
    #[serde(default)]
    pub monster: Option<String>,
    /// Fighting numbers of its own, for creatures the SRD does not have.
    #[serde(default)]
    pub stats: Option<Stats>,
    /// How many of them the master said there are; 0 leaves the number to the game, which
    /// matches a hostile pack to the party.
    #[serde(default)]
    pub count: u8,
    /// The pack has been counted out: the others of its kind already stand here.
    #[serde(default)]
    pub mustered: bool,
    /// Everything a shopkeeper has to sell, as the master gave it; empty for anyone else.
    #[serde(default)]
    pub stock: Vec<crate::story::Item>,
    /// What is laid out today.
    #[serde(default)]
    pub wares: Vec<crate::story::Item>,
    /// The day the wares were laid out.
    #[serde(default)]
    pub shop_day: u32,
    /// The faction it belongs to, by id; empty for none.
    #[serde(default)]
    pub faction: String,
    /// Hit points lost outside a fight: it goes into the next one that much weaker.
    #[serde(default)]
    pub hurt: i32,
    /// How haggling moved the prices today, in hundredths.
    #[serde(default)]
    pub haggle: i8,
    /// What this one thinks of the party, -3 (hates them) to 3 (would do anything for them):
    /// it sways what they can talk it into and what it asks for its wares.
    #[serde(default, skip_serializing_if = "is_zero_i8")]
    pub regard: i8,
    /// How the master set its prices for good, in hundredths: -20 a fifth cheaper.
    #[serde(default, skip_serializing_if = "is_zero_i16")]
    pub markup: i16,
    #[serde(default)]
    pub haggled: bool,
    /// What it says by itself, every `every` seconds, in turn or at random.
    #[serde(default)]
    pub lines: Vec<String>,
    #[serde(default)]
    pub every: i64,
    #[serde(default)]
    pub random_lines: bool,
    /// The next line in turn.
    #[serde(default)]
    pub said: usize,
    /// How many cells across and down it takes, from its own cell to the right and down: a
    /// boss may take three.
    #[serde(default = "one_cell")]
    pub size: u8,
}

fn one_cell() -> u8 {
    1
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Exit {
    pub x: usize,
    pub y: usize,
    /// Id of the location, drawn or still a stub, this exit leads to.
    pub to: String,
    pub label: String,
}

/// A place that is known to exist but has not been drawn yet.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Stub {
    pub name: String,
    pub description: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Location {
    pub name: String,
    pub description: String,
    /// One character per cell; `legend` says which tile a character stands for.
    pub map: Vec<String>,
    pub legend: BTreeMap<char, String>,
    pub spawn: (usize, usize),
    pub props: Vec<Prop>,
    pub creatures: Vec<Creature>,
    pub exits: Vec<Exit>,
    /// How dangerous it is to linger here, 0 (safe) to 5.
    #[serde(default)]
    pub danger: u8,
    /// Those who may wander in: each drawn by the master when the place was.
    #[serde(default)]
    pub wanderers: Vec<Wanderer>,
    /// Things that may happen here that are not fights, a few lines each, used up one by one.
    #[serde(default)]
    pub finds: Vec<String>,
    /// The hour and the light of the place: day, dusk, night or dark. Empty is day.
    #[serde(default)]
    pub light: String,
    /// The sky over the place: clear, sun, rain, storm, snow or fog. Empty is clear.
    #[serde(default)]
    pub weather: String,
    /// What has been left on the ground.
    #[serde(default)]
    pub marks: Vec<Mark>,
    /// Things lying on the ground, dropped or left by the story.
    #[serde(default)]
    pub items: Vec<Lying>,
    /// What is hidden here.
    #[serde(default)]
    pub secrets: Vec<Secret>,
    /// The mood of the music here, as the master set it: calm, explore, tense, battle, boss,
    /// mystery, horror, sad, tavern, triumph, dungeon. Empty lets the game choose.
    #[serde(default)]
    pub mood: String,
    /// The cells the party has seen, one row of bits to a row of the map: in the dark, what
    /// was never seen stays black.
    #[serde(default)]
    pub seen: Vec<u64>,
}

/// A thing lying on a cell of a place.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Lying {
    pub x: usize,
    pub y: usize,
    pub item: crate::story::Item,
}

/// Something left on the ground of a cell.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Hash)]
pub struct Mark {
    pub x: usize,
    pub y: usize,
    /// What it is, in the master's words: blood, scorch, puddle, dung, ash…
    pub kind: String,
    /// A colour the master gave, as #rrggbb; empty to take it from the kind.
    #[serde(default)]
    pub color: String,
}

/// A movement someone makes, for every player to see once.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Cue {
    pub seq: u64,
    pub place: String,
    /// A creature or prop id, a hero's name, or "party".
    pub id: String,
    pub motion: String,
    /// The heroes who feel it, by name; everyone in the place when empty.
    #[serde(default)]
    pub who: Vec<String>,
}

impl Location {
    /// Cells across and down: what its map holds.
    pub fn size(&self) -> (usize, usize) {
        (self.map.first().map_or(MAP_W, |row| row.chars().count()).clamp(1, MAX_W), self.map.len().clamp(1, MAX_H))
    }

    pub fn tile_id(&self, x: usize, y: usize) -> Option<&str> {
        let ch = *self.map.get(y)?.as_bytes().get(x)? as char;
        self.legend.get(&ch).map(String::as_str)
    }

    /// Whether a cell cannot be walked into: outside the map, a solid tile, or something
    /// standing there.
    pub fn blocked(&self, x: i32, y: i32, tiles: &BTreeMap<String, TileDef>) -> bool {
        let (w, h) = self.size();
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return true;
        }
        let (x, y) = (x as usize, y as usize);
        let solid = self.tile_id(x, y).and_then(|id| tiles.get(id)).is_none_or(|t| !t.walkable);
        // Something large covers its own cell and those to the right and below it.
        let covers = |cx: usize, cy: usize, size: u8| (cx..cx + size.max(1) as usize).contains(&x) && (cy..cy + size.max(1) as usize).contains(&y);
        solid || self.props.iter().any(|p| p.blocking && covers(p.x, p.y, p.size)) || self.creatures.iter().any(|c| covers(c.x, c.y, c.size))
    }

    /// The creature or thing that covers a cell, by id: creatures first.
    pub fn thing_covering(&self, x: usize, y: usize) -> Option<&str> {
        let covers = |cx: usize, cy: usize, size: u8| (cx..cx + size.max(1) as usize).contains(&x) && (cy..cy + size.max(1) as usize).contains(&y);
        self.creatures.iter().find(|c| covers(c.x, c.y, c.size)).map(|c| c.id.as_str()).or_else(|| self.props.iter().find(|p| covers(p.x, p.y, p.size)).map(|p| p.id.as_str()))
    }

    pub fn exit_at(&self, x: usize, y: usize) -> Option<&Exit> {
        self.exits.iter().find(|e| e.x == x && e.y == y)
    }
}

/// Where the player stands, in pixels from the top-left corner of the location.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Player {
    pub x: f32,
    pub y: f32,
}

impl Player {
    /// Standing in the middle of a cell.
    pub fn in_cell(x: usize, y: usize) -> Self {
        Self { x: (x as f32 + 0.5) * TILE as f32, y: (y as f32 + 0.5) * TILE as f32 }
    }

    pub fn cell(&self) -> (i32, i32) {
        ((self.x / TILE as f32).floor() as i32, (self.y / TILE as f32).floor() as i32)
    }
}

/// Things taken from the heroes, kept for a container that is not there yet.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct Seized {
    /// The place the container is in; empty for wherever it turns up.
    #[serde(default)]
    pub place: String,
    /// The container's id.
    pub id: String,
    pub items: Vec<crate::story::Item>,
}

/// Something that has come over a hero, until it is lifted or its time runs out.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct Status {
    /// The hero's name.
    pub hero: String,
    /// What it is, as the players read it: "Bound", "Poisoned", "Cursed".
    pub name: String,
    /// What it means, for the master and the players.
    #[serde(default)]
    pub description: String,
    /// The hero cannot walk while it lasts: bound, asleep, paralysed, turned to stone.
    #[serde(default)]
    pub hold: bool,
    /// The minute of the world's clock it ends; none while nobody lifts it.
    #[serde(default)]
    pub until: Option<u32>,
    /// The condition of the rules it is, when it is one: what it does to rolls and turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<rules::Condition>,
}

/// Another player's token: a name and a place.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Token {
    pub name: String,
    pub x: f32,
    pub y: f32,
    /// The place the token is in. Empty means wherever the host is.
    #[serde(default)]
    pub place: String,
    /// Which way that player's hero looks: a step along x or y.
    #[serde(default)]
    pub facing: (i32, i32),
    /// How fast it was going, in pixels a second: a figure drawn by others goes on that way
    /// for a moment when the next word of it is late.
    #[serde(default)]
    pub vx: f32,
    #[serde(default)]
    pub vy: f32,
}

pub const SAVE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct World {
    pub version: u32,
    pub title: String,
    /// The setting in a few sentences, sent to the game master with every request.
    pub summary: String,
    pub tone: String,
    /// What the host asked for when creating the world; empty when it was left to the master.
    pub request: String,
    /// Language the master writes names and descriptions in.
    pub language: String,
    pub palette: Palette,
    pub tiles: BTreeMap<String, TileDef>,
    pub sprites: BTreeMap<String, Sprite>,
    pub locations: BTreeMap<String, Location>,
    pub stubs: BTreeMap<String, Stub>,
    pub current: String,
    pub player: Player,
    /// Inventory, the story so far and what must be remembered.
    #[serde(default)]
    pub story: Story,
    /// Whether the table wants graphic violence and sexual content in the telling. Both are
    /// on unless the host turned them off when creating the world.
    #[serde(default = "yes")]
    pub violence: bool,
    #[serde(default = "yes")]
    pub sex: bool,
    /// The player characters.
    #[serde(default)]
    pub party: Vec<Character>,
    /// A check the master called for that has not been rolled yet.
    #[serde(default)]
    pub pending: Option<PendingCheck>,
    /// The fight in progress, if any.
    #[serde(default)]
    pub fight: Option<Encounter>,
    /// Who plays each hero of the party, by player name, in the same order. Empty in a
    /// game played alone.
    #[serde(default)]
    pub owners: Vec<String>,
    /// The players at the table right now. A hero whose player is not among them is away:
    /// it follows the party but takes no part. Empty means nobody is away (a game alone).
    #[serde(default)]
    pub present: Vec<String>,
    /// The player in the game master's seat. Nobody means the model runs the game alone.
    #[serde(default)]
    pub gm: Option<String>,
    /// With a player in the master's seat: the model writes a draft of every answer for them
    /// to read first. Off, the deeds come to the master straight and the model is asked only
    /// when the master wants.
    #[serde(default)]
    pub ai_drafts: bool,
    /// The variables scripts keep: flags and counts, by name.
    #[serde(default)]
    pub vars: std::collections::BTreeMap<String, i64>,
    /// Scripts by id: lists of effects with what sets them off.
    #[serde(default)]
    pub scripts: std::collections::BTreeMap<String, crate::story::Script>,
    /// What waits put off, to happen at its second of play.
    #[serde(default)]
    pub later: Vec<crate::story::Later>,
    /// Seconds of play since the world began, as the host counts them.
    #[serde(default)]
    pub played: u64,
    /// Lines to be shown in bubbles, by who says them: taken by the game each frame.
    #[serde(skip)]
    pub bubbles: Vec<(String, String, Vec<String>)>,
    /// What happened that scripts may be set off by: ("enter", place), ("death", id).
    #[serde(skip)]
    pub happened: Vec<(String, String)>,
    /// Where each guest is, by player name, when the party has split up. The host is
    /// always in `current`; a guest not listed is with the host.
    #[serde(default)]
    pub places: std::collections::BTreeMap<String, String>,
    /// While the world is looked at from another place: where the host really is.
    #[serde(skip)]
    pub host_place: Option<String>,
    /// While the world is looked at through a guest's eyes: where the host's own hero stands.
    #[serde(skip)]
    pub host_at: Option<Player>,
    /// The place the fight in progress is in.
    #[serde(default)]
    pub fight_place: String,
    /// Fights going on at the same time in other places, by place. The one in `fight` is
    /// the one of the place being looked at, when there is one there.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fights_elsewhere: BTreeMap<String, Encounter>,
    /// The hero whose player the master is answering, for whose bag a thing goes into.
    #[serde(skip)]
    pub acting: Option<usize>,
    /// The heroes whose deeds the master is answering, at a table where several play: the
    /// word "party" in its answer means them, not everyone who stands in the place. Empty
    /// when the answer is to nobody in particular, and then it means all who are there.
    #[serde(skip)]
    pub actors: Vec<usize>,
    /// The other languages read at the table besides the world's, by English name: the
    /// master writes the story in them too.
    #[serde(skip)]
    pub table_languages: Vec<String>,
    /// What the human master wants of the place being drawn again, in their words.
    #[serde(skip)]
    pub redraw_wish: String,
    /// The main quest and the side tasks.
    #[serde(default)]
    pub quest: Quest,
    /// Those whose regard for the party is kept.
    #[serde(default)]
    pub factions: Vec<crate::living::Faction>,
    /// Deeds that will come back.
    #[serde(default)]
    pub threads: Vec<crate::living::Thread>,
    /// What ripens while the party is busy.
    #[serde(default)]
    pub threats: Vec<crate::living::Threat>,
    /// Tellings so far.
    #[serde(default)]
    pub turns: u32,
    /// Those who travel with the party.
    #[serde(default)]
    pub companions: Vec<Companion>,
    /// The minute the party last woke from a night's rest: in a hardcore world a day and a
    /// night without sleep tells.
    #[serde(default = "morning")]
    pub rested: u32,
    /// Minutes since midnight of the first day. It runs a minute to a second of play.
    #[serde(default = "morning")]
    pub clock: u32,
    /// Things taken from the heroes that wait for the container they are to be kept in: one
    /// in a place not drawn yet, or not set down yet. They go in as soon as it is there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seized: Vec<Seized>,
    /// What has come over the heroes: bound, poisoned, cursed, asleep… by hero name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub statuses: Vec<Status>,
    /// Something met the party on its last journey: it comes upon them where they arrive.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub road_trouble: bool,
    /// The party moves unseen: what is hostile notices it only right beside it, and a fight
    /// it starts from hiding catches the other side unawares.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Which way the hero on this screen looks: a step along x or y. Told to the master, so
    /// that "the wall in front of me" is a cell it can name.
    #[serde(skip)]
    pub facing: (i32, i32),
    /// A place the story sent heroes to, and which heroes: to be gone to once the telling is
    /// read, each by their own player.
    #[serde(skip)]
    pub travel: Option<(String, Vec<usize>)>,
    /// Cells the story put heroes in, by hero: each player's own token is moved.
    #[serde(skip)]
    pub moves: Vec<(usize, (usize, usize))>,
    /// Movements to be shown, newest last, numbered so that each is shown once.
    #[serde(default)]
    pub cues: Vec<Cue>,
    #[serde(default)]
    pub cue_seq: u64,
    /// The place the check that is waiting was called in.
    #[serde(default)]
    pub pending_place: String,
    /// How this table plays, chosen by the host when the world was made.
    #[serde(default)]
    pub table: TableRules,
    /// Abilities the game master has offered and a player has yet to choose from.
    #[serde(default)]
    pub offers: Vec<FeatOffer>,
    /// Heroes whose unusual deed earned a secret skill the master has yet to write.
    #[serde(default)]
    pub secrets_due: Vec<usize>,
    /// The other players' tokens in the place the party is in. Not saved: they are where
    /// their players last said they were.
    #[serde(skip)]
    pub others: Vec<Token>,
    /// Levels gained since the interface last looked: shown once, not saved.
    #[serde(skip)]
    pub level_ups: Vec<(String, LevelUp)>,
}

fn yes() -> bool {
    true
}

/// Someone who travels with the party: talked round, hired, or won by a quest. They walk
/// beside the hero of the player who took them on and fight on the party's side under that
/// player's hand, with a monster's numbers. Death is final for them.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Companion {
    pub creature: Creature,
    pub hp: i32,
    pub max_hp: i32,
    /// The player who took them on; empty alone.
    #[serde(default)]
    pub owner: String,
    /// A weapon the party gave them to fight with, and armour (or a shield) to wear.
    #[serde(default)]
    pub weapon: Option<crate::story::Item>,
    #[serde(default)]
    pub armor: Option<crate::story::Item>,
    /// What they carry for the party: a small pack, sixteen cells of it.
    #[serde(default)]
    pub pack: Vec<crate::story::Item>,
    /// A beast to ride or a cart to draw: it carries three times as much, and journeys
    /// take half as long while the party has one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mount: bool,
    /// Coins a day, paid at each dawn by the one who hired them; unpaid, they leave.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wage: u32,
}

fn is_zero_i8(n: &i8) -> bool {
    *n == 0
}

fn is_zero_i16(n: &i16) -> bool {
    *n == 0
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The cells a companion's pack holds: four by four.
pub const PACK_CELLS: u32 = 16;

impl Companion {
    /// The cells of the pack taken up.
    /// The cells of the pack there are.
    pub fn pack_cells(&self) -> u32 {
        if self.mount { PACK_CELLS * 3 } else { PACK_CELLS }
    }

    pub fn pack_used(&self) -> u32 {
        self.pack.iter().map(|i| i.size().0 as u32 * i.size().1 as u32).sum()
    }
}

/// Something that may wander into a place: the monster of the rules it fights as, what it
/// is called in this world, and the picture the master drew of it.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(from = "WandererIn")]
pub struct Wanderer {
    pub monster: String,
    pub name: String,
    pub sprite: String,
    pub description: String,
}

/// A wanderer as written: whole, or only the monster's index, as older saves have it.
#[derive(Deserialize)]
#[serde(untagged)]
enum WandererIn {
    Index(String),
    Whole {
        #[serde(default)]
        monster: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        sprite: String,
        #[serde(default)]
        description: String,
    },
}

impl From<WandererIn> for Wanderer {
    fn from(written: WandererIn) -> Self {
        match written {
            WandererIn::Index(monster) => Wanderer { monster, ..Default::default() },
            WandererIn::Whole { monster, name, sprite, description } => Wanderer { monster, name, sprite, description },
        }
    }
}

/// A world begins at eight in the morning of its first day.
pub fn morning() -> u32 {
    8 * 60
}

impl World {
    /// The day, from 1, and the hour and minute of it.
    pub fn time(&self) -> (u32, u32, u32) {
        (self.clock / 1440 + 1, self.clock % 1440 / 60, self.clock % 60)
    }

    /// What the sky gives at this hour: day, dusk or night.
    pub fn daylight(&self) -> &'static str {
        match self.clock % 1440 / 60 {
            6..=17 => "day",
            5 | 18..=20 => "dusk",
            _ => "night",
        }
    }

    pub fn is_night(&self) -> bool {
        self.daylight() == "night"
    }

    /// Time passes. The place the party is in takes the light of the new hour, unless it
    /// has none of its own to lose (a cave, a cellar: "dark").
    pub fn pass(&mut self, minutes: u32) {
        let day = self.clock / 1440;
        self.clock = self.clock.saturating_add(minutes);
        self.sync_light();
        // Each dawn that came, those hired are paid.
        for _ in day..self.clock / 1440 {
            self.pay_wages();
        }
    }

    /// The day's wages: from the purse of the hero whose player hired them, or anyone's.
    /// One who goes unpaid leaves the party where it stands.
    pub fn pay_wages(&mut self) {
        self.ensure_bags();
        let mut unpaid = Vec::new();
        for (n, companion) in self.companions.iter().enumerate().filter(|(_, c)| c.wage > 0) {
            let owner = self.owners.iter().position(|o| !o.is_empty() && *o == companion.owner);
            let payer = owner.filter(|h| self.story.bags[*h].gold >= companion.wage).or_else(|| (0..self.story.bags.len()).find(|h| self.story.bags[*h].gold >= companion.wage));
            match payer {
                Some(h) => self.story.bags[h].gold -= companion.wage,
                None => unpaid.push(n),
            }
        }
        for n in unpaid.into_iter().rev() {
            let name = self.companions[n].creature.name.clone();
            let id = self.companions[n].creature.id.clone();
            self.dismiss(&id);
            self.story.remember(&format!("{name} went unpaid and left the party."));
        }
    }

    /// Gives the place the party is in the light of the hour. `true` when it changed.
    pub fn sync_light(&mut self) -> bool {
        let light = self.daylight();
        let here = self.current.clone();
        match self.locations.get_mut(&here) {
            Some(place) if place.light != "dark" && place.light != light => {
                place.light = light.to_string();
                true
            }
            _ => false,
        }
    }

    /// The clock is put forward to the next hour of the kind named: a master who says
    /// "night falls" moves time, it does not paint one place dark.
    pub fn pass_until(&mut self, light: &str) {
        let hour = match light {
            "day" => 9,
            "dusk" => 18,
            "night" => 22,
            _ => return,
        };
        if self.daylight() != light {
            let now = self.clock % 1440;
            let target = hour * 60;
            self.pass(if target > now { target - now } else { 1440 - now + target });
        }
    }
}

/// How hard the game is on the party; chosen with the world and kept.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Difficulty {
    /// A beaten party wakes with a hit point each.
    Casual,
    /// A hero can die.
    #[default]
    Honest,
    /// Death is final and there is one save.
    Hardcore,
}

/// Something the party was asked to do on the side.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Task {
    pub name: String,
    /// What is to be done next.
    pub step: String,
    pub done: bool,
}

/// The main quest of a world in story mode. The players see its name and the goal; the acts
/// and the endings are the master's own, to steer by.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Quest {
    pub title: String,
    /// What the party is to do now, as the players are told.
    pub goal: String,
    /// The turns of the story, in order: hidden from the players.
    pub acts: Vec<String>,
    /// The act being played, from 0.
    pub act: usize,
    pub ending: String,
    pub failure: String,
    /// Won (`true`) or lost, once it is over.
    pub done: Option<bool>,
    pub tasks: Vec<Task>,
    /// Main quests finished before this one.
    pub chapters_done: u32,
}

impl Quest {
    pub fn is_set(&self) -> bool {
        !self.goal.trim().is_empty() || !self.acts.is_empty()
    }
}

/// The host's choices about the rules of a table.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct TableRules {
    /// Only what the book has: SRD monsters, no invented abilities.
    pub book_only: bool,
    /// The caps that keep a generous master in check are lifted.
    pub no_limits: bool,
    /// How ability scores are made for every character of this world.
    pub method: rules::AbilityMethod,
    /// The 2024 edition of the reference rules instead of the 2014 one. Still a beta.
    pub srd_2024: bool,
    /// No main quest: the party wanders where it likes. Story mode is the rule.
    pub sandbox: bool,
    /// The master works in the background too: people speak and move, threats ripen.
    pub live: bool,
    pub difficulty: Difficulty,
}

/// Abilities offered to one hero. The player picks one.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct FeatOffer {
    pub hero: usize,
    pub feats: Vec<rules::Feat>,
}

impl World {
    /// The place a player is in.
    pub fn place_of(&self, player: &str) -> &str {
        self.places.get(player).filter(|place| self.locations.contains_key(*place)).map_or(self.host_place(), String::as_str)
    }

    /// Where the host is, whichever place the world is being looked at from.
    pub fn host_place(&self) -> &str {
        self.host_place.as_deref().unwrap_or(self.current.as_str())
    }

    /// The place a hero is in: where its player is, or with the host when nobody plays it.
    pub fn hero_place(&self, hero: usize) -> &str {
        match self.owners.get(hero) {
            Some(owner) if !owner.is_empty() => self.place_of(owner),
            _ => self.host_place(),
        }
    }

    /// The other players' tokens in the place being looked at.
    pub fn tokens_here(&self) -> impl Iterator<Item = &Token> {
        self.others.iter().filter(|t| t.place.is_empty() || t.place == self.current)
    }

    /// Looks at the world from another place, as a player standing at `at` there: what is
    /// done until `leave` happens in that place. A place that does not exist is not entered.
    pub fn enter(&mut self, place: &str, at: Player) -> (String, Player) {
        let home = (self.current.clone(), self.player);
        if self.locations.contains_key(place) && self.host_place.is_none() {
            self.host_place = Some(self.current.clone());
            self.host_at = Some(self.player);
            self.current = place.to_string();
            self.player = at;
            self.focus_fight(place);
        }
        home
    }

    pub fn leave(&mut self, home: (String, Player)) {
        (self.current, self.player) = home;
        self.host_place = None;
        self.host_at = None;
        let here = self.current.clone();
        self.focus_fight(&here);
    }

    /// Brings the fight going on in `place`, if there is one, into `fight`; the one that
    /// was there waits among the others. With no fight in `fight` at all, any other one
    /// is brought in, so that a fight elsewhere is still moved on.
    pub fn focus_fight(&mut self, place: &str) {
        if self.fight.is_some() && (self.fight_place.is_empty() || self.fight_place == place) {
            return;
        }
        let there = match self.fights_elsewhere.remove(place) {
            Some(fight) => (place.to_string(), fight),
            None if self.fight.is_none() => match self.fights_elsewhere.pop_first() {
                Some(any) => any,
                None => return,
            },
            None => return,
        };
        self.park_fight();
        (self.fight_place, self.fight) = (there.0, Some(there.1));
    }

    /// Puts the fight in `fight` among those waiting, leaving `fight` empty.
    pub(crate) fn park_fight(&mut self) {
        if let Some(fight) = self.fight.take() {
            let place = if self.fight_place.is_empty() { self.host_place().to_string() } else { std::mem::take(&mut self.fight_place) };
            self.fights_elsewhere.insert(place, fight);
        }
        self.fight_place.clear();
    }

    /// The places where a fight is going on.
    pub fn fight_places(&self) -> Vec<String> {
        let focused = self.fight.as_ref().map(|_| if self.fight_place.is_empty() { self.host_place().to_string() } else { self.fight_place.clone() });
        focused.into_iter().chain(self.fights_elsewhere.keys().cloned()).collect()
    }

    /// The cell a hero stands in: where its player's figure is, or the host's for the host's
    /// own hero and one nobody plays.
    pub fn hero_cell(&self, hero: usize) -> (i32, i32) {
        let owner = self.owners.get(hero).filter(|o| !o.is_empty());
        match owner.and_then(|o| self.others.iter().find(|t| t.name == *o)) {
            Some(token) => Player { x: token.x, y: token.y }.cell(),
            None => self.host_at.unwrap_or(self.player).cell(),
        }
    }

    /// One who fights, in whichever of the fights going on it is in.
    pub fn fighter(&self, id: &str) -> Option<&rules::Combatant> {
        self.fight.iter().chain(self.fights_elsewhere.values()).find_map(|f| f.combatants.iter().find(|c| c.id == id))
    }

    /// Whether a fight is going on in `place`.
    pub fn fight_in(&self, place: &str) -> bool {
        self.fights_elsewhere.contains_key(place) || (self.fight.is_some() && (self.fight_place.is_empty() || self.fight_place == place))
    }

    /// Whether the fight in progress is in the place being looked at.
    pub fn fight_here(&self) -> bool {
        self.fight.is_some() && (self.fight_place.is_empty() || self.fight_place == self.current)
    }

    /// Whether the check that is waiting was called in the place being looked at.
    pub fn pending_here(&self) -> bool {
        self.pending.is_some() && (self.pending_place.is_empty() || self.pending_place == self.current)
    }

    pub fn here(&self) -> &Location {
        &self.locations[&self.current]
    }

    pub fn here_mut(&mut self) -> &mut Location {
        self.locations.get_mut(&self.current).expect("the party is always in a place that exists")
    }

    /// Name of a place, drawn or not.
    pub fn place_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.locations.get(id).map(|l| l.name.as_str()).or_else(|| self.stubs.get(id).map(|s| s.name.as_str())).unwrap_or(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_characters_round_trip_over_the_whole_palette() {
        for i in 0..PALETTE_MAX as u8 {
            assert_eq!(index_of(char_of(i)), Some(i));
        }
        assert_eq!(index_of('w'), None);
        assert_eq!(index_of('A'), None);
    }

    #[test]
    fn palette_index_zero_and_missing_indices_are_transparent() {
        let p = Palette { colors: vec![[10, 20, 30]] };
        assert_eq!(p.rgba(0), [0, 0, 0, 0]);
        assert_eq!(p.rgba(1), [10, 20, 30, 255]);
        assert_eq!(p.rgba(2), [0, 0, 0, 0]);
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn sprite_reads_indices_and_treats_outside_as_transparent() {
        let s = Sprite { rows: vec!["0a".into(), "v1".into()] };
        assert_eq!((s.width(), s.height()), (2, 2));
        assert_eq!([s.index_at(1, 0), s.index_at(0, 1), s.index_at(5, 5)], [10, 31, 0]);
    }

    #[test]
    fn player_cell_follows_the_pixel_position() {
        let p = Player::in_cell(3, 2);
        assert_eq!((p.x, p.y), (56.0, 40.0));
        assert_eq!(p.cell(), (3, 2));
        assert_eq!(Player { x: -1.0, y: 0.0 }.cell(), (-1, 0));
    }
}
