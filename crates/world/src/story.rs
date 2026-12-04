//! What happens in a world after it is drawn: actions with outcomes the game master wrote
//! ahead of time, the effects those outcomes have, and the record of what has been said.

use crate::base::MARKER_SPRITE;
use crate::build::slug;
use crate::model::{Attitude, Creature, Exit, Location, MAP_H, MAP_W, Player, Prop, Stub, World};
use crate::party::{Branch, PendingCheck, Stats};
use rules::{Ability, Rng};
use crate::path::nearest;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Dice may be written as "2d6" or as a bare number.
pub(crate) fn lenient_text<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s,
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    })
}

/// A list of names, or one name written alone.
pub(crate) fn names_or_one<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) if !s.trim().is_empty() => vec![s],
        Value::Array(v) => v.into_iter().filter_map(|x| x.as_str().map(str::to_string)).filter(|s| !s.trim().is_empty()).collect(),
        _ => Vec::new(),
    })
}

fn nowhere() -> i64 {
    -1
}

fn secret_dc() -> i64 {
    13
}

pub(crate) fn lenient_int<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64().map_or(0, |f| f.round() as i64),
        Value::String(s) => s.trim().parse::<f64>().map_or(0, |f| f.round() as i64),
        _ => 0,
    })
}

/// One change to the world. The game master writes these; the game checks and applies them.
/// In an action that belongs to a prop or creature, the id `self` means that thing.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Effect {
    /// A prop or creature leaves the scene.
    Remove { id: String },
    /// The party gains an item.
    Give {
        name: String,
        #[serde(default)]
        description: String,
        /// The hero who gets it; the one who acted when empty.
        #[serde(default)]
        to: String,
        #[serde(flatten)]
        traits: ItemTraits,
    },
    /// The party loses an item: from the hero named, or whoever has it.
    Take {
        name: String,
        #[serde(default)]
        from: String,
    },
    /// A thing passes from the hand of the hero whose deed this is into the bag of the hero
    /// named, standing beside them: nothing else comes of it.
    Hand { name: String, to: String },
    /// A thing looks different from now on.
    /// A thing or creature is described anew; with the id "here", the place itself, and
    /// with "name" it is called something else too.
    Describe {
        id: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        name: String,
    },
    Attitude {
        id: String,
        #[serde(default)]
        attitude: Option<Attitude>,
        /// What it thinks of the party from now on, -3 to 3.
        #[serde(default, deserialize_with = "lenient_opt")]
        regard: Option<i64>,
    },
    /// The party moves unseen, or is seen again ("remove").
    Hide {
        #[serde(default)]
        remove: bool,
    },
    Move {
        id: String,
        #[serde(deserialize_with = "lenient_int")]
        x: i64,
        #[serde(deserialize_with = "lenient_int")]
        y: i64,
    },
    /// One cell of ground changes.
    Tile {
        #[serde(deserialize_with = "lenient_int")]
        x: i64,
        #[serde(deserialize_with = "lenient_int")]
        y: i64,
        tile: String,
        /// The far corner, when a whole line or block of cells changes: [x, y].
        #[serde(default)]
        to: Vec<i64>,
    },
    /// The main quest moves: a new goal for the players, the next act, or its end.
    Quest {
        #[serde(default)]
        goal: String,
        #[serde(default)]
        advance: bool,
        /// "won" or "lost", when it is over.
        #[serde(default)]
        done: String,
    },
    /// A new main quest, when there is none or the last is over.
    QuestNew {
        #[serde(flatten)]
        quest: crate::build::QuestDraft,
    },
    /// Something asked of the party on the side: new, moved on, or done.
    Task {
        name: String,
        #[serde(default)]
        step: String,
        #[serde(default)]
        done: bool,
    },
    /// A faction is named, or what is known of it changes.
    Faction {
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        standing: Option<i64>,
    },
    /// A faction thinks better or worse of the party for what it did.
    Standing {
        id: String,
        #[serde(deserialize_with = "lenient_int")]
        change: i64,
    },
    /// A deed that will come back: the master's note to itself.
    Thread { text: String },
    /// A thread has come back and is done with.
    ThreadDone {
        #[serde(default)]
        text: String,
    },
    /// Something that ripens while the party is busy.
    Threat {
        name: String,
        #[serde(default)]
        what: String,
        #[serde(default)]
        rumour: String,
        #[serde(default)]
        hours: Value,
    },
    /// A threat is averted, or has happened and is done with.
    ThreatEnd { name: String },
    /// Someone here joins the party as a companion.
    Join {
        id: String,
        /// A beast to ride or a cart: it carries more, and journeys go faster.
        #[serde(default)]
        mount: bool,
        /// Coins a day, for one hired.
        #[serde(default, deserialize_with = "lenient_int")]
        wage: i64,
    },
    /// A companion leaves the party and stays where the party is.
    Dismiss { id: String },
    /// Time passes: so many hours.
    Time {
        #[serde(default)]
        hours: Value,
    },
    /// Coins change hands: a hero gains them, or with a negative amount pays them.
    Gold {
        #[serde(deserialize_with = "lenient_int")]
        amount: i64,
        #[serde(default)]
        to: String,
    },
    /// The ground or the whole scene shakes, for so many seconds.
    Shake {
        #[serde(default)]
        seconds: Value,
        #[serde(flatten)]
        audience: Audience,
    },
    /// Something new appears. `kind` is `prop` or `creature`.
    Spawn {
        kind: String,
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        description: String,
        #[serde(deserialize_with = "lenient_int")]
        x: i64,
        #[serde(deserialize_with = "lenient_int")]
        y: i64,
        #[serde(default)]
        sprite: String,
        #[serde(default)]
        blocking: bool,
        #[serde(default)]
        attitude: Attitude,
        /// For a creature: the SRD monster it fights as, or numbers of its own.
        #[serde(default)]
        monster: Option<String>,
        #[serde(default)]
        stats: Option<Stats>,
        /// For a creature: how many of them appear; 0 leaves it to the game.
        #[serde(default, deserialize_with = "lenient_int")]
        count: i64,
        /// For a creature that keeps a shop: what it sells.
        #[serde(default)]
        shop: Vec<ThingDraft>,
        /// For a creature: the faction it belongs to.
        #[serde(default)]
        faction: String,
        /// What can be done with it, prepared now: a lever's pull, a lock's key.
        #[serde(default)]
        actions: Vec<ActionDraft>,
        /// For a prop that holds things: what is in it, how hard its lock is, its key.
        #[serde(default)]
        contents: Vec<ThingDraft>,
        #[serde(default, deserialize_with = "lenient_int")]
        lock: i64,
        #[serde(default)]
        key: String,
        /// Cells across and down, 1 to 3: a boss, a cart, a great tree.
        #[serde(default = "one", deserialize_with = "lenient_int")]
        size: i64,
    },
    /// Something hidden here: found by a sharp eye nearby, or a trap found underfoot.
    Secret {
        #[serde(deserialize_with = "lenient_int")]
        x: i64,
        #[serde(deserialize_with = "lenient_int")]
        y: i64,
        #[serde(default = "secret_dc", deserialize_with = "lenient_int")]
        dc: i64,
        #[serde(default)]
        kind: String,
        #[serde(default)]
        note: String,
        #[serde(default)]
        effects: Vec<Value>,
    },
    /// A way out opens.
    Exit {
        #[serde(deserialize_with = "lenient_int")]
        x: i64,
        #[serde(deserialize_with = "lenient_int")]
        y: i64,
        #[serde(default)]
        to: String,
        #[serde(default)]
        label: String,
        /// The way out on that cell closes instead.
        #[serde(default)]
        remove: bool,
    },
    /// Something worth remembering for the rest of the campaign.
    Fact { text: String },
    /// The hour changes here: day, dusk, night or dark.
    Light { light: String },
    /// The sky changes here: clear, sun, rain, storm, snow or fog.
    Weather { weather: String },
    /// The music changes here, to a mood.
    Music { mood: String },
    /// Something is left on the ground of a cell: blood, a stain, a scorch, a puddle, a heap.
    /// With no cell it is where the party stands; with an id, under that thing.
    Mark {
        #[serde(default)]
        id: String,
        #[serde(default = "nowhere", deserialize_with = "lenient_int")]
        x: i64,
        #[serde(default = "nowhere", deserialize_with = "lenient_int")]
        y: i64,
        #[serde(default)]
        kind: String,
        #[serde(default)]
        color: String,
    },
    /// The party goes to another place; a new one is drawn when reached.
    Travel {
        to: String,
        #[serde(default)]
        name: String,
        /// The heroes who go, by name; everyone here when empty.
        #[serde(default)]
        who: Vec<String>,
        /// What a new place looks like, for the drawing of it.
        #[serde(default)]
        description: String,
        /// How long the road is, in hours on foot; nothing for a step through a door.
        #[serde(default)]
        hours: Value,
    },
    /// What was left on a cell is taken up or washed away; with no cell, where the party stands.
    Clean {
        #[serde(default = "nowhere", deserialize_with = "lenient_int")]
        x: i64,
        #[serde(default = "nowhere", deserialize_with = "lenient_int")]
        y: i64,
    },
    /// Someone moves their body: jumps, crouches, strikes, falls, dances. Shown to everyone.
    Animate {
        #[serde(default)]
        id: String,
        motion: String,
        #[serde(flatten)]
        audience: Audience,
    },
    /// The outcome is uncertain: the party rolls, and one of two prepared branches follows.
    Check {
        ability: String,
        #[serde(default)]
        skill: Option<String>,
        #[serde(deserialize_with = "lenient_int")]
        dc: i64,
        #[serde(default)]
        success: Branch,
        #[serde(default)]
        failure: Branch,
        /// Who rolls: a hero's name, several names, "group" (everyone here, half must pass),
        /// "best" (the one best at it); empty for the hero whose deed it is.
        #[serde(default, deserialize_with = "names_or_one")]
        who: Vec<String>,
        /// A saving throw: resisting rather than trying.
        #[serde(default)]
        save: bool,
        /// "advantage" or "disadvantage".
        #[serde(default)]
        edge: String,
        /// A creature here who rolls against them instead of a set difficulty.
        #[serde(default)]
        vs: String,
    },
    /// A creature here dies without a fight: it lies there as a body.
    Kill { id: String },
    /// The party is hurt outside a fight, or with `id` a creature here is. `amount` is dice
    /// or a number.
    Damage {
        #[serde(default)]
        id: String,
        #[serde(deserialize_with = "lenient_text")]
        amount: String,
        /// The ability each hero hit saves with (a fall, a blast, a trap): a hero who makes
        /// the save takes half, or none when "half" is false.
        #[serde(default)]
        save: String,
        #[serde(default = "secret_dc", deserialize_with = "lenient_int")]
        dc: i64,
        #[serde(default = "yes")]
        half: bool,
    },
    Heal {
        #[serde(deserialize_with = "lenient_text")]
        amount: String,
        /// The hero healed, by name; the one who needs it most when empty.
        #[serde(default)]
        id: String,
    },
    /// Experience for something achieved in the story.
    Xp {
        #[serde(deserialize_with = "lenient_int")]
        amount: i64,
    },
    /// The hostile creatures here attack.
    Fight {
        /// Who the party fights: made hostile if they are not yet. Empty for whoever is.
        #[serde(default)]
        with: Vec<String>,
        /// The side caught unawares, which loses its first turn: "party" or "enemies".
        #[serde(default)]
        surprise: String,
    },
    /// A hero did something out of the ordinary. The game keeps count and decides whether
    /// a secret skill comes of it.
    Deed {
        #[serde(default)]
        hero: String,
    },
    /// Things are taken from heroes — everything, their gear, or the things named — and
    /// kept in a container: one here, or one in a place still to be drawn, where they go in
    /// as soon as it is there.
    Seize {
        #[serde(default, deserialize_with = "names_or_one")]
        who: Vec<String>,
        /// "all", "gear" (what they wield and wear), or empty to take only `names`.
        #[serde(default)]
        what: String,
        #[serde(default, deserialize_with = "names_or_one")]
        names: Vec<String>,
        /// The container's id.
        #[serde(default)]
        into: String,
        /// The place the container is in; empty for this one.
        #[serde(default)]
        place: String,
    },
    /// Something comes over heroes, or is lifted from them.
    Status {
        #[serde(default, deserialize_with = "names_or_one")]
        who: Vec<String>,
        #[serde(default)]
        name: String,
        #[serde(default)]
        description: String,
        /// They cannot walk while it lasts.
        #[serde(default)]
        hold: bool,
        /// How many hours it lasts; 0 until it is lifted.
        #[serde(default, deserialize_with = "lenient_int")]
        hours: i64,
        /// Lifts it instead.
        #[serde(default)]
        remove: bool,
        /// The condition of the rules it is (poisoned, prone, stunned…), when not plain from
        /// its name.
        #[serde(default)]
        condition: String,
        /// One creature here it comes over, besides those in "who".
        #[serde(default)]
        id: String,
    },
    /// A hero changes: an ability of its own given or taken away, scores, hit points or
    /// experience of its own, spent things given back, inspiration, a dying hero saved.
    Hero {
        #[serde(default, deserialize_with = "names_or_one")]
        who: Vec<String>,
        #[serde(default)]
        feat: Option<rules::Feat>,
        /// The name of an ability of its own taken away.
        #[serde(default)]
        forget: String,
        /// Added to scores: {"str": 2}.
        #[serde(default)]
        scores: std::collections::BTreeMap<String, i64>,
        /// Added to the most hit points it can have.
        #[serde(default, deserialize_with = "lenient_int")]
        max_hp: i64,
        /// Experience for this hero alone.
        #[serde(default, deserialize_with = "lenient_int")]
        xp: i64,
        /// "slots", "hit_dice", "feats" or "all": given back as after a long rest.
        #[serde(default)]
        restore: String,
        #[serde(default, deserialize_with = "lenient_yes_no")]
        inspiration: Option<bool>,
        /// A dying hero stops dying.
        #[serde(default)]
        stabilize: bool,
    },
    /// A thing a hero has changes: it is identified, cursed or freed of its curse, renamed
    /// or described anew.
    Item {
        /// The thing's name, as the players know it or as it truly is.
        name: String,
        /// The heroes whose things are looked through; everyone's when empty.
        #[serde(default, deserialize_with = "names_or_one")]
        who: Vec<String>,
        /// It is known for what it is.
        #[serde(default)]
        reveal: bool,
        #[serde(default, deserialize_with = "lenient_yes_no")]
        cursed: Option<bool>,
        /// The hero who has it attunes to it, or gives it up.
        #[serde(default, deserialize_with = "lenient_yes_no")]
        attune: Option<bool>,
        #[serde(default)]
        rename: String,
        #[serde(default)]
        description: String,
    },
    /// Heroes grow wearier, or rest it off: levels of exhaustion up (or down, negative).
    Exhaustion {
        #[serde(default, deserialize_with = "names_or_one")]
        who: Vec<String>,
        #[serde(default = "one", deserialize_with = "lenient_int")]
        change: i64,
    },
    /// The story brings a dead hero back.
    Revive {
        #[serde(default)]
        hero: String,
    },
    /// A creature or a thing here is changed: whatever is given, the rest stays.
    Edit {
        id: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default, deserialize_with = "lenient_opt")]
        size: Option<i64>,
        #[serde(default, deserialize_with = "lenient_opt")]
        ac: Option<i64>,
        #[serde(default, deserialize_with = "lenient_opt")]
        hp: Option<i64>,
        #[serde(default, deserialize_with = "lenient_opt")]
        speed: Option<i64>,
        #[serde(default, deserialize_with = "lenient_opt")]
        xp: Option<i64>,
        /// The SRD monster it fights as; empty for its own numbers.
        #[serde(default)]
        monster: Option<String>,
        #[serde(default)]
        blocking: Option<bool>,
        #[serde(default)]
        sprite: Option<String>,
        /// A keeper's prices for good, in hundredths: -20 a fifth cheaper, 50 half again dearer.
        #[serde(default, deserialize_with = "lenient_opt")]
        prices: Option<i64>,
    },
    /// Something new can be done with a creature or a thing here (or the one with that label
    /// is done differently now): a lever's pull, a door's knock, a statue's riddle.
    Action {
        id: String,
        label: String,
        #[serde(default)]
        outcome: String,
        #[serde(default)]
        effects: Vec<Effect>,
        #[serde(default)]
        needs: String,
        /// Taken away instead of added.
        #[serde(default)]
        remove: bool,
        /// What it needs is used up by it: a key that breaks or stays in the lock.
        #[serde(default)]
        spends: bool,
    },
    /// Something can be done with every cell of a kind of ground (or no longer, with
    /// "remove"): cut any tree, swim any water. In its effects "self" for x and y is the cell.
    TileAction {
        tile: String,
        label: String,
        #[serde(default)]
        outcome: String,
        #[serde(default)]
        effects: Vec<Value>,
        #[serde(default)]
        needs: String,
        #[serde(default)]
        remove: bool,
    },
    /// The party rests: "short" spends hit dice, "long" is a night's sleep.
    Rest {
        #[serde(default)]
        kind: String,
    },
    /// The fight here stops without a winner: those who fought stand down and are no longer
    /// hostile (a parley, a surrender, a truce).
    Peace,
    /// A thing is left lying on a cell of the ground, to be picked up.
    Drop {
        #[serde(default, deserialize_with = "lenient_opt")]
        x: Option<i64>,
        #[serde(default, deserialize_with = "lenient_opt")]
        y: Option<i64>,
        name: String,
        #[serde(default)]
        description: String,
        #[serde(flatten)]
        traits: ItemTraits,
    },
    /// A thing is put into a chest, a crate or a body here, or into a merchant's wares.
    Stash {
        id: String,
        name: String,
        #[serde(default)]
        description: String,
        #[serde(flatten)]
        traits: ItemTraits,
    },
    /// Someone here says a line, in a bubble over them.
    Say {
        #[serde(default)]
        id: String,
        text: String,
        #[serde(flatten)]
        audience: Audience,
    },
    /// What a creature or a thing says by itself, over and over: every so many seconds, in
    /// turn or at random. An empty list makes it quiet.
    Lines {
        id: String,
        #[serde(default)]
        lines: Vec<String>,
        #[serde(default = "every_default", deserialize_with = "lenient_int")]
        every: i64,
        /// "random", or anything else for one after another.
        #[serde(default)]
        order: String,
    },
    /// Everything after this in the list happens later: so many seconds of play (a minute
    /// of the clock passes each second) or minutes or hours of the clock.
    Wait {
        #[serde(default, deserialize_with = "lenient_int")]
        seconds: i64,
        #[serde(default, deserialize_with = "lenient_int")]
        minutes: i64,
        #[serde(default, deserialize_with = "lenient_int")]
        hours: i64,
    },
    /// A variable of the world takes a value: a flag, a count.
    Set {
        var: String,
        #[serde(default, deserialize_with = "lenient_int")]
        value: i64,
    },
    /// A variable of the world grows (or shrinks) by so much.
    Add {
        var: String,
        #[serde(default = "one", deserialize_with = "lenient_int")]
        value: i64,
    },
    /// One way or the other by a variable: it is `is` exactly, or at least `at_least`.
    If {
        var: String,
        #[serde(default, deserialize_with = "lenient_opt")]
        is: Option<i64>,
        #[serde(default, deserialize_with = "lenient_opt")]
        at_least: Option<i64>,
        #[serde(default)]
        then: Vec<Effect>,
        #[serde(default, rename = "else")]
        otherwise: Vec<Effect>,
    },
    /// One of the lists, at random.
    Random { choices: Vec<Vec<Effect>> },
    /// The list so many times over; with a wait inside, a clock that ticks.
    Repeat {
        #[serde(default = "one", deserialize_with = "lenient_int")]
        times: i64,
        effects: Vec<Effect>,
    },
    /// A script of the world, by its id, runs here.
    Script { id: String },
    /// A script is written (or written again): what it does, and what sets it off by itself —
    /// "enter" (walking into `place`), "death" (`of` dies), "hour" (`at` o'clock), "var"
    /// (`var` reaches `at`), or nothing for a script run only by "script".
    Define {
        id: String,
        #[serde(default)]
        on: String,
        #[serde(default)]
        place: String,
        #[serde(default)]
        of: String,
        #[serde(default)]
        var: String,
        #[serde(default, deserialize_with = "lenient_int")]
        at: i64,
        #[serde(default)]
        effects: Vec<Effect>,
    },
}

fn every_default() -> i64 {
    20
}

fn yes() -> bool {
    true
}

fn one() -> i64 {
    1
}

pub(crate) fn lenient_opt<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64().map(|f| f.round() as i64),
        Value::String(s) => s.trim().parse::<f64>().ok().map(|f| f.round() as i64),
        _ => None,
    })
}

/// Yes or no however it was written: true, "true", "yes", "no", 1, 0; nothing when not said.
pub(crate) fn lenient_yes_no<'de, D: Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Bool(b) => Some(b),
        Value::Number(n) => n.as_f64().map(|f| f != 0.0),
        Value::String(s) => match s.trim().to_lowercase().as_str() {
            "true" | "yes" | "on" | "да" => Some(true),
            "false" | "no" | "off" | "нет" => Some(false),
            _ => None,
        },
        _ => None,
    })
}

impl Effect {
    /// Whether the effect steers the others rather than changing the world itself.
    fn steers(&self) -> bool {
        matches!(self, Effect::Wait { .. } | Effect::Set { .. } | Effect::Add { .. } | Effect::If { .. } | Effect::Random { .. } | Effect::Repeat { .. } | Effect::Script { .. } | Effect::Define { .. })
    }
}

/// Who sees or feels a sight: the heroes named, or those within `radius` cells of a cell;
/// everyone in the place when neither is given.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Audience {
    pub who: Vec<String>,
    #[serde(deserialize_with = "lenient_opt")]
    pub x: Option<i64>,
    #[serde(deserialize_with = "lenient_opt")]
    pub y: Option<i64>,
    #[serde(deserialize_with = "lenient_int")]
    pub radius: i64,
}

/// A script of the world: a list of effects with a name, and what sets it off.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Script {
    pub on: String,
    pub place: String,
    pub of: String,
    pub var: String,
    pub at: i64,
    pub effects: Vec<Effect>,
    /// An hour or a var script that has gone off, so that it goes off once till it is due
    /// again.
    pub fired: bool,
}

/// What a wait put off: it happens once its second of play has come.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Later {
    /// The second of play it is due at.
    pub due: u64,
    pub place: String,
    pub me: Option<String>,
    pub effects: Vec<Effect>,
}

/// Something the players can do with a thing without asking the game master: the outcome
/// was written when the thing was.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Action {
    pub label: String,
    pub outcome: String,
    pub effects: Vec<Effect>,
    /// The thing the party must stand beside to do it, if any.
    #[serde(default)]
    pub near: Option<String>,
    /// A thing the party must carry to do it: the key of a lock, the crank of a winch.
    #[serde(default)]
    pub needs: Option<String>,
    /// Whether doing it uses that thing up.
    #[serde(default)]
    pub spends: bool,
    /// The character it is offered to, by name: only that character's player may take it.
    /// None for everyone.
    #[serde(default)]
    pub for_hero: Option<String>,
}

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct ActionDraft {
    #[serde(deserialize_with = "lenient_text")]
    pub label: String,
    #[serde(deserialize_with = "lenient_text")]
    pub outcome: String,
    pub effects: Vec<Value>,
    // Left empty, as null, by some masters and by older libraries: read as nothing.
    #[serde(deserialize_with = "lenient_text")]
    pub near: String,
    #[serde(deserialize_with = "lenient_text")]
    pub needs: String,
    pub spends: bool,
    /// The character it is offered to.
    #[serde(rename = "for", deserialize_with = "lenient_text")]
    pub for_hero: String,
}

const MAX_ACTIONS: usize = 5;
const MAX_LABEL: usize = 140;

/// Reads effects one by one, so a single malformed effect does not cost the rest.
pub fn read_effects(raw: &[Value], notes: &mut Vec<String>) -> Vec<Effect> {
    raw.iter()
        .filter_map(|value| match serde_json::from_value::<Effect>(value.clone()) {
            Ok(effect) => Some(effect),
            Err(e) => {
                notes.push(format!("an effect could not be read and was dropped: {e}"));
                None
            }
        })
        .collect()
}

pub fn read_actions(drafts: &[ActionDraft], notes: &mut Vec<String>) -> Vec<Action> {
    drafts
        .iter()
        .filter(|d| !d.label.trim().is_empty() && !d.outcome.trim().is_empty())
        .take(MAX_ACTIONS)
        .map(|d| Action {
            label: d.label.trim().chars().take(MAX_LABEL).collect(),
            outcome: d.outcome.trim().to_string(),
            effects: read_effects(&d.effects, notes),
            near: Some(slug(&d.near)).filter(|id| !id.is_empty()),
            needs: Some(d.needs.trim().to_string()).filter(|n| !n.is_empty()),
            spends: d.spends,
            for_hero: Some(d.for_hero.trim().to_string()).filter(|h| !h.is_empty()),
        })
        .collect()
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct Item {
    pub name: String,
    pub description: String,
    pub count: u32,
    /// The weapon, armour or shield of the rules this is, so that a hero can put it on.
    #[serde(default)]
    pub gear: Option<String>,
    /// The cell of the bag its top left corner lies in; none when the bag had no room.
    #[serde(default)]
    pub at: Option<(u8, u8)>,
    /// What sort of thing it is: weapon, armor, shield, light, potion, food, throwable, key,
    /// tool, junk, quest… Empty when the name says enough.
    #[serde(default)]
    pub kind: String,
    /// Cells across and down, when the master gave them.
    #[serde(default)]
    pub size_cells: Option<(u8, u8)>,
    /// Laid on its side in the bag: its cells across and down are swapped.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub turned: bool,
    /// The master's own picture of it, rows of palette indices.
    #[serde(default)]
    pub rows: Vec<String>,
    /// What it is worth in coins; 0 leaves the worth to the game.
    #[serde(default)]
    pub price: u32,
    /// common (or empty), uncommon, rare, legendary.
    #[serde(default)]
    pub rarity: String,
    /// Dice of healing when used up, dice of harm when thrown, cells of light when lit.
    #[serde(default)]
    pub heal: String,
    #[serde(default)]
    pub damage: String,
    #[serde(default)]
    pub light: u8,
    /// Once worn, it will not come off until the curse is lifted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cursed: bool,
    /// What it truly is, while nobody knows: its name and what it does, told when it is
    /// identified. Empty for a thing that is what it looks like.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub true_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub true_description: String,
    /// It must be attuned to before its power works; a hero is attuned to three at most.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attune: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attuned: bool,
    /// What it lets its bearer do, as an ability of the hero's own while attuned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<rules::Feat>,
}

impl Item {
    /// Whether it is still not known for what it is.
    pub fn unidentified(&self) -> bool {
        !self.true_name.is_empty() || !self.true_description.is_empty()
    }

    /// It is known now for what it is.
    pub fn reveal(&mut self) {
        if !self.true_name.trim().is_empty() {
            self.name = std::mem::take(&mut self.true_name);
        }
        if !self.true_description.trim().is_empty() {
            self.description = std::mem::take(&mut self.true_description);
        }
        self.true_name.clear();
        self.true_description.clear();
    }

    /// The thing as the master would write it in "give", "contents" or "shop".
    pub fn as_draft(&self) -> Value {
        let mut draft = serde_json::json!({ "name": self.name, "description": self.description, "kind": self.kind, "rows": self.rows, "heal": self.heal, "damage": self.damage, "price": self.price, "rarity": self.rarity });
        if let Some((w, h)) = self.size_cells {
            draft["size"] = serde_json::json!([w, h]);
        }
        if let Some(gear) = &self.gear {
            draft["gear"] = gear.clone().into();
        }
        if self.light > 0 {
            draft["light"] = self.light.into();
        }
        if self.cursed {
            draft["cursed"] = true.into();
        }
        if self.attune {
            draft["attune"] = true.into();
        }
        if let Some(power) = &self.power {
            draft["power"] = serde_json::to_value(power).unwrap_or_default();
        }
        if self.unidentified() {
            draft["true_name"] = self.true_name.clone().into();
            draft["true_description"] = self.true_description.clone().into();
        }
        draft
    }
}

/// One hero's bag: the grid of things, and the light in the off hand.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Bag {
    pub inventory: Vec<Item>,
    pub held: Option<Item>,
    /// Things of the master's own that the hero wears or wields now: taken off, each comes
    /// back into the bag as itself, with its name and picture.
    pub worn_as: Vec<Item>,
    /// The names of the things kept at hand, a key each; empty for a free slot.
    pub quick: Vec<String>,
    /// Coins: each hero's own.
    pub gold: u32,
}

/// What the master may say about a thing it gives, beyond its name.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct ItemTraits {
    pub kind: String,
    /// [cells across, cells down], or "1x3".
    pub size: Value,
    pub rows: Vec<String>,
    pub heal: String,
    pub damage: String,
    pub light: Value,
    /// The weapon or armour of the rules this works as, for a thing to wield or wear.
    pub gear: String,
    /// What it costs in a shop, in coins.
    pub price: Value,
    /// common, uncommon, rare or legendary.
    pub rarity: String,
    /// How much better than the book's a weapon or armour is: +1 to +3.
    pub bonus: Value,
    /// Once worn it will not come off.
    pub cursed: bool,
    /// It must be attuned to, and what it lets its bearer do while it is.
    pub attune: bool,
    pub power: Option<rules::Feat>,
    /// What it truly is, kept from the players until it is identified.
    pub true_name: String,
    pub true_description: String,
}

impl ItemTraits {
    fn size(&self) -> Option<(u8, u8)> {
        let pair = match &self.size {
            Value::Array(v) if v.len() >= 2 => Some((v[0].as_f64()?, v[1].as_f64()?)),
            Value::String(s) => {
                let (a, b) = s.split_once(['x', 'х', '*', ' '])?;
                Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
            }
            _ => None,
        }?;
        Some((pair.0.round().clamp(1.0, 4.0) as u8, pair.1.round().clamp(1.0, 4.0) as u8))
    }

    fn light(&self) -> u8 {
        match &self.light {
            Value::Number(n) => n.as_f64().unwrap_or(0.0).round().clamp(0.0, 8.0) as u8,
            Value::Bool(true) => 4,
            Value::String(s) => s.trim().parse::<f64>().map_or(0, |n| n.round().clamp(0.0, 8.0) as u8),
            _ => 0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    Master,
    Player,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Line {
    pub speaker: Speaker,
    pub text: String,
}

/// Everything the game master needs to remember, apart from the map: what the party carries,
/// what was said lately, and what was said long ago in shorter words.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Story {
    /// What the party carried before each hero had a bag of their own; moved into the first
    /// hero's bag when a save from then is opened.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub inventory: Vec<Item>,
    /// Each hero's bag, by the hero's place in the party.
    #[serde(default)]
    pub bags: Vec<Bag>,

    /// The story since the last chapter was written, word for word.
    pub log: Vec<Line>,
    /// Older story, one detailed summary per chapter.
    pub chapters: Vec<String>,
    /// Facts that must never be forgotten; only ever added to.
    pub facts: Vec<String>,
}

const MAX_FACTS: usize = 300;
/// Lines of the newest story kept word for word when a chapter is written, so the master
/// does not lose the thread of the scene in progress.
pub const KEPT_LINES: usize = 6;

impl Story {
    pub fn say(&mut self, speaker: Speaker, text: &str) {
        let text = text.trim();
        if !text.is_empty() {
            self.log.push(Line { speaker, text: text.to_string() });
        }
    }

    /// A rough count of the tokens the word-for-word story takes in a request. Counting
    /// exactly would cost a request; three characters to a token is close for mixed text and
    /// errs on the side of compressing early.
    pub fn log_tokens(&self) -> usize {
        self.log.iter().map(|l| l.text.chars().count() + 8).sum::<usize>() / 3
    }

    /// Whether the story has grown enough that the older part should be written up.
    pub fn needs_chapter(&self, budget_tokens: usize) -> bool {
        self.log.len() > KEPT_LINES && self.log_tokens() * 5 >= budget_tokens * 4
    }

    /// Replaces the first `upto` lines with a chapter the master wrote about them.
    pub fn close_chapter_upto(&mut self, upto: usize, chapter: &str, facts: &[String]) {
        if !chapter.trim().is_empty() {
            self.chapters.push(chapter.trim().to_string());
            let upto = upto.min(self.log.len());
            self.log.drain(..upto);
        }
        for fact in facts {
            self.remember(fact);
        }
    }

    /// Replaces the oldest `count` chapters with one the master wrote of them, kept first.
    pub fn merge_chapters(&mut self, count: usize, chapter: &str, facts: &[String]) {
        if !chapter.trim().is_empty() && count >= 1 {
            let count = count.min(self.chapters.len());
            self.chapters.splice(..count, [chapter.trim().to_string()]);
        }
        for fact in facts {
            self.remember(fact);
        }
    }

    /// Replaces all but the newest lines with a chapter the master wrote about them.
    pub fn close_chapter(&mut self, chapter: &str, facts: &[String]) {
        if !chapter.trim().is_empty() {
            self.chapters.push(chapter.trim().to_string());
            let keep_from = self.log.len().saturating_sub(KEPT_LINES);
            self.log.drain(..keep_from);
        }
        for fact in facts {
            self.remember(fact);
        }
    }

    pub fn remember(&mut self, fact: &str) {
        let fact = fact.trim();
        if !fact.is_empty() && self.facts.len() < MAX_FACTS && !self.facts.iter().any(|f| f.eq_ignore_ascii_case(fact)) {
            self.facts.push(fact.to_string());
        }
    }

}

/// A thing as the master wrote it: a name, a description and what else it said.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct ThingDraft {
    pub name: String,
    pub description: String,
    #[serde(flatten)]
    pub traits: ItemTraits,
}

impl ThingDraft {
    pub fn item(&self) -> Option<Item> {
        let name = self.name.trim();
        if name.is_empty() {
            return None;
        }
        let traits = &self.traits;
        Some(Item {
            name: name.to_string(),
            description: self.description.trim().to_string(),
            count: 1,
            gear: crate::bag::gear_like(name, &traits.kind, &traits.gear).map(|index| {
                // A better weapon or coat is the same gear, one to three better.
                let better = traits.bonus.as_f64().or_else(|| traits.bonus.as_str().and_then(|s| s.trim().trim_start_matches('+').parse().ok())).unwrap_or(0.0).clamp(0.0, 3.0) as i32;
                if better > 0 && index != "shield" { format!("{}+{better}", rules::gear(&index).0) } else { index }
            }),
            price: traits.price.as_f64().or_else(|| traits.price.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0.0).clamp(0.0, 1_000_000.0) as u32,
            rarity: match traits.rarity.trim().to_lowercase().as_str() {
                "uncommon" | "необычный" => "uncommon".into(),
                "rare" | "редкий" => "rare".into(),
                "legendary" | "epic" | "легендарный" => "legendary".into(),
                _ => String::new(),
            },
            at: None,
            kind: traits.kind.trim().to_lowercase(),
            size_cells: traits.size(),
            turned: false,
            rows: traits.rows.clone(),
            heal: traits.heal.trim().to_string(),
            damage: traits.damage.trim().to_string(),
            light: traits.light(),
            cursed: traits.cursed,
            attune: traits.attune,
            attuned: false,
            power: traits.power.clone(),
            true_name: traits.true_name.trim().to_string(),
            true_description: traits.true_description.trim().to_string(),
        })
    }
}

/// A change to the living world, carried out once the effects have been read.
enum Living {
    Faction(String, String, String, Option<i64>),
    Standing(String, i64),
    Thread(String),
    ThreadDone(String),
    Threat(String, String, String, f64),
    ThreatEnd(String),
}

impl World {
    /// Holds a thing the master hands over to what the party's level allows: a bonus of one
    /// up to level 4, two up to 10, three after; where the caps are lifted, nothing.
    pub fn temper(&self, mut item: Item) -> Item {
        if !self.limited() {
            return item;
        }
        let most = match self.party_level() {
            0..=4 => 1,
            5..=10 => 2,
            _ => 3,
        };
        if let Some(index) = item.gear.clone() {
            let (base, better) = rules::gear(&index);
            if better > most {
                item.gear = Some(format!("{base}+{most}"));
            }
        }
        item
    }

    /// What a thing is worth in coins: what the master said, or what its kind usually fetches.
    pub fn worth(item: &Item) -> u32 {
        if item.price > 0 {
            return item.price;
        }
        let base = match item.kind.as_str() {
            "key" | "quest" | "gold" => 0,
            "junk" => 1,
            "food" | "light" => 2,
            "potion" => 50,
            "weapon" => 15,
            "armor" | "armour" => 40,
            _ if item.gear.is_some() => 15,
            _ => 5,
        };
        let better = item.gear.as_deref().map_or(0, |g| rules::gear(g).1) as u32;
        let rarity = match item.rarity.as_str() {
            "uncommon" => 4,
            "rare" => 20,
            "legendary" => 100,
            _ => 1,
        };
        base * rarity * (1 + better * better * 10)
    }

    /// The chance, in hundredths, that the best of the party passes the check a choice
    /// begins with; nothing for a choice that needs no die.
    pub fn chance(&self, action: &Action) -> Option<u8> {
        let (ability, skill, dc) = action.effects.iter().find_map(|e| match e {
            Effect::Check { ability, skill, dc, .. } => Some((Ability::from_index(ability.trim())?, skill.as_ref().map(|s| s.trim().to_lowercase().replace([' ', '_'], "-")).filter(|s| !s.is_empty()), (*dc).clamp(1, 40) as i32)),
            _ => None,
        })?;
        let bonus = self.party.iter().enumerate().filter(|(i, h)| !h.is_down() && self.takes_part(*i)).map(|(_, h)| h.check_bonus(ability, skill.as_deref())).max().unwrap_or(0);
        // A d20 plus the bonus must reach the difficulty.
        Some((((21 - (dc - bonus)).clamp(0, 20)) * 5) as u8)
    }
}

impl Bag {
    pub fn give_with(&mut self, name: &str, description: &str, traits: &ItemTraits) {
        let draft = ThingDraft { name: name.to_string(), description: description.to_string(), traits: traits.clone() };
        if let Some(item) = draft.item() {
            self.receive(item);
        }
    }

    /// A thing into the bag: onto a heap of the same name, or a place of its own. Gear lies
    /// apart, one piece to a place.
    pub fn receive(&mut self, item: Item) {
        match self.inventory.iter_mut().find(|i| item.gear.is_none() && i.gear.is_none() && i.name.to_lowercase() == item.name.to_lowercase()) {
            Some(heap) => heap.count += item.count.max(1),
            None => {
                self.inventory.push(Item { at: None, count: item.count.max(1), ..item });
                self.pack();
            }
        }
    }

    pub fn take(&mut self, name: &str) -> bool {
        let wanted = name.trim().to_lowercase();
        let Some(at) = self.inventory.iter().position(|i| i.name.to_lowercase() == wanted) else { return false };
        if self.inventory[at].count > 1 {
            self.inventory[at].count -= 1;
        } else {
            self.inventory.remove(at);
        }
        true
    }
}

thread_local! {
    /// The size of the place effects are being applied to: set at the start of `apply`.
    static BOUNDS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((MAP_W, MAP_H)) };
}

fn clamp_cell(x: i64, y: i64) -> (usize, usize) {
    let (w, h) = BOUNDS.with(|b| b.get());
    (x.clamp(0, w as i64 - 1) as usize, y.clamp(0, h as i64 - 1) as usize)
}

/// Characters a location may use for tiles added after it was drawn.
const SPARE_SYMBOLS: &str = "!$^()[]{}<>?/|`'\"-_";

impl Location {
    /// Whether the party has seen a cell of this place.
    pub fn was_seen(&self, x: usize, y: usize) -> bool {
        self.seen.get(y).is_some_and(|row| row & (1 << x) != 0)
    }

    /// Marks the cells within `reach` cells of a point as seen. True when any was new.
    pub fn reveal(&mut self, cx: f32, cy: f32, reach: f32) -> bool {
        let (map_w, map_h) = self.size();
        self.seen.resize(map_h, 0);
        let mut new = false;
        for y in 0..map_h {
            for x in 0..map_w {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                if dx * dx + dy * dy <= reach * reach && self.seen[y] & (1 << x) == 0 {
                    self.seen[y] |= 1 << x;
                    new = true;
                }
            }
        }
        new
    }

    fn has_thing(&self, id: &str) -> bool {
        self.props.iter().any(|p| p.id == id) || self.creatures.iter().any(|c| c.id == id)
    }

    /// Changes the tile of one cell, giving the tile a map symbol if it has none yet.
    fn set_tile(&mut self, x: usize, y: usize, tile: &str) -> bool {
        let symbol = match self.legend.iter().find(|(_, id)| id.as_str() == tile) {
            Some((symbol, _)) => *symbol,
            None => {
                let Some(free) = SPARE_SYMBOLS.chars().find(|c| !self.legend.contains_key(c)) else { return false };
                self.legend.insert(free, tile.to_string());
                free
            }
        };
        let mut row: Vec<char> = self.map[y].chars().collect();
        row[x] = symbol;
        self.map[y] = row.into_iter().collect();
        true
    }
}

impl World {
    /// Applies the master's effects to the place the party is in. `me` is the thing whose
    /// action is being carried out, for the id `self`. What could not be done is noted and
    /// skipped: an effect naming something that is not there must not stop the rest.
    pub fn apply(&mut self, effects: &[Effect], me: Option<&str>) -> Vec<String> {
        if effects.iter().any(Effect::steers) {
            let mut notes = Vec::new();
            let now = self.unfold(effects, me, 0, &mut notes);
            notes.extend(self.apply(&now, me));
            return notes;
        }
        let mut notes = Vec::new();
        let here = self.current.clone();
        BOUNDS.with(|b| b.set(self.here().size()));
        let resolve = |id: &str| if id == "self" { me.unwrap_or("self").to_string() } else { slug(id) };
        self.ensure_bags();
        // Whose bag a thing goes into: the hero named, or the one who acted.
        let names: Vec<String> = self.party.iter().map(|h| slug(&h.name)).collect();
        let acting = self.acting.filter(|a| *a < self.party.len()).unwrap_or(0);
        let bag_of = |to: &str| names.iter().position(|n| !to.trim().is_empty() && *n == slug(to)).unwrap_or(acting);
        let mut moved: Vec<(usize, (usize, usize))> = Vec::new();
        // The heroes here: what is used up is taken from their bags, never from one far off.
        let with_us: Vec<bool> = (0..self.party.len()).map(|h| self.takes_part(h)).collect();
        // Where each hero stands now, for what is handed from one to another.
        let hero_cells: Vec<(i32, i32)> = (0..self.party.len()).map(|h| self.hero_cell(h)).collect();
        // Where the story puts heroes, settled once all the ground of the answer is laid:
        // a bridge laid after the step onto it in the list is still stepped onto.
        let mut hero_moves: Vec<(Vec<usize>, (usize, usize))> = Vec::new();
        let mut travel: Option<(String, String, Vec<usize>)> = None;
        let mut travel_look = String::new();
        let most_better = if !self.limited() {
            3
        } else {
            match self.party_level() {
                0..=4 => 1,
                5..=10 => 2,
                _ => 3,
            }
        };
        let mut living: Vec<Living> = Vec::new();
        let mut joining: Vec<(String, bool, u32)> = Vec::new();
        let mut leaving: Vec<String> = Vec::new();
        let mut until: Option<String> = None;
        let mut passed = 0u32;
        let mut gold: Vec<(usize, i64)> = Vec::new();
        // The heroes in this scene: those the word "party" means here.
        let present: Vec<usize> = (0..self.party.len()).filter(|i| !self.party[*i].dead && self.takes_part(*i) && self.hero_place(*i) == here).collect();
        let present = if present.is_empty() { (0..self.party.len().min(1)).collect() } else { present };
        let doers: Vec<usize> = self.actors.iter().copied().filter(|h| present.contains(h)).collect();
        let doers = if doers.is_empty() { present.clone() } else { doers };
        let heroes_named = |id: &str| -> Vec<usize> {
            match id {
                // Said of everyone, it is everyone here.
                "everyone" | "all" => present.clone(),
                // "The party", in an answer to what some of the heroes did, is those who
                // did it: the others stay where their players left them.
                "party" | "hero" | "heroes" | "player" | "players" => doers.clone(),
                _ => names.iter().position(|n| *n == id).into_iter().collect(),
            }
        };
        // Where the party stands, for what is left on the ground with no cell given.
        let party_cell = {
            let (x, y) = self.player.cell();
            clamp_cell(x as i64, y as i64)
        };
        // Who sees a sight: the heroes named, or those near its cell; `None` when it was
        // meant for some and none of them is there; empty for everyone in the place.
        let hero_names: Vec<String> = self.party.iter().map(|h| h.name.clone()).collect();
        let watchers = |audience: &Audience| -> Option<Vec<String>> {
            let named: Vec<String> = audience.who.iter().flat_map(|w| heroes_named(&slug(w))).filter_map(|h| hero_names.get(h).cloned()).collect();
            if !audience.who.is_empty() {
                return (!named.is_empty()).then_some(named);
            }
            match (audience.x, audience.y, audience.radius) {
                (Some(x), Some(y), r) if r > 0 => {
                    // Only those near enough: a blast in the cellar is not felt across the field.
                    let near: Vec<String> = present.iter().filter(|h| {
                        let (hx, hy) = hero_cells[**h];
                        (hx as i64 - x).abs().max((hy as i64 - y).abs()) <= r
                    }).filter_map(|h| hero_names.get(*h).cloned()).collect();
                    (!near.is_empty()).then_some(near)
                }
                _ => Some(Vec::new()),
            }
        };
        for (n, effect) in effects.iter().enumerate() {
            // Effects on the party itself come first: they need the whole world, not just
            // the place.
            match effect {
                Effect::Check { ability, skill, dc, success, failure, who, save, edge, vs } => {
                    let Some(ability) = Ability::from_index(ability.trim()) else {
                        notes.push(format!("check: there is no ability '{ability}'"));
                        continue;
                    };
                    let skill = skill.as_ref().map(|s| s.trim().to_lowercase().replace([' ', '_'], "-")).filter(|s| !s.is_empty());
                    // Everything after a check waits for the die.
                    self.pending_place = self.current.clone();
                    let words: Vec<String> = who.iter().map(|w| slug(w)).filter(|w| !w.is_empty()).collect();
                    let heroes: Vec<usize> = match words.first().map(String::as_str) {
                        Some("best") => Vec::new(),
                        Some("group" | "everyone" | "all" | "party") => present.clone(),
                        Some(_) => words.iter().flat_map(|w| heroes_named(w)).collect(),
                        // The one whose deed it is, or the first of those who acted.
                        None => doers.iter().copied().find(|h| *h == acting).or_else(|| doers.first().copied()).into_iter().collect(),
                    };
                    let edge = match edge.trim().to_lowercase().as_str() {
                        "advantage" | "adv" => rules::dice::Edge::Advantage,
                        "disadvantage" | "dis" => rules::dice::Edge::Disadvantage,
                        _ => rules::dice::Edge::Plain,
                    };
                    let vs = Some(resolve(vs)).filter(|v| !v.is_empty());
                    self.pending = Some(PendingCheck { ability, skill, difficulty: (*dc).clamp(1, 40) as i32, success: success.clone(), failure: failure.clone(), me: me.map(str::to_string), rest: effects[n + 1..].to_vec(), heroes, save: *save, edge, vs });
                    break;
                }
                Effect::Kill { id } => {
                    let id = resolve(id);
                    if !self.slay(&id) {
                        notes.push(format!("kill: nothing called '{id}' is here"));
                    }
                    continue;
                }
                Effect::Damage { id, amount, save, dc, half } => {
                    let who = resolve(id);
                    let heroes = matches!(who.as_str(), "" | "party" | "hero" | "heroes" | "player" | "players" | "everyone" | "all") || names.iter().any(|n| *n == who);
                    if heroes {
                        // The one named; everyone here when said of all; otherwise the one
                        // who did what the story answers, or the first of those who did.
                        let hit = match who.as_str() {
                            "everyone" | "all" => present.clone(),
                            "" | "party" | "hero" | "heroes" | "player" | "players" => doers.iter().copied().find(|h| *h == acting).or_else(|| doers.first().copied()).into_iter().collect(),
                            _ => heroes_named(&who),
                        };
                        let save = Ability::from_index(save.trim().to_lowercase().get(..3).unwrap_or(""));
                        match save {
                            // One roll of the dice for all caught; each saves on its own.
                            Some(ability) => {
                                let mut rng = Rng::from_clock();
                                let rolled = rules::Dice::parse(amount, 0).map_or(0, |d| d.roll(&mut rng)).clamp(0, self.story_cap());
                                for hero in hit {
                                    let saved = self.hero_saves(hero, ability, (*dc).clamp(1, 40) as i32, &mut rng);
                                    let taken = match (saved, *half) {
                                        (false, _) => rolled,
                                        (true, true) => rolled / 2,
                                        (true, false) => 0,
                                    };
                                    self.hurt_hero(hero, &taken.to_string(), &mut rng);
                                }
                            }
                            None => {
                                for hero in hit {
                                    self.hurt_hero(hero, amount, &mut Rng::from_clock());
                                }
                            }
                        }
                    } else {
                        let dealt = rules::Dice::parse(amount, 0).map_or(0, |d| d.roll(&mut Rng::from_clock()));
                        if !self.wound(&who, dealt) {
                            notes.push(format!("damage: nothing called '{who}' is here"));
                        }
                    }
                    continue;
                }
                Effect::Heal { amount, id } => {
                    match heroes_named(&resolve(id)).first().copied().filter(|_| !id.trim().is_empty()) {
                        Some(hero) => {
                            let healed = rules::Dice::parse(amount, 0).map_or(0, |d| d.roll(&mut Rng::from_clock())).clamp(0, self.story_cap());
                            self.heal_hero(hero, healed);
                        }
                        None => {
                            let id = resolve(id);
                            let healed = rules::Dice::parse(amount, 0).map_or(0, |d| d.roll(&mut Rng::from_clock())).clamp(0, self.story_cap());
                            let companion = self.companions.iter().position(|c| c.creature.id == id || slug(&c.creature.name) == id);
                            if !id.is_empty() && self.here().creatures.iter().any(|c| c.id == id) {
                                // A creature here mends: in the fight, or what it carries from before.
                                if let Some(fighter) = self.fighter_mut(&id) {
                                    fighter.mend(healed);
                                } else if let Some(c) = self.locations.get_mut(&self.current.clone()).and_then(|l| l.creatures.iter_mut().find(|c| c.id == id)) {
                                    c.hurt = (c.hurt - healed).max(0);
                                }
                            } else if let Some(n) = companion.filter(|_| !id.is_empty()) {
                                match self.fighter_mut(&format!("ally_{n}")) {
                                    Some(fighter) => fighter.mend(healed),
                                    None => {
                                        let c = &mut self.companions[n];
                                        c.hp = (c.hp + healed).min(c.max_hp);
                                    }
                                }
                            } else {
                                self.heal_party(amount, &mut Rng::from_clock());
                            }
                        }
                    }
                    continue;
                }
                Effect::Xp { amount } => {
                    let ups = self.award_story_xp(*amount);
                    self.level_ups.extend(ups);
                    continue;
                }
                Effect::Fight { with, surprise } => {
                    // Those named turn on the party; with nobody named and nobody hostile,
                    // whoever stands nearest does: a fight the story began must be fought.
                    let here_id = self.current.clone();
                    let (px, py) = self.player.cell();
                    if let Some(location) = self.locations.get_mut(&here_id) {
                        let named: Vec<String> = with.iter().map(|id| resolve(id)).collect();
                        for creature in location.creatures.iter_mut().filter(|c| named.contains(&c.id)) {
                            creature.attitude = Attitude::Hostile;
                        }
                        if !location.creatures.iter().any(|c| c.attitude == Attitude::Hostile) {
                            if let Some(nearest) = location.creatures.iter_mut().min_by_key(|c| (c.x as i32 - px).abs() + (c.y as i32 - py).abs()) {
                                nearest.attitude = Attitude::Hostile;
                            }
                        }
                    }
                    if !self.start_fight(Rng::from_clock()) {
                        notes.push("fight: nothing hostile is here".to_string());
                    } else {
                        let side = match surprise.trim().to_lowercase().as_str() {
                            "party" | "heroes" | "players" => Some(rules::Side::Party),
                            "enemies" | "enemy" | "foes" | "monsters" => Some(rules::Side::Enemy),
                            _ => None,
                        };
                        if let (Some(side), Some(fight)) = (side, self.fight.as_mut()) {
                            fight.surprise(side);
                        }
                    }
                    continue;
                }
                Effect::Deed { hero } => {
                    self.deed(hero, &mut Rng::from_clock());
                    continue;
                }
                Effect::TileAction { tile, label, outcome, effects: steps, needs, remove } => {
                    match self.tiles.get_mut(&slug(tile)) {
                        Some(def) => {
                            def.actions.retain(|a| a.label.trim() != label.trim());
                            if !remove {
                                def.actions.push(ActionDraft { label: label.trim().to_string(), outcome: outcome.trim().to_string(), effects: steps.clone(), needs: needs.trim().to_string(), ..ActionDraft::default() });
                            }
                        }
                        None => notes.push(format!("tile_action: there is no tile '{tile}'")),
                    }
                    continue;
                }
                Effect::Rest { kind } => {
                    if kind.trim() == "short" {
                        let mut rng = Rng::from_clock();
                        for h in present.clone() {
                            self.party[h].short_rest(&mut rng);
                        }
                    } else {
                        self.long_rest();
                    }
                    continue;
                }
                Effect::Peace => {
                    if self.fight_here() {
                        self.end_fight();
                    }
                    if let Some(place) = self.locations.get_mut(&here) {
                        for c in place.creatures.iter_mut().filter(|c| c.attitude == Attitude::Hostile) {
                            c.attitude = Attitude::Neutral;
                        }
                    }
                    continue;
                }
                Effect::Seize { who, what, names, into, place } => {
                    let heroes: Vec<usize> = if who.is_empty() { doers.clone() } else { who.iter().flat_map(|w| heroes_named(&slug(w))).collect() };
                    let mut taken = Vec::new();
                    for hero in heroes {
                        taken.extend(self.seize_from(hero, what, names));
                    }
                    if taken.is_empty() {
                        notes.push("seize: the heroes had none of it".to_string());
                    } else if into.trim().is_empty() {
                        // Taken and kept by nobody in particular: gone.
                    } else {
                        let place = if place.trim().is_empty() { here.clone() } else { slug(place) };
                        self.seized.push(crate::model::Seized { place, id: slug(into), items: taken });
                        self.deliver_seized();
                    }
                    continue;
                }
                Effect::Status { who, name, description, hold, hours, remove, condition, id: one } => {
                    let who: Vec<String> = who.iter().cloned().chain(Some(one.trim().to_string()).filter(|o| !o.is_empty())).collect();
                    // A condition of the rules, named as such or plain from the name.
                    let condition = rules::Condition::parse(condition).or_else(|| rules::Condition::parse(name));
                    let name = match (name.trim(), condition) {
                        ("", Some(c)) => {
                            let word = c.index();
                            word[..1].to_uppercase() + &word[1..]
                        }
                        (name, _) => name.to_string(),
                    };
                    // Heroes by name, and creatures here by id.
                    let mut targets: Vec<(String, Option<usize>)> = Vec::new();
                    if who.is_empty() {
                        targets.extend(doers.iter().filter_map(|i| self.party.get(*i).map(|h| (h.name.clone(), Some(*i)))));
                    }
                    for w in &who {
                        let heroes = heroes_named(&slug(w));
                        let id = resolve(w);
                        if !heroes.is_empty() {
                            targets.extend(heroes.iter().filter_map(|i| self.party.get(*i).map(|h| (h.name.clone(), Some(*i)))));
                        } else if self.here().creatures.iter().any(|c| c.id == id) {
                            targets.push((id, None));
                        } else {
                            notes.push(format!("status: nobody called '{w}' is here"));
                        }
                    }
                    for (target, hero) in targets {
                        self.statuses.retain(|s| !(s.hero == target && (s.name.eq_ignore_ascii_case(&name) || (s.condition.is_some() && s.condition == condition))));
                        if !*remove && !name.is_empty() {
                            let until = (*hours > 0).then(|| self.clock + (*hours as u32).min(24 * 365) * 60);
                            self.statuses.push(crate::model::Status { hero: target.clone(), name: name.clone(), description: description.trim().to_string(), hold: *hold, until, condition });
                        }
                        match hero {
                            Some(i) => self.refit_hold(i),
                            None => self.refit_creature(&target),
                        }
                    }
                    continue;
                }
                Effect::Hero { who, feat, forget, scores, max_hp, xp, restore, inspiration, stabilize } => {
                    let heroes: Vec<usize> = if who.is_empty() { doers.clone() } else { who.iter().flat_map(|w| heroes_named(&slug(w))).collect() };
                    let limits = self.limited();
                    let xp_cap = self.story_xp_cap();
                    for i in heroes {
                        let Some(hero) = self.party.get_mut(i) else { continue };
                        if let Some(feat) = feat.clone() {
                            hero.grant(feat, limits);
                        }
                        if !forget.trim().is_empty() {
                            hero.feats.retain(|f| !f.name.eq_ignore_ascii_case(forget.trim()));
                        }
                        for (ability, change) in scores {
                            if let Some(a) = Ability::from_index(&ability.trim().to_lowercase().chars().take(3).collect::<String>()) {
                                let score = &mut hero.scores[a as usize];
                                *score = (*score as i64 + change).clamp(1, 30) as i32;
                            }
                        }
                        if *max_hp != 0 {
                            hero.max_hp = (hero.max_hp as i64 + max_hp).clamp(1, 999) as i32;
                            hero.hp = (hero.hp as i64 + max_hp.max(&0)).min(hero.max_hp as i64) as i32;
                        }
                        let restore = restore.trim().to_lowercase();
                        if matches!(restore.as_str(), "slots" | "all") {
                            hero.slots_used = [0; 9];
                        }
                        if matches!(restore.as_str(), "hit_dice" | "hit-dice" | "all") {
                            hero.hit_dice_used = 0;
                        }
                        if matches!(restore.as_str(), "feats" | "all") {
                            hero.feats.iter_mut().for_each(|f| f.used = 0);
                        }
                        if let Some(inspired) = inspiration {
                            hero.inspiration = *inspired;
                        }
                        if *stabilize && !hero.dead {
                            hero.death = Default::default();
                        }
                        let name = hero.name.clone();
                        // Within the table's limits one grant may not skip levels; the master
                        // is told how much was given.
                        if *xp > xp_cap {
                            notes.push(format!("hero: {name} was given {xp_cap} experience of the {xp} asked: the table's limits allow no more at once"));
                        }
                        let ups = if *xp > 0 { hero.gain_xp((*xp).min(xp_cap) as u32) } else { Vec::new() };
                        self.level_ups.extend(ups.into_iter().map(|u| (name.clone(), u)));
                        // A fight going on fights with the hero as it is now.
                        let id = format!("hero_{i}");
                        let character = self.party[i].clone();
                        if let Some(fight) = self.fight.as_mut().filter(|f| f.index_of(&id).is_some()) {
                            fight.refit(&id, &character);
                        }
                        if let Some(fighter) = self.fighter_mut(&id) {
                            fighter.max_hp = character.max_hp;
                            fighter.hp = fighter.hp.min(character.max_hp);
                            if *stabilize && fighter.hp <= 0 && !fighter.dead {
                                fighter.stable = true;
                                fighter.death = Default::default();
                            }
                        }
                        self.refit_hold(i);
                    }
                    continue;
                }
                Effect::Item { name, who, reveal, cursed, attune, rename, description } => {
                    self.ensure_bags();
                    let heroes: Vec<usize> = if who.is_empty() { (0..self.party.len()).collect() } else { who.iter().flat_map(|w| heroes_named(&slug(w))).collect() };
                    let wanted = name.trim().to_lowercase();
                    let mut found = false;
                    let mut attuned_count: Vec<usize> = self.story.bags.iter().map(|b| b.inventory.iter().chain(b.held.iter()).chain(b.worn_as.iter()).filter(|i| i.attuned).count()).collect();
                    for i in heroes {
                        let Some(bag) = self.story.bags.get_mut(i) else { continue };
                        for item in bag.inventory.iter_mut().chain(bag.held.iter_mut()).chain(bag.worn_as.iter_mut()) {
                            if item.name.to_lowercase() != wanted && item.true_name.to_lowercase() != wanted {
                                continue;
                            }
                            found = true;
                            if *reveal {
                                item.reveal();
                            }
                            if let Some(cursed) = cursed {
                                item.cursed = *cursed;
                            }
                            if !rename.trim().is_empty() {
                                item.name = rename.trim().to_string();
                            }
                            if !description.trim().is_empty() {
                                item.description = description.trim().to_string();
                            }
                            // Attuning: three at most; a cursed thing will not be given up.
                            if let Some(on) = attune {
                                let attuned_already = attuned_count[i];
                                let power = item.power.clone();
                                if *on && !item.attuned && attuned_already < 3 {
                                    item.attuned = true;
                                    attuned_count[i] += 1;
                                    if let (Some(power), Some(hero)) = (power, self.party.get_mut(i)) {
                                        hero.grant(power, false);
                                    }
                                } else if *on && !item.attuned {
                                    notes.push(format!("item: {} is attuned to three things already", self.party.get(i).map_or("", |h| h.name.as_str())));
                                } else if !*on && item.attuned && !item.cursed {
                                    item.attuned = false;
                                    attuned_count[i] -= 1;
                                    if let (Some(power), Some(hero)) = (power, self.party.get_mut(i)) {
                                        hero.feats.retain(|f| !f.name.eq_ignore_ascii_case(power.name.trim()));
                                    }
                                }
                            }
                        }
                    }
                    if !found {
                        notes.push(format!("item: the heroes have nothing called '{name}'"));
                    }
                    continue;
                }
                Effect::Hide { remove } => {
                    self.hidden = !*remove;
                    continue;
                }
                Effect::Exhaustion { who, change } => {
                    let heroes: Vec<usize> = if who.is_empty() { doers.clone() } else { who.iter().flat_map(|w| heroes_named(&slug(w))).collect() };
                    for i in heroes {
                        let Some(hero) = self.party.get_mut(i) else { continue };
                        hero.exhaustion = (hero.exhaustion as i64 + change).clamp(0, 6) as u8;
                        // The sixth level is death.
                        if hero.exhaustion >= 6 {
                            hero.dead = true;
                            hero.hp = 0;
                            if let Some(fighter) = self.fighter_mut(&format!("hero_{i}")) {
                                fighter.hp = 0;
                                fighter.dead = true;
                            }
                        }
                        self.refit_hold(i);
                    }
                    continue;
                }
                Effect::Revive { hero } => {
                    if !self.revive(hero) {
                        notes.push(format!("revive: nobody dead is called '{hero}'"));
                    }
                    continue;
                }
                _ => {}
            }
            let tiles = &self.tiles;
            let Some(location) = self.locations.get_mut(&here) else { break };
            match effect {
                Effect::Remove { id } => {
                    let id = resolve(id);
                    if !location.has_thing(&id) {
                        notes.push(format!("remove: nothing called '{id}' is here"));
                    }
                    location.props.retain(|p| p.id != id);
                    location.creatures.retain(|c| c.id != id);
                }
                Effect::Give { name, description, to, traits } => {
                    let b = bag_of(to);
                    if let Some(bag) = self.story.bags.get_mut(b) {
                        bag.give_with(name, description, traits);
                        // A generous master cannot hand a low-level hero the best blade there is.
                        for item in bag.inventory.iter_mut() {
                            if let Some(index) = item.gear.clone() {
                                let (base, better) = rules::gear(&index);
                                if better > most_better {
                                    item.gear = Some(format!("{base}+{most_better}"));
                                }
                            }
                        }
                    }
                }
                Effect::Take { name, from } => {
                    // Only from the bags of those whose deed this answers: what another player's
                    // hero carries is theirs, and is used only once they drop it for the others.
                    let named = bag_of(from);
                    // With no heroes made yet, what was found waits in the first bag.
                    let order: Vec<usize> = if doers.is_empty() { vec![named] } else { std::iter::once(named).filter(|b| doers.contains(b)).chain(doers.iter().copied()).collect() };
                    if !order.into_iter().any(|b| self.story.bags.get_mut(b).is_some_and(|bag| bag.take(name))) {
                        let owner = (0..self.story.bags.len()).find(|b| with_us.get(*b).copied().unwrap_or(false) && self.story.bags[*b].inventory.iter().any(|i| i.name.to_lowercase().contains(&name.to_lowercase())));
                        match owner.and_then(|b| self.party.get(b)) {
                            Some(hero) => notes.push(format!("take: '{name}' is carried by {}, whose player did not give it up", hero.name)),
                            None => notes.push(format!("take: the party has no '{name}'")),
                        }
                    }
                }
                Effect::Hand { name, to } => {
                    let giver = doers.iter().copied().find(|h| *h == acting).or_else(|| doers.first().copied());
                    let taker = heroes_named(&slug(to)).first().copied();
                    let wanted = name.trim().to_lowercase();
                    match (giver, taker) {
                        (Some(g), Some(t)) if g != t && present.contains(&t) => {
                            let (a, b) = (hero_cells[g], hero_cells[t]);
                            if (a.0 - b.0).abs() > 1 || (a.1 - b.1).abs() > 1 {
                                notes.push(format!("hand: {} is not beside {}: they walk up first", self.party[g].name, self.party[t].name));
                            } else if let Some(at) = self.story.bags.get(g).and_then(|bag| bag.inventory.iter().position(|i| i.name.to_lowercase() == wanted).or_else(|| bag.inventory.iter().position(|i| i.name.to_lowercase().contains(&wanted)))) {
                                let mut item = self.story.bags[g].inventory.remove(at);
                                item.at = None;
                                if let Some(bag) = self.story.bags.get_mut(t) {
                                    bag.receive(item);
                                }
                            } else {
                                notes.push(format!("hand: {} carries no '{name}'", self.party[g].name));
                            }
                        }
                        _ => notes.push(format!("hand: nobody here called '{to}' to hand '{name}' to")),
                    }
                }
                Effect::Describe { id, description, name } => {
                    let id = resolve(id);
                    if id == "here" || id == here {
                        if !description.trim().is_empty() {
                            location.description = description.trim().to_string();
                        }
                        if !name.trim().is_empty() {
                            location.name = name.trim().to_string();
                        }
                    } else if let Some(p) = location.props.iter_mut().find(|p| p.id == id) {
                        p.description = description.trim().to_string();
                    } else if let Some(c) = location.creatures.iter_mut().find(|c| c.id == id) {
                        c.description = description.trim().to_string();
                    } else {
                        notes.push(format!("describe: nothing called '{id}' is here"));
                    }
                }
                Effect::Attitude { id, attitude, regard } => {
                    let id = resolve(id);
                    match location.creatures.iter_mut().find(|c| c.id == id) {
                        Some(c) => {
                            if let Some(attitude) = attitude {
                                c.attitude = *attitude;
                            }
                            if let Some(regard) = regard {
                                c.regard = (*regard).clamp(-3, 3) as i8;
                            }
                        }
                        None => notes.push(format!("attitude: no creature called '{id}' is here")),
                    }
                }
                Effect::Move { id, x, y } => {
                    let id = resolve(id);
                    let wanted = clamp_cell(*x, *y);
                    if let Some(p) = location.props.iter_mut().find(|p| p.id == id) {
                        (p.x, p.y) = wanted;
                    } else if location.creatures.iter().any(|c| c.id == id) {
                        // The creature's own cell does not count as taken while it moves.
                        let mut without = location.clone();
                        without.creatures.retain(|c| c.id != id);
                        let free = |(cx, cy): (usize, usize)| !without.blocked(cx as i32, cy as i32, tiles) && without.exit_at(cx, cy).is_none();
                        if let (Some(cell), Some(c)) = (nearest(wanted, free), location.creatures.iter_mut().find(|c| c.id == id)) {
                            (c.x, c.y) = cell;
                        }
                    } else if !heroes_named(&id).is_empty() {
                        let heroes = heroes_named(&id);
                        // Onto a way out, those heroes take it.
                        if let Some(exit) = location.exit_at(wanted.0, wanted.1) {
                            travel = Some((exit.to.clone(), String::new(), heroes.clone()));
                        }
                        // They are carried, pushed or walk where the story says.
                        hero_moves.push((heroes, wanted));
                    } else {
                        notes.push(format!("move: nothing called '{id}' is here"));
                    }
                }
                Effect::Tile { x, y, tile, to } => {
                    let tile = slug(tile);
                    let (x, y) = clamp_cell(*x, *y);
                    let (x2, y2) = match to.as_slice() {
                        [x2, y2, ..] => clamp_cell(*x2, *y2),
                        _ => (x, y),
                    };
                    if !tiles.contains_key(&tile) {
                        notes.push(format!("tile: there is no tile '{tile}'"));
                    } else {
                        // Every cell from one corner to the other: a bridge, a wall, a flood.
                        'cells: for cy in y.min(y2)..=y.max(y2) {
                            for cx in x.min(x2)..=x.max(x2) {
                                if !location.set_tile(cx, cy, &tile) {
                                    notes.push("tile: the place cannot hold another kind of tile".to_string());
                                    break 'cells;
                                }
                            }
                        }
                    }
                }
                Effect::Secret { x, y, dc, kind, note, effects } => {
                    let (sx, sy) = clamp_cell(*x, *y);
                    let mut read_notes = Vec::new();
                    let effects = read_effects(effects, &mut read_notes);
                    notes.extend(read_notes);
                    location.secrets.push(crate::model::Secret { x: sx, y: sy, dc: (*dc).clamp(5, 30) as i32, kind: kind.trim().to_lowercase(), note: note.trim().to_string(), effects, found: false });
                }
                Effect::Spawn { kind, id, name, description, x, y, sprite, blocking, attitude, monster, stats, count, shop, faction, actions, contents, lock, key, size } => {
                    let prepared = read_actions(actions, &mut notes);
                    let mut id = slug(id);
                    if id.is_empty() {
                        id = "thing".to_string();
                    }
                    let base = id.clone();
                    let mut n = 2;
                    while location.has_thing(&id) {
                        id = format!("{base}_{n}");
                        n += 1;
                    }
                    let mut sprite = slug(sprite);
                    if !self.sprites.contains_key(&sprite) {
                        notes.push(format!("spawn: sprite '{sprite}' was not drawn"));
                        sprite = MARKER_SPRITE.to_string();
                    }
                    let wanted = clamp_cell(*x, *y);
                    let name = if name.trim().is_empty() { id.clone() } else { name.trim().to_string() };
                    if kind.trim().eq_ignore_ascii_case("creature") {
                        // Something large needs every one of its cells free, not only its own.
                        let side = (*size).clamp(1, 3) as usize;
                        let free = |(cx, cy): (usize, usize)| (0..side).all(|dx| (0..side).all(|dy| !location.blocked((cx + dx) as i32, (cy + dy) as i32, tiles) && location.exit_at(cx + dx, cy + dy).is_none()));
                        if let Some((cx, cy)) = nearest(wanted, free) {
                            location.creatures.push(Creature { id, name, description: description.trim().to_string(), x: cx, y: cy, sprite, attitude: *attitude, actions: prepared, monster: monster.as_deref().map(|m| m.trim().to_lowercase().replace([' ', '_'], "-")).filter(|m| !m.is_empty()), stats: stats.clone(), count: (*count).clamp(0, 8) as u8, mustered: false, stock: crate::build::stock_of(shop), wares: Vec::new(), shop_day: 0, haggle: 0, regard: 0, markup: 0, haggled: false, lines: Vec::new(), every: 0, random_lines: false, said: 0, size: (*size).clamp(1, 3) as u8, faction: slug(faction), hurt: 0 });
                        }
                    } else {
                        let chest = (!contents.is_empty() || *lock > 0 || !key.trim().is_empty()).then(|| crate::model::Chest { items: contents.iter().filter_map(ThingDraft::item).collect(), lock: (*lock).clamp(0, 30) as i32, key: key.trim().to_string(), open: false });
                        location.props.push(Prop { id, name, description: description.trim().to_string(), x: wanted.0, y: wanted.1, blocking: *blocking, sprite, actions: prepared, body: None, chest, size: (*size).clamp(1, 3) as u8 });
                    }
                }
                Effect::Exit { x, y, to, label, remove } => {
                    let to = slug(to);
                    let (x, y) = clamp_cell(*x, *y);
                    if *remove {
                        let before = location.exits.len();
                        location.exits.retain(|e| !((e.x, e.y) == (x, y) || (!to.is_empty() && e.to == to)));
                        if location.exits.len() == before {
                            notes.push(format!("exit: no way out at ({x}, {y}) to close"));
                        }
                    } else if to.is_empty() || to == here {
                        notes.push("exit: it leads nowhere".to_string());
                    } else if location.exit_at(x, y).is_some() {
                        notes.push(format!("exit: cell ({x}, {y}) already has an exit"));
                    } else {
                        location.exits.push(Exit { x, y, to: to.clone(), label: label.trim().to_string() });
                        if !self.locations.contains_key(&to) {
                            let name = if label.trim().is_empty() { to.clone() } else { label.trim().to_string() };
                            self.stubs.entry(to).or_insert(Stub { name, description: String::new() });
                        }
                    }
                }
                Effect::Fact { text } => self.story.remember(text),
                Effect::Light { light } => {
                    let light = light.trim().to_lowercase();
                    match light.as_str() {
                        // The hour is the world's: the clock moves on to it.
                        "day" | "dusk" | "night" => until = Some(light),
                        _ => location.light = light,
                    }
                }
                Effect::Faction { id, name, description, standing } => living.push(Living::Faction(id.clone(), name.clone(), description.clone(), *standing)),
                Effect::Standing { id, change } => living.push(Living::Standing(id.clone(), (*change).clamp(-3, 3))),
                Effect::Thread { text } => living.push(Living::Thread(text.trim().to_string())),
                Effect::ThreadDone { text } => living.push(Living::ThreadDone(text.trim().to_lowercase())),
                Effect::Threat { name, what, rumour, hours } => living.push(Living::Threat(name.trim().to_string(), what.trim().to_string(), rumour.trim().to_string(), hours.as_f64().unwrap_or(24.0).clamp(0.5, 24.0 * 30.0))),
                Effect::ThreatEnd { name } => living.push(Living::ThreatEnd(name.trim().to_lowercase())),
                Effect::Join { id, mount, wage } => joining.push((resolve(id), *mount, (*wage).clamp(0, 100_000) as u32)),
                Effect::Dismiss { id } => leaving.push(resolve(id)),
                Effect::Time { hours } => passed += (hours.as_f64().unwrap_or(0.0).clamp(0.0, 240.0) * 60.0) as u32,
                Effect::Gold { amount, to } => {
                    let hero = if to.trim().is_empty() { acting } else { bag_of(to) };
                    gold.push((hero, (*amount).clamp(-1_000_000, 1_000_000)));
                }
                Effect::Clean { x, y } => {
                    let cell = if *x >= 0 && *y >= 0 { clamp_cell(*x, *y) } else { party_cell };
                    // Beside the party counts too: what one picks up is rarely exactly underfoot.
                    let near = |m: &crate::model::Mark| m.x.abs_diff(cell.0) <= 1 && m.y.abs_diff(cell.1) <= 1;
                    if !location.marks.iter().any(near) {
                        notes.push(format!("clean: nothing lies at {cell:?}"));
                    }
                    let first = location.marks.iter().position(|m| (m.x, m.y) == cell).or_else(|| location.marks.iter().position(near));
                    if let Some(at) = first {
                        location.marks.remove(at);
                    }
                }
                Effect::Travel { to, name, who, description, hours } => {
                    travel_look = description.trim().to_string();
                    // A long road takes its hours, half of them for a party that rides.
                    let hours = hours.as_f64().unwrap_or(0.0).clamp(0.0, 24.0 * 30.0);
                    let riding = self.companions.iter().any(|c| c.mount);
                    passed += (hours * 60.0 / if riding { 2.0 } else { 1.0 }) as u32;
                    // Each four hours on the road, something may meet the party: more often
                    // the more dangerous the land it sets out from.
                    let danger = self.locations.get(&here).map_or(1, |l| l.danger.min(5)) as u32;
                    let mut rng = Rng::from_clock();
                    if (0..(hours / 4.0).ceil() as u32).any(|_| rng.die(100) <= 10 + 5 * danger) {
                        self.road_trouble = true;
                    }
                    let to = slug(to);
                    if !to.is_empty() && to != here {
                        let heroes: Vec<usize> = if who.is_empty() { present.clone() } else { who.iter().flat_map(|w| heroes_named(&slug(w))).collect() };
                        travel = Some((to, name.trim().to_string(), heroes));
                    }
                }
                Effect::Mark { id, x, y, kind, color } => {
                    let id = resolve(id);
                    let under = location.props.iter().find(|p| p.id == id).map(|p| (p.x, p.y)).or_else(|| location.creatures.iter().find(|c| c.id == id).map(|c| (c.x, c.y)));
                    let (cx, cy) = match under {
                        Some(cell) => cell,
                        None if *x >= 0 && *y >= 0 => clamp_cell(*x, *y),
                        None => party_cell,
                    };
                    location.marks.retain(|m| (m.x, m.y) != (cx, cy));
                    location.marks.push(crate::model::Mark { x: cx, y: cy, kind: kind.trim().to_lowercase(), color: color.trim().to_string() });
                    // A place keeps its newest marks; the oldest wear away.
                    let extra = location.marks.len().saturating_sub(40);
                    location.marks.drain(..extra);
                }
                Effect::Animate { id, motion, audience } => {
                    let Some(feel) = watchers(audience) else { continue };
                    let id = if id.trim().is_empty() { "party".to_string() } else { resolve(id) };
                    // Someone who is not here cannot move: the cue is dropped.
                    let known = matches!(id.as_str(), "party" | "hero" | "heroes" | "player" | "players" | "everyone" | "all") || !heroes_named(&id).is_empty() || location.creatures.iter().any(|c| c.id == id) || location.props.iter().any(|p| p.id == id);
                    if !known {
                        continue;
                    }
                    self.cue_seq += 1;
                    self.cues.push(crate::model::Cue { seq: self.cue_seq, place: here.clone(), id, motion: motion.trim().to_lowercase(), who: feel });
                    let extra = self.cues.len().saturating_sub(16);
                    self.cues.drain(..extra);
                }
                Effect::Quest { goal, advance, done } => {
                    let quest = &mut self.quest;
                    if *advance && quest.act + 1 < quest.acts.len().max(1) {
                        quest.act += 1;
                    }
                    if !goal.trim().is_empty() {
                        quest.goal = goal.trim().to_string();
                    }
                    match done.trim().to_lowercase().as_str() {
                        "won" | "win" | "success" => quest.done = Some(true),
                        "lost" | "lose" | "failed" | "failure" => quest.done = Some(false),
                        _ => {}
                    }
                }
                Effect::QuestNew { quest } => {
                    // A quest still being played is not thrown away for another.
                    if !self.quest.is_set() || self.quest.done.is_some() {
                        let finished = self.quest.chapters_done + u32::from(self.quest.done.is_some());
                        let tasks = std::mem::take(&mut self.quest.tasks);
                        self.quest = crate::model::Quest { chapters_done: finished, tasks, ..quest.quest() };
                    } else {
                        notes.push("quest_new: the main quest is still being played".to_string());
                    }
                }
                Effect::Task { name, step, done } => {
                    let name = name.trim();
                    if !name.is_empty() {
                        match self.quest.tasks.iter_mut().find(|t| t.name.eq_ignore_ascii_case(name)) {
                            Some(task) => {
                                if !step.trim().is_empty() {
                                    task.step = step.trim().to_string();
                                }
                                task.done |= *done;
                            }
                            None => {
                                self.quest.tasks.push(crate::model::Task { name: name.to_string(), step: step.trim().to_string(), done: *done });
                                let extra = self.quest.tasks.len().saturating_sub(12);
                                self.quest.tasks.drain(..extra);
                            }
                        }
                    }
                }
                Effect::Shake { seconds, audience } => {
                    // Shown like a movement: once, to those in the place who feel it.
                    let seconds = seconds.as_f64().filter(|s| *s > 0.0).map_or(1.2, |s| s.clamp(0.3, 6.0)) as f32;
                    let Some(feel) = watchers(audience) else { continue };
                    self.cue_seq += 1;
                    self.cues.push(crate::model::Cue { seq: self.cue_seq, place: here.clone(), id: "screen".to_string(), motion: format!("quake {seconds}"), who: feel });
                }
                Effect::Weather { weather } => location.weather = weather.trim().to_lowercase(),
                Effect::Music { mood } => location.mood = mood.trim().to_lowercase(),
                Effect::Edit { id, name, size, ac, hp, speed, xp, monster, blocking, sprite, prices } => {
                    let id = resolve(id);
                    if let Some(c) = location.creatures.iter_mut().find(|c| c.id == id) {
                        if let Some(name) = name.as_ref().filter(|n| !n.trim().is_empty()) {
                            c.name = name.trim().to_string();
                        }
                        if let Some(size) = size {
                            c.size = (*size).clamp(1, 3) as u8;
                        }
                        if let Some(sprite) = sprite.as_ref().filter(|s| !s.trim().is_empty()) {
                            c.sprite = slug(sprite);
                        }
                        if let Some(prices) = prices {
                            c.markup = (*prices).clamp(-90, 500) as i16;
                        }
                        if let Some(monster) = monster {
                            c.monster = Some(monster.trim().to_lowercase().replace([' ', '_'], "-")).filter(|m| !m.is_empty());
                        }
                        // Numbers of its own, starting from what it had.
                        if ac.is_some() || hp.is_some() || speed.is_some() || xp.is_some() {
                            let mut stats = c.stats.clone().unwrap_or_else(|| crate::party::Stats { ac: 12, hp: 10, speed: 30, attacks: Vec::new(), xp: 25 });
                            if let Some(ac) = ac {
                                stats.ac = (*ac).clamp(1, 40) as i32;
                            }
                            if let Some(hp) = hp {
                                stats.hp = (*hp).clamp(1, 9999) as i32;
                            }
                            if let Some(speed) = speed {
                                stats.speed = (*speed).clamp(0, 200) as u32;
                            }
                            if let Some(xp) = xp {
                                stats.xp = (*xp).clamp(0, 1_000_000) as u32;
                            }
                            c.stats = Some(stats);
                            c.monster = None;
                        }
                    } else if let Some(p) = location.props.iter_mut().find(|p| p.id == id) {
                        if let Some(name) = name.as_ref().filter(|n| !n.trim().is_empty()) {
                            p.name = name.trim().to_string();
                        }
                        if let Some(size) = size {
                            p.size = (*size).clamp(1, 3) as u8;
                        }
                        if let Some(blocking) = blocking {
                            p.blocking = *blocking;
                        }
                        if let Some(sprite) = sprite.as_ref().filter(|s| !s.trim().is_empty()) {
                            p.sprite = slug(sprite);
                        }
                    } else {
                        notes.push(format!("edit: nothing called '{id}' is here"));
                    }
                }
                Effect::Action { id, label, outcome, effects: inner, needs, remove, spends } => {
                    let id = resolve(id);
                    let actions = match location.props.iter_mut().find(|p| p.id == id) {
                        Some(p) => Some(&mut p.actions),
                        None => location.creatures.iter_mut().find(|c| c.id == id).map(|c| &mut c.actions),
                    };
                    match actions {
                        Some(actions) => {
                            actions.retain(|a| a.label.trim() != label.trim());
                            if !remove {
                                let draft = ActionDraft { label: label.clone(), outcome: outcome.clone(), needs: needs.clone(), spends: *spends, ..ActionDraft::default() };
                                let mut made = read_actions(&[draft], &mut notes);
                                if let Some(action) = made.first_mut() {
                                    action.effects = inner.clone();
                                }
                                actions.extend(made);
                            }
                        }
                        None => notes.push(format!("action: nothing called '{id}' is here")),
                    }
                }
                Effect::Drop { x, y, name, description, traits } => {
                    let Some(item) = (ThingDraft { name: name.clone(), description: description.clone(), traits: traits.clone() }).item() else { continue };
                    let (cx, cy) = match (x, y) {
                        (Some(x), Some(y)) => clamp_cell(*x, *y),
                        _ => party_cell,
                    };
                    location.items.push(crate::model::Lying { x: cx, y: cy, item });
                }
                Effect::Stash { id, name, description, traits } => {
                    let id = resolve(id);
                    let Some(item) = (ThingDraft { name: name.clone(), description: description.clone(), traits: traits.clone() }).item() else { continue };
                    if let Some(p) = location.props.iter_mut().find(|p| p.id == id) {
                        p.chest.get_or_insert_with(Default::default).items.push(item);
                    } else if let Some(c) = location.creatures.iter_mut().find(|c| c.id == id) {
                        c.stock.push(item.clone());
                        c.wares.push(item);
                    } else {
                        notes.push(format!("stash: nothing called '{id}' is here"));
                    }
                }
                Effect::Say { id, text, audience } => {
                    let who = if id.trim().is_empty() { "party".to_string() } else { resolve(id) };
                    let Some(hear) = watchers(audience) else { continue };
                    if !text.trim().is_empty() {
                        self.bubbles.push((who, text.trim().to_string(), hear));
                    }
                }
                Effect::Lines { id, lines, every, order } => {
                    let id = resolve(id);
                    match location.creatures.iter_mut().find(|c| c.id == id) {
                        Some(creature) => {
                            creature.lines = lines.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
                            creature.every = (*every).clamp(3, 3600);
                            creature.random_lines = order.trim() == "random";
                            creature.said = 0;
                        }
                        None => notes.push(format!("lines: no creature called '{id}' is here")),
                    }
                }
                Effect::Kill { .. } | Effect::Check { .. } | Effect::Damage { .. } | Effect::Heal { .. } | Effect::Xp { .. } | Effect::Fight { .. } | Effect::Deed { .. } | Effect::Revive { .. } | Effect::Seize { .. } | Effect::Status { .. } | Effect::Exhaustion { .. } | Effect::Hero { .. } | Effect::Item { .. } | Effect::Hide { .. } | Effect::Rest { .. } | Effect::Peace | Effect::TileAction { .. } => {}
                Effect::Wait { .. } | Effect::Set { .. } | Effect::Add { .. } | Effect::If { .. } | Effect::Random { .. } | Effect::Repeat { .. } | Effect::Script { .. } | Effect::Define { .. } => {}
            }
        }
        // A container set down in this answer takes what was kept for it.
        if !self.seized.is_empty() {
            self.deliver_seized();
        }
        if let Some(location) = self.locations.get(&here) {
            for (heroes, wanted) in hero_moves {
                let free = |(cx, cy): (usize, usize)| !location.blocked(cx as i32, cy as i32, &self.tiles) && location.exit_at(cx, cy).is_none();
                if let Some(cell) = nearest(wanted, free) {
                    moved.extend(heroes.into_iter().map(|h| (h, cell)));
                }
            }
        }
        self.moves.extend(moved);
        for change in living {
            match change {
                Living::Faction(id, name, description, standing) => self.set_faction(&id, &name, &description, standing),
                Living::Standing(id, by) => {
                    if !self.change_standing(&id, by) {
                        notes.push(format!("standing: there is no faction '{id}'"));
                    }
                }
                Living::Thread(text) => {
                    if !text.is_empty() && self.threads.len() < 12 && !self.threads.iter().any(|t| t.text.eq_ignore_ascii_case(&text)) {
                        self.threads.push(crate::living::Thread { text, since: self.turns });
                    }
                }
                Living::ThreadDone(text) => {
                    // The one named, or the oldest: the one the master was told to bring back.
                    let at = self.threads.iter().position(|t| !text.is_empty() && t.text.to_lowercase().contains(&text)).unwrap_or(0);
                    if at < self.threads.len() {
                        self.threads.remove(at);
                    }
                }
                Living::Threat(name, what, rumour, hours) => {
                    if !name.is_empty() {
                        let due = self.clock.saturating_add((hours * 60.0) as u32);
                        let room = self.threats.len() < 6;
                        match self.threats.iter_mut().find(|t| t.name.eq_ignore_ascii_case(&name)) {
                            Some(threat) => {
                                threat.due = due;
                                if !what.is_empty() {
                                    threat.what = what;
                                }
                                if !rumour.is_empty() {
                                    threat.rumour = rumour;
                                }
                            }
                            None if room => self.threats.push(crate::living::Threat { name, what, rumour, due, told: false }),
                            None => {}
                        }
                    }
                }
                Living::ThreatEnd(name) => self.threats.retain(|t| !t.name.to_lowercase().contains(&name)),
            }
        }
        let owner = self.owners.get(acting).cloned().unwrap_or_default();
        for (id, mount, wage) in joining {
            match self.join(&id, &owner) {
                Ok(()) => {
                    if let Some(c) = self.companions.last_mut() {
                        c.mount = mount;
                        c.wage = wage;
                    }
                }
                Err(why) => notes.push(format!("join: {why}")),
            }
        }
        for id in leaving {
            if !self.dismiss(&id) {
                notes.push(format!("dismiss: nobody called '{id}' travels with the party"));
            }
        }
        if passed > 0 {
            self.pass(passed);
        }
        if let Some(light) = until {
            self.pass_until(&light);
        }
        for (hero, amount) in gold {
            if let Some(bag) = self.story.bags.get_mut(hero) {
                bag.gold = (bag.gold as i64 + amount).clamp(0, u32::MAX as i64) as u32;
            }
        }
        if let Some((to, name, heroes)) = travel {
            // A place nobody has heard of yet is named now and drawn when the party arrives.
            if !self.locations.contains_key(&to) && !self.stubs.contains_key(&to) {
                let name = if name.is_empty() { to.replace('_', " ") } else { name };
                self.stubs.insert(to.clone(), crate::model::Stub { name, description: travel_look });
            }
            self.travel = Some((to, heroes));
        }
        // Whatever changed, the party must not end up inside something.
        let (px, py) = self.player.cell();
        if let Some(location) = self.locations.get(&here)
            && location.blocked(px, py, &self.tiles)
        {
            let start = clamp_cell(px as i64, py as i64);
            let free = |(cx, cy): (usize, usize)| !location.blocked(cx as i32, cy as i32, &self.tiles);
            if let Some((cx, cy)) = nearest(start, free) {
                self.player = Player::in_cell(cx, cy);
            }
        }
        notes
    }

    /// Carries out the `index`-th prepared action of a thing: the outcome is recorded, the
    /// effects applied, and the action is used up. Returns the outcome to show.
    pub fn perform(&mut self, thing: &str, index: usize) -> Option<String> {
        if let Some(cell) = tile_cell(thing) {
            return self.perform_on_ground(cell, index);
        }
        let here = self.current.clone();
        let location = self.locations.get_mut(&here)?;
        let actions = match location.props.iter_mut().find(|p| p.id == thing) {
            Some(p) => &mut p.actions,
            None => &mut location.creatures.iter_mut().find(|c| c.id == thing)?.actions,
        };
        if index >= actions.len() {
            return None;
        }
        // A lock wants its key: without it nothing happens, and the action stays to be tried again.
        if let Some(needed) = actions[index].needs.clone() {
            let wanted = needed.to_lowercase();
            let carried = |name: &str| name.to_lowercase() == wanted || name.to_lowercase().contains(&wanted) || wanted.contains(&name.to_lowercase());
            let holder = self.story.bags.iter().position(|b| b.inventory.iter().any(|i| carried(&i.name)));
            match holder {
                None => {
                    let russian = self.language.to_lowercase().starts_with("ru") || self.language.contains("усск");
                    return Some(if russian { format!("Для этого нужно: {needed}.") } else { format!("This needs: {needed}.") });
                }
                Some(bag) => {
                    let spends = self.locations.get(&here).and_then(|l| l.props.iter().find(|p| p.id == thing).map(|p| &p.actions).or_else(|| l.creatures.iter().find(|c| c.id == thing).map(|c| &c.actions))).and_then(|a| a.get(index)).is_some_and(|a| a.spends);
                    if spends {
                        let name = self.story.bags[bag].inventory.iter().find(|i| carried(&i.name)).map(|i| i.name.clone()).unwrap_or_default();
                        self.story.bags[bag].take(&name);
                    }
                }
            }
        }
        let location = self.locations.get_mut(&here)?;
        let actions = match location.props.iter_mut().find(|p| p.id == thing) {
            Some(p) => &mut p.actions,
            None => &mut location.creatures.iter_mut().find(|c| c.id == thing)?.actions,
        };
        let action = actions.remove(index);
        self.story.say(Speaker::Player, &action.label);
        self.story.say(Speaker::Master, &action.outcome);
        self.apply(&action.effects, Some(thing));
        Some(action.outcome)
    }

    /// The prop or creature nearest the party within `reach` pixels: what an "interact"
    /// press refers to.
    pub fn thing_near(&self, reach: f32) -> Option<&str> {
        let here = self.here();
        let distance = |x: usize, y: usize| {
            let centre = Player::in_cell(x, y);
            (centre.x - self.player.x).hypot(centre.y - self.player.y)
        };
        let props = here.props.iter().map(|p| (p.id.as_str(), distance(p.x, p.y)));
        let creatures = here.creatures.iter().map(|c| (c.id.as_str(), distance(c.x, c.y)));
        props.chain(creatures).filter(|(_, d)| *d <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{WorldDraft, build_world};
    use crate::fake;
    use serde_json::json;

    fn world() -> World {
        let draft: WorldDraft = serde_json::from_str(&fake::world("story")).unwrap();
        build_world(&draft, "story", "English").unwrap().0
    }

    #[test]
    fn a_mark_lies_where_the_party_stands_or_where_it_is_put_and_replaces_one_there() {
        let mut w = world();
        let at = w.player.cell();
        w.apply(&effects(json!([{ "op": "mark", "kind": "Dung" }])), None);
        w.apply(&effects(json!([{ "op": "mark", "x": "3", "y": 4, "kind": "blood", "color": "#880000" }])), None);
        w.apply(&effects(json!([{ "op": "mark", "x": 3, "y": 4, "kind": "ash" }])), None);
        let marks = &w.here().marks;
        assert_eq!(marks.len(), 2);
        assert_eq!((marks[0].x as i32, marks[0].y as i32, marks[0].kind.as_str()), (at.0, at.1, "dung"));
        assert_eq!((marks[1].x, marks[1].y, marks[1].kind.as_str()), (3, 4, "ash"));
    }

    #[test]
    fn what_was_seen_of_a_place_is_remembered() {
        let mut w = world();
        let place = w.locations.get_mut(&w.current.clone()).unwrap();
        assert!(!place.was_seen(5, 5));
        assert!(place.reveal(5.5, 5.5, 2.0));
        assert!(place.was_seen(5, 5) && place.was_seen(6, 6) && !place.was_seen(8, 5));
        assert!(!place.reveal(5.5, 5.5, 2.0), "nothing new the second time");
    }

    #[test]
    fn the_story_moves_and_sends_only_the_heroes_it_names_or_those_here() {
        let mut w = world();
        let fighter = rules::srd().class("fighter").unwrap();
        let skills: Vec<String> = fighter.skill_options.iter().take(fighter.skill_picks).cloned().collect();
        for name in ["Ann", "Bob"] {
            w.party.push(rules::Character::create(name, "", "human", "fighter", [15, 14, 13, 12, 10, 8], &skills, &[]).unwrap());
        }
        w.owners = vec!["ann".into(), "bob".into()];
        w.apply(&effects(json!([{ "op": "move", "id": "Bob", "x": 3, "y": 3 }])), None);
        assert_eq!(w.moves.len(), 1);
        assert_eq!(w.moves[0].0, 1);
        w.moves.clear();
        w.apply(&effects(json!([{ "op": "move", "id": "party", "x": 4, "y": 4 }])), None);
        assert_eq!(w.moves.iter().map(|m| m.0).collect::<Vec<_>>(), [0, 1]);
        // At a shared table the master answers what Ann did: "the party" is Ann, and Bob
        // stays where his player left him. Said of everyone, it is still everyone.
        w.moves.clear();
        w.actors = vec![0];
        w.apply(&effects(json!([{ "op": "move", "id": "party", "x": 5, "y": 5 }, { "op": "move", "id": "", "x": 5, "y": 6 }])), None);
        assert!(w.moves.iter().all(|m| m.0 == 0), "{:?}", w.moves);
        w.moves.clear();
        w.apply(&effects(json!([{ "op": "move", "id": "everyone", "x": 6, "y": 6 }])), None);
        assert_eq!(w.moves.iter().map(|m| m.0).collect::<Vec<_>>(), [0, 1]);
        w.actors.clear();
        w.moves.clear();
        w.apply(&effects(json!([{ "op": "travel", "to": "far_hills", "name": "Far Hills", "who": ["Ann"] }])), None);
        assert_eq!(w.travel, Some(("far_hills".to_string(), vec![0])));
        assert!(w.stubs.contains_key("far_hills"));
    }

    #[test]
    fn a_stretch_of_ground_changes_at_once_and_a_new_place_keeps_its_look() {
        let mut w = world();
        let notes = w.apply(&effects(json!([{ "op": "tile", "x": 3, "y": 5, "to": [7, 5], "tile": "wood_floor" }])), None);
        assert!(notes.is_empty(), "{notes:?}");
        assert!((3..=7).all(|x| w.here().tile_id(x, 5) == Some("wood_floor")));
        w.apply(&effects(json!([{ "op": "travel", "to": "open_space", "name": "Open Space", "description": "Stars and a frozen world below." }])), None);
        assert_eq!(w.stubs["open_space"].description, "Stars and a frozen world below.");
    }

    #[test]
    fn a_lock_wants_its_key_and_a_plate_goes_off_underfoot() {
        let mut w = world();
        w.party.push(rules::Character::create("Ann", "", "human", "fighter", [15, 14, 13, 12, 10, 8], &["acrobatics".to_string(), "athletics".to_string()], &[]).unwrap());
        let gate: Vec<Action> = read_actions(&[serde_json::from_value(json!({ "label": "Unlock the gate", "outcome": "The gate swings open.", "needs": "Iron key", "spends": true, "effects": [{ "op": "tile", "x": 4, "y": 4, "tile": "door" }] })).unwrap()], &mut Vec::new());
        w.here_mut().props[0].actions = gate;
        let thing = w.here().props[0].id.clone();
        // Without the key nothing happens and the lock can be tried again.
        assert!(w.perform(&thing, 0).unwrap().contains("Iron key"));
        assert_eq!(w.here().props[0].actions.len(), 1);
        w.apply(&effects(json!([{ "op": "give", "name": "Iron key" }])), None);
        assert_eq!(w.perform(&thing, 0).unwrap(), "The gate swings open.");
        assert_eq!(w.here().tile_id(4, 4), Some("door"));
        assert!(w.story.bags[0].inventory.iter().all(|i| i.name != "Iron key"), "the key is spent");
        // A plate: stepping on its cell does what it was made to do.
        let (px, py) = w.player.cell();
        w.apply(&effects(json!([{ "op": "secret", "x": px, "y": py, "dc": 30, "kind": "plate", "note": "A slab sinks underfoot.", "effects": [{ "op": "tile", "x": 6, "y": 6, "tile": "door" }] }])), None);
        assert!(w.notice().contains(&"A slab sinks underfoot.".to_string()));
        assert_eq!(w.here().tile_id(6, 6), Some("door"));
    }

    #[test]
    fn movements_are_numbered_so_that_each_is_shown_once() {
        let mut w = world();
        w.apply(&effects(json!([{ "op": "animate", "id": "cat", "motion": "Jump" }, { "op": "animate", "motion": "crouch" }])), None);
        let seen: Vec<_> = w.cues.iter().map(|c| (c.seq, c.id.as_str(), c.motion.as_str())).collect();
        assert_eq!(seen, [(1, "cat", "jump"), (2, "party", "crouch")]);
        assert!(w.cues.iter().all(|c| c.place == w.current));
    }

    fn effects(value: Value) -> Vec<Effect> {
        let mut notes = Vec::new();
        let read = read_effects(value.as_array().unwrap(), &mut notes);
        assert!(notes.is_empty(), "{notes:?}");
        read
    }

    #[test]
    fn a_malformed_effect_is_dropped_and_the_rest_are_kept() {
        let mut notes = Vec::new();
        let read = read_effects(json!([{ "op": "fact", "text": "a" }, { "op": "explode" }, { "text": "no op" }, { "op": "give", "name": "Key" }]).as_array().unwrap(), &mut notes);
        assert_eq!(read, [Effect::Fact { text: "a".into() }, Effect::Give { name: "Key".into(), description: String::new(), to: String::new(), traits: ItemTraits::default() }]);
        assert_eq!(notes.len(), 2);
    }

    #[test]
    fn a_prepared_action_tells_its_outcome_changes_the_world_and_is_used_up() {
        let mut w = world();
        let before = w.here().creatures.len();
        assert_eq!(w.here().creatures[0].actions.len(), 2);
        let outcome = w.perform("cat", 1).unwrap();
        assert!(outcome.contains("slips away"));
        assert_eq!(w.here().creatures.len(), before - 1);
        assert_eq!(w.story.bags[0].inventory, [Item { name: "Cat hair".into(), description: "A tuft of grey fur.".into(), count: 1, gear: None, at: Some((0, 0)), ..Default::default() }]);
        assert_eq!(w.story.log.len(), 2);
        assert_eq!(w.story.log[0].speaker, Speaker::Player);
        // The cat is gone, and so are its actions.
        assert_eq!(w.perform("cat", 0), None);
    }

    #[test]
    fn an_action_that_does_not_exist_changes_nothing() {
        let mut w = world();
        let before = w.clone();
        assert_eq!(w.perform("fire", 9), None);
        assert_eq!(w.perform("nobody", 0), None);
        assert_eq!(w, before);
    }

    #[test]
    fn items_stack_and_are_taken_one_at_a_time() {
        let mut w = world();
        let notes = w.apply(&effects(json!([{ "op": "give", "name": "Arrow" }, { "op": "give", "name": "arrow" }, { "op": "take", "name": "ARROW" }, { "op": "take", "name": "Sword" }])), None);
        assert_eq!(w.story.bags[0].inventory[0].count, 1);
        assert_eq!(notes, ["take: the party has no 'Sword'"]);
        w.apply(&effects(json!([{ "op": "take", "name": "Arrow" }])), None);
        assert!(w.story.bags[0].inventory.is_empty());
    }

    #[test]
    fn effects_on_things_that_are_not_here_are_noted_and_skipped() {
        let mut w = world();
        let notes = w.apply(&effects(json!([{ "op": "remove", "id": "ghost" }, { "op": "attitude", "id": "ghost", "attitude": "hostile" }, { "op": "fact", "text": "The fire never dies." }])), None);
        assert_eq!(notes.len(), 2);
        assert_eq!(w.story.facts, ["The fire never dies."]);
    }

    #[test]
    fn a_spawned_creature_stands_on_free_ground_and_an_undrawn_sprite_gets_the_marker() {
        let mut w = world();
        let fire = w.here().props[0].clone();
        let notes = w.apply(&effects(json!([{ "op": "spawn", "kind": "creature", "id": "cat", "name": "Second cat", "x": fire.x, "y": fire.y, "sprite": "dragon" }])), None);
        let newcomer = w.here().creatures.iter().find(|c| c.id == "cat_2").expect("a second cat with its own id");
        assert_ne!((newcomer.x, newcomer.y), (fire.x, fire.y));
        assert_eq!(newcomer.sprite, MARKER_SPRITE);
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn a_tile_can_be_changed_to_one_the_place_did_not_use_before() {
        let mut w = world();
        assert!(!w.here().legend.values().any(|t| t == "stone_floor"));
        let notes = w.apply(&effects(json!([{ "op": "tile", "x": 3, "y": 3, "tile": "stone_floor" }, { "op": "tile", "x": 4, "y": 3, "tile": "lava" }])), None);
        assert_eq!(w.here().tile_id(3, 3), Some("stone_floor"));
        assert_eq!(notes, ["tile: there is no tile 'lava'"]);
        assert!(w.here().map.iter().all(|r| r.len() == MAP_W));
    }

    #[test]
    fn walling_the_party_in_moves_it_to_free_ground() {
        let mut w = world();
        let (x, y) = w.player.cell();
        w.apply(&effects(json!([{ "op": "tile", "x": x, "y": y, "tile": "stone_wall" }])), None);
        let (nx, ny) = w.player.cell();
        assert_ne!((nx, ny), (x, y));
        assert!(!w.here().blocked(nx, ny, &w.tiles));
    }

    #[test]
    fn a_new_exit_brings_a_place_to_go_to() {
        let mut w = world();
        let notes = w.apply(&effects(json!([{ "op": "exit", "x": 5, "y": 5, "to": "Hidden Cellar", "label": "A trapdoor" }, { "op": "exit", "x": 5, "y": 5, "to": "elsewhere" }])), None);
        assert_eq!(w.here().exit_at(5, 5).map(|e| e.to.as_str()), Some("hidden_cellar"));
        assert_eq!(w.stubs["hidden_cellar"].name, "A trapdoor");
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn a_way_out_can_close_behind_the_party() {
        let mut w = world();
        w.apply(&effects(json!([{ "op": "exit", "x": 5, "y": 5, "to": "cellar" }])), None);
        let notes = w.apply(&effects(json!([{ "op": "exit", "x": 5, "y": 5, "remove": true }, { "op": "exit", "x": 6, "y": 6, "remove": true }])), None);
        assert!(w.here().exit_at(5, 5).is_none());
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn the_place_itself_can_be_renamed_and_described_anew() {
        let mut w = world();
        w.apply(&effects(json!([{ "op": "describe", "id": "here", "name": "The Burnt Hall", "description": "Ash on every stone." }])), None);
        assert_eq!(w.here().name, "The Burnt Hall");
        assert_eq!(w.here().description, "Ash on every stone.");
    }

    #[test]
    fn the_nearest_thing_within_reach_is_the_one_interacted_with() {
        let mut w = world();
        let cat = w.here().creatures[0].clone();
        w.player = Player::in_cell(cat.x, cat.y + 1);
        assert_eq!(w.thing_near(24.0), Some("cat"));
        w.player = Player::in_cell(1, 1);
        assert_eq!(w.thing_near(24.0), None);
    }

    #[test]
    fn the_story_is_written_up_when_it_nears_the_budget_and_keeps_the_latest_lines() {
        let mut story = Story::default();
        for n in 0..40 {
            story.say(if n % 2 == 0 { Speaker::Player } else { Speaker::Master }, &"word ".repeat(30));
        }
        assert!(!story.needs_chapter(100_000));
        assert!(story.needs_chapter(2_500));
        story.close_chapter("  They talked a great deal.  ", &["The gate is locked.".into(), "the gate is locked.".into(), "".into()]);
        assert_eq!(story.chapters, ["They talked a great deal."]);
        assert_eq!(story.log.len(), KEPT_LINES);
        assert_eq!(story.facts, ["The gate is locked."]);
        // An empty chapter means the master failed to write one: nothing is thrown away.
        story.close_chapter("  ", &[]);
        assert_eq!((story.chapters.len(), story.log.len()), (1, KEPT_LINES));
    }

    #[test]
    fn a_short_story_is_never_written_up_however_small_the_budget() {
        let mut story = Story::default();
        for _ in 0..KEPT_LINES {
            story.say(Speaker::Master, &"long ".repeat(500));
        }
        assert!(!story.needs_chapter(10));
    }
}

impl World {
    /// The effects with their steering done: variables set, ways chosen, scripts put in, the
    /// rest after a wait put off. What is left only changes the world, and is applied now.
    fn unfold(&mut self, effects: &[Effect], me: Option<&str>, depth: usize, notes: &mut Vec<String>) -> Vec<Effect> {
        let mut now = Vec::new();
        // A script that runs itself would never end.
        if depth > 16 {
            notes.push("script: too deep, stopped".to_string());
            return now;
        }
        for (n, effect) in effects.iter().enumerate() {
            match effect {
                Effect::Wait { seconds, minutes, hours } => {
                    let after = (seconds + minutes + hours * 60).max(1) as u64;
                    let rest = effects[n + 1..].to_vec();
                    if !rest.is_empty() {
                        self.later.push(Later { due: self.played + after, place: self.current.clone(), me: me.map(str::to_string), effects: rest });
                    }
                    break;
                }
                // Everything after a check waits for its die, steering and all.
                Effect::Check { .. } => {
                    now.extend(effects[n..].iter().cloned());
                    break;
                }
                Effect::Set { var, value } => {
                    self.vars.insert(var.trim().to_string(), *value);
                }
                Effect::Add { var, value } => {
                    *self.vars.entry(var.trim().to_string()).or_insert(0) += value;
                }
                Effect::If { var, is, at_least, then, otherwise } => {
                    let value = self.vars.get(var.trim()).copied().unwrap_or(0);
                    let yes = match (is, at_least) {
                        (Some(is), _) => value == *is,
                        (None, Some(least)) => value >= *least,
                        (None, None) => value != 0,
                    };
                    now.extend(self.unfold(if yes { then } else { otherwise }, me, depth + 1, notes));
                }
                Effect::Random { choices } => {
                    if !choices.is_empty() {
                        let pick = (self.played as usize + self.clock as usize * 7 + now.len() * 13 + rand_salt()) % choices.len();
                        now.extend(self.unfold(&choices[pick].clone(), me, depth + 1, notes));
                    }
                }
                Effect::Repeat { times, effects: inner } => {
                    let times = (*times).clamp(0, 50) as usize;
                    let unrolled: Vec<Effect> = std::iter::repeat_n(inner.clone(), times).flatten().collect();
                    // A wait inside puts off the rest of the repeats too.
                    let mut rest = unrolled;
                    rest.extend(effects[n + 1..].iter().cloned());
                    now.extend(self.unfold(&rest, me, depth + 1, notes));
                    break;
                }
                Effect::Script { id } => match self.scripts.get(id.trim()).map(|s| s.effects.clone()) {
                    Some(inner) => now.extend(self.unfold(&inner, me, depth + 1, notes)),
                    None => notes.push(format!("script: there is no script '{id}'")),
                },
                Effect::Define { id, on, place, of, var, at, effects: inner } => {
                    // A script written with nothing to do is struck out.
                    if inner.is_empty() {
                        self.scripts.remove(id.trim());
                        continue;
                    }
                    let script = Script { on: on.trim().to_lowercase(), place: place.clone(), of: of.clone(), var: var.clone(), at: *at, effects: inner.clone(), fired: false };
                    self.scripts.insert(id.trim().to_string(), script);
                }
                other => now.push(other.clone()),
            }
        }
        now
    }

    /// One second of play went by: what was put off and has come due happens, in its own
    /// place, and scripts set off by the hour or a variable go. Returns what the game should
    /// know, as notes.
    pub fn tick_second(&mut self) -> Vec<String> {
        self.played += 1;
        let mut notes = Vec::new();
        for (on, what) in std::mem::take(&mut self.happened) {
            notes.extend(self.trigger(&on, &what));
        }
        let due: Vec<Later> = {
            let (due, keep): (Vec<Later>, Vec<Later>) = std::mem::take(&mut self.later).into_iter().partition(|l| l.due <= self.played);
            self.later = keep;
            due
        };
        for later in due {
            notes.extend(self.apply_in(&later.place, &later.effects, later.me.as_deref()));
        }
        // Scripts set off by the clock or by a variable, once each time they come due.
        let hour = (self.clock / 60 % 24) as i64;
        let ready: Vec<(String, bool)> = self
            .scripts
            .iter()
            .filter_map(|(id, s)| match s.on.as_str() {
                "hour" => Some((id.clone(), hour == s.at)),
                "var" => Some((id.clone(), self.vars.get(s.var.trim()).copied().unwrap_or(0) >= s.at)),
                _ => None,
            })
            .collect();
        for (id, now) in ready {
            let Some(script) = self.scripts.get_mut(&id) else { continue };
            if now && !script.fired {
                script.fired = true;
                let effects = script.effects.clone();
                notes.extend(self.apply(&effects, None));
            } else if !now {
                script.fired = false;
            }
        }
        // Lines said by themselves, each in its turn.
        let played = self.played;
        let here = self.current.clone();
        if let Some(place) = self.locations.get_mut(&here) {
            for creature in place.creatures.iter_mut().filter(|c| !c.lines.is_empty()) {
                let every = creature.every.max(3) as u64;
                if played.is_multiple_of(every) {
                    let n = if creature.random_lines { (played as usize / every as usize * 7 + creature.id.len()) % creature.lines.len() } else { creature.said % creature.lines.len() };
                    creature.said = n + 1;
                    self.bubbles.push((creature.id.clone(), creature.lines[n].clone(), Vec::new()));
                }
            }
        }
        notes
    }

    /// Effects as they happen in a place, which may not be the one being looked at.
    pub fn apply_in(&mut self, place: &str, effects: &[Effect], me: Option<&str>) -> Vec<String> {
        if place == self.current || !self.locations.contains_key(place) {
            return self.apply(effects, me);
        }
        let home = std::mem::replace(&mut self.current, place.to_string());
        let notes = self.apply(effects, me);
        self.current = home;
        notes
    }

    /// The scripts that go off when something happens: someone walks into a place, or a
    /// creature dies.
    pub fn trigger(&mut self, on: &str, what: &str) -> Vec<String> {
        let effects: Vec<Effect> = self
            .scripts
            .values()
            .filter(|s| s.on == on && (if on == "enter" { s.place == what } else { slug(&s.of) == slug(what) || slug(what).starts_with(&format!("{}_", slug(&s.of))) }))
            .flat_map(|s| s.effects.clone())
            .collect();
        if effects.is_empty() { Vec::new() } else { self.apply(&effects, None) }
    }
}

/// A little salt for a choice at random, from the time of day.
fn rand_salt() -> usize {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize / 1000)
}

/// The cell a "thing" names when it is a cell of the ground: "tile@x,y".
pub fn tile_cell(thing: &str) -> Option<(usize, usize)> {
    let (x, y) = thing.strip_prefix("tile@")?.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// "self" for a cell's x and y, anywhere in the effects, becomes that cell.
fn at_cell(value: &Value, cell: (usize, usize)) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| {
                    let v = match (k.as_str(), v) {
                        ("x", Value::String(s)) if s.trim() == "self" => Value::from(cell.0),
                        ("y", Value::String(s)) if s.trim() == "self" => Value::from(cell.1),
                        ("to", Value::Array(pair)) if pair.iter().all(|p| p.as_str() == Some("self")) => serde_json::json!([cell.0, cell.1]),
                        _ => at_cell(v, cell),
                    };
                    (k.clone(), v)
                })
                .collect(),
        ),
        Value::Array(list) => Value::Array(list.iter().map(|v| at_cell(v, cell)).collect()),
        other => other.clone(),
    }
}

impl World {
    /// The cell of ground with something to do with it nearest the party: the one it faces
    /// first, then those around it.
    pub fn tile_near(&self) -> Option<(usize, usize)> {
        let here = self.here();
        let (px, py) = self.player.cell();
        let (fx, fy) = self.facing;
        let around = [(fx, fy), (0, -1), (1, 0), (0, 1), (-1, 0), (0, 0)];
        around.iter().map(|(dx, dy)| (px + dx, py + dy)).filter(|(x, y)| *x >= 0 && *y >= 0).map(|(x, y)| (x as usize, y as usize)).find(|(x, y)| here.tile_id(*x, *y).and_then(|t| self.tiles.get(t)).is_some_and(|t| !t.actions.is_empty()))
    }

    /// What can be done with a cell of the ground, by its tile.
    pub fn ground_actions(&self, cell: (usize, usize)) -> Option<(&str, &[ActionDraft])> {
        let def = self.here().tile_id(cell.0, cell.1).and_then(|t| self.tiles.get(t))?;
        Some((def.name.as_str(), def.actions.as_slice()))
    }

    /// Does what was chosen with a cell of the ground. It can be done again with the next
    /// tree, the next stretch of water: the action stays with the tile.
    fn perform_on_ground(&mut self, cell: (usize, usize), index: usize) -> Option<String> {
        let action = self.ground_actions(cell)?.1.get(index)?.clone();
        if !action.needs.trim().is_empty() {
            let wanted = action.needs.trim().to_lowercase();
            let carried = self.story.bags.iter().any(|b| b.inventory.iter().any(|i| i.name.to_lowercase().contains(&wanted) || wanted.contains(&i.name.to_lowercase())));
            if !carried {
                let russian = self.language.to_lowercase().starts_with("ru") || self.language.contains("усск");
                return Some(if russian { format!("Для этого нужно: {}.", action.needs.trim()) } else { format!("This needs: {}.", action.needs.trim()) });
            }
        }
        let raw: Vec<Value> = action.effects.iter().map(|e| at_cell(e, cell)).collect();
        let mut notes = Vec::new();
        let effects = read_effects(&raw, &mut notes);
        self.story.say(Speaker::Player, &action.label);
        self.story.say(Speaker::Master, &action.outcome);
        self.apply(&effects, None);
        Some(action.outcome)
    }
}
