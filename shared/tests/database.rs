//! Checks that the records match the tables in `api/migrations`. Needs Node.js, which has SQLite
//! built in.

use std::collections::BTreeSet;
use std::fmt::Debug;
use std::io::Write;
use std::process::{Command, Stdio};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use shared::*;

#[derive(Default)]
struct Script(Vec<Value>);

impl Script {
    fn add(&mut self, sql: impl Into<String>, values: Vec<Value>) {
        self.0.push(json!({ "sql": sql.into(), "values": values }));
    }

    fn insert(&mut self, table: &str, record: &impl Serialize) {
        let record = serde_json::to_value(record).unwrap();
        let (names, values): (Vec<_>, Vec<_>) =
            record.as_object().unwrap().clone().into_iter().unzip();
        let marks = vec!["?"; names.len()].join(", ");
        let names = names.join(", ");
        self.add(
            format!("INSERT INTO {table} ({names}) VALUES ({marks})"),
            values,
        );
    }

    /// Runs everything on a new database. Each result is the rows or the error.
    fn run(self) -> Vec<Result<Vec<Value>, String>> {
        let mut node = Command::new("node")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/database.mjs"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("Node.js should be installed");
        let input = serde_json::to_vec(&self.0).unwrap();
        node.stdin.take().unwrap().write_all(&input).unwrap();
        let output = node.wait_with_output().unwrap();
        assert!(output.status.success(), "the migrations failed");
        let results: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
        results
            .into_iter()
            .map(|result| match result.get("error") {
                Some(error) => Err(error.as_str().unwrap().to_owned()),
                None => Ok(result["rows"].as_array().unwrap().clone()),
            })
            .collect()
    }
}

fn user(id: &str) -> User {
    User {
        id: id.into(),
        // Larger than a number in JavaScript can hold exactly.
        discord_id: format!("123456789012345678{}", u8::from(id == "author")),
        name: "Ansel".into(),
        created_at: 1_798_000_000,
    }
}

fn campaign(id: &str) -> Campaign {
    Campaign {
        id: id.into(),
        war_id: "war".into(),
        name: "The Ashen Reach".into(),
        template: Template::RelicCrusade,
        description: "About it".into(),
        created_at: 1_798_000_000,
    }
}

fn war() -> War {
    War {
        id: "war".into(),
        name: "The Long War".into(),
        created_at: 1_798_000_000,
    }
}

fn war_player(user_id: &str) -> WarPlayer {
    WarPlayer {
        war_id: "war".into(),
        user_id: user_id.into(),
        joined_at: 1_798_000_000,
    }
}

fn membership(user_id: &str) -> Membership {
    Membership {
        campaign_id: "campaign".into(),
        user_id: user_id.into(),
        joined_at: 1_798_000_000,
    }
}

fn faction() -> Faction {
    Faction {
        id: "faction".into(),
        war_id: "war".into(),
        name: "Lantern Guard".into(),
        colour: "#ffb040".into(),
        sign: Sign::Moon,
        icon: Some("icon".into()),
    }
}

fn entry() -> LoreEntry {
    LoreEntry {
        id: "entry".into(),
        campaign_id: "campaign".into(),
        author_id: "author".into(),
        kind: LoreKind::Relic,
        title: "The Cold Lamp".into(),
        body: "It burns without heat.".into(),
        visibility: Visibility::Private,
        shared_with_id: Some("friend".into()),
        links: vec![LoreLink {
            kind: LinkKind::Place,
            id: "DBBJ-009P-P00E.2".into(),
        }],
        chronicle_at: Some(1_798_000_000),
        holders: vec![Holding {
            kind: LinkKind::Team,
            id: "team".into(),
            since: 0,
        }],
        pictures: vec![Picture {
            id: "picture".into(),
            about: "The lamp on its shelf".into(),
            width: 1600,
            height: 1200,
        }],
        created_at: 1_798_000_000,
        updated_at: 1_798_000_001,
    }
}

fn picture() -> StoredPicture {
    StoredPicture {
        id: "picture".into(),
        campaign_id: "campaign".into(),
        added_by_id: "author".into(),
        added_at: 1_798_000_000,
        width: 1600,
        height: 1200,
        unused_since: Some(1_798_000_001),
    }
}

fn session() -> Session {
    Session {
        token_hash: "session".into(),
        user_id: "author".into(),
        created_at: 1_798_000_000,
        expires_at: 1_798_000_001,
    }
}

fn invite() -> Invite {
    Invite {
        id: "invite".into(),
        code_hash: "hash".into(),
        hint: "A1B2".into(),
        created_by_id: "author".into(),
        created_at: 1_798_000_000,
        expires_at: 1_798_000_002,
        used_by_id: Some("friend".into()),
        used_at: Some(1_798_000_001),
        campaign_id: Some("campaign".into()),
    }
}

fn guess() -> InviteGuess {
    InviteGuess {
        discord_id: "1234567890123456782".into(),
        guessed_at: 1_798_000_000,
    }
}

fn next_game() -> NextGame {
    NextGame {
        id: "game".into(),
        war_id: "war".into(),
        campaign_id: "campaign".into(),
        place: "DBBJ-009P-P00E.2".into(),
        player_a_id: "author".into(),
        team_a_id: "team".into(),
        player_b_id: "friend".into(),
        team_b_id: "rivals".into(),
        mission_id: Some("mission".into()),
    }
}

fn terrain() -> Terrain {
    Terrain {
        id: "ruin".into(),
        name: "Ruin".into(),
        content: TerrainContent {
            origin: "Something we built".into(),
            count: 2,
            shape: Shape::LShape { wall: 50 },
            size: Some(Size {
                width: 450,
                depth: 400,
                height: 300,
            }),
            is_measured: true,
        },
        revision: 1,
        created_at: 1_798_000_000,
        updated_at: 1_798_000_000,
    }
}

fn mission() -> Mission {
    Mission {
        id: "mission".into(),
        name: "The last lamp".into(),
        content: MissionContent {
            kind: Some(MissionKind::BossFight),
            layout: Layout {
                pieces: vec![Placed {
                    terrain_id: "ruin".into(),
                    x: 1500,
                    y: 1100,
                    turn: 45,
                }],
                ..Layout::default()
            },
            terms: Terms::default(),
        },
        revision: 1,
        created_at: 1_798_000_000,
        updated_at: 1_798_000_000,
    }
}

fn played() -> PlayedMission {
    let unused = Terrain {
        id: "unused".into(),
        ..terrain()
    };
    let played = PlayedMission::new(mission(), vec![unused, terrain()]);
    assert_eq!(played.terrain, [terrain()]);
    played
}

fn battle() -> Battle {
    Battle {
        id: "battle".into(),
        war_id: "war".into(),
        campaign_id: "campaign".into(),
        place: "DBBJ-009P-P00E.2".into(),
        player_a_id: "author".into(),
        team_a_id: "team".into(),
        player_b_id: "friend".into(),
        team_b_id: "rivals".into(),
        outcome: Outcome::SideB,
        story: "The lamps went out.".into(),
        fighters: vec![Fighter {
            operative_id: "operative".into(),
            kills: 2,
            fate: Fate::TakenOut,
            scar: "Lost an eye".into(),
        }],
        reported_by_id: "author".into(),
        reported_at: 1_798_000_000,
        confirmed_by_id: Some("friend".into()),
        confirmed_at: Some(1_798_000_001),
        mission_name: Some("The last lamp".into()),
    }
}

fn team() -> Team {
    Team {
        id: "team".into(),
        war_id: "war".into(),
        faction_id: "faction".into(),
        owner_id: "author".into(),
        name: "The Lamplighters".into(),
        kind: "Lamp keepers".into(),
        ktdash: Some("https://ktdash.app/rosters/abc".into()),
        story: "They keep the lamps.".into(),
        created_at: 1_798_000_000,
        sheet_id: Some("sheet".into()),
        ships: Ships::Living,
    }
}

fn operative() -> Operative {
    Operative {
        id: "operative".into(),
        war_id: "war".into(),
        team_id: "team".into(),
        name: "Vesna".into(),
        nickname: "Wick".into(),
        role: "Sniper".into(),
        story: "She never sleeps.".into(),
        created_at: 1_798_000_000,
        profile_id: Some("lamp".into()),
    }
}

fn content() -> SheetContent {
    SheetContent {
        operatives: vec![Profile {
            id: "lamp".into(),
            name: "Lamp keeper".into(),
            wounds: Some(9),
            ..Profile::default()
        }],
        rules: vec![],
    }
}

fn sheet() -> Sheet {
    Sheet {
        id: "sheet".into(),
        owner_id: "author".into(),
        name: "Lamp keepers".into(),
        content: content(),
        revision: 2,
        created_at: 1_798_000_000,
        updated_at: 1_798_000_001,
        removed_at: Some(1_798_000_002),
    }
}

fn sheet_version() -> SheetVersion {
    SheetVersion {
        sheet_id: "sheet".into(),
        revision: 1,
        name: "Lamps".into(),
        content: content(),
        updated_at: 1_798_000_000,
    }
}

fn change() -> Change {
    Change {
        number: 1,
        id: "change".into(),
        campaign_id: "campaign".into(),
        user_id: "author".into(),
        made_at: 1_798_000_000,
        kind: ChangeKind::LoreEntry,
        thing_id: "entry".into(),
        old: None,
        new: Some("{}".into()),
        undoes_id: None,
        together_id: Some("both".into()),
    }
}

/// One of everything, in an order that satisfies the foreign keys.
fn filled() -> Script {
    let mut script = Script::default();
    script.insert("users", &user("author"));
    script.insert("users", &user("friend"));
    script.insert("wars", &war());
    script.insert("war_players", &war_player("author"));
    script.insert("war_players", &war_player("friend"));
    script.insert("campaigns", &campaign("campaign"));
    script.insert("campaigns", &campaign("elsewhere"));
    script.insert("memberships", &membership("author"));
    script.insert("memberships", &membership("friend"));
    script.insert("factions", &faction());
    script.insert(
        "factions",
        &Faction {
            id: "rival".into(),
            ..faction()
        },
    );
    script.insert("sheets", &sheet());
    script.insert("sheet_versions", &sheet_version());
    script.insert("teams", &team());
    script.insert(
        "teams",
        &Team {
            id: "rivals".into(),
            faction_id: "rival".into(),
            owner_id: "friend".into(),
            ..team()
        },
    );
    // A kill team of the same player in another War.
    script.insert(
        "wars",
        &War {
            id: "other-war".into(),
            ..war()
        },
    );
    script.insert(
        "war_players",
        &WarPlayer {
            war_id: "other-war".into(),
            ..war_player("author")
        },
    );
    script.insert(
        "factions",
        &Faction {
            id: "foreign".into(),
            war_id: "other-war".into(),
            ..faction()
        },
    );
    script.insert(
        "teams",
        &Team {
            id: "foreign".into(),
            war_id: "other-war".into(),
            faction_id: "foreign".into(),
            ..team()
        },
    );
    script.insert("lore_entries", &entry());
    script.insert("pictures", &picture());
    script.insert("sessions", &session());
    script.insert("invites", &invite());
    script.insert("invite_guesses", &guess());
    script.insert("changes", &change());
    // Without the pieces that the list starts with.
    script.add("DELETE FROM terrain", vec![]);
    script.insert("terrain", &terrain());
    script.insert("missions", &mission());
    script.insert("next_games", &next_game());
    script.insert(
        "battles",
        &Battle {
            mission_name: None,
            ..battle()
        },
    );
    script.add(
        "UPDATE battles SET mission_name = ?, mission = ?",
        vec![
            "The last lamp".into(),
            serde_json::to_string(&played()).unwrap().into(),
        ],
    );
    script.insert("operatives", &operative());
    script
}

/// Checks that a row has exactly the fields of the record, and turns back into it.
fn assert_same<T: Serialize + DeserializeOwned + PartialEq + Debug>(row: &Value, record: &T) {
    let fields = |value: &Value| -> BTreeSet<String> {
        value.as_object().unwrap().keys().cloned().collect()
    };
    assert_eq!(fields(row), fields(&serde_json::to_value(record).unwrap()));
    assert_eq!(&serde_json::from_value::<T>(row.clone()).unwrap(), record);
}

#[test]
fn records_match_the_tables() {
    let mut script = filled();
    let inserts = script.0.len();
    let tables = [
        "users",
        "campaigns",
        "memberships",
        "factions",
        "lore_entries",
        "sessions",
        "invites",
        "invite_guesses",
        "changes",
        "next_games",
        "battles",
        "teams",
        "operatives",
        "sheets",
        "sheet_versions",
        "terrain",
        "missions",
        "pictures",
        "wars",
        "war_players",
    ];
    for table in tables {
        script.add(
            format!("SELECT * FROM {table} ORDER BY rowid LIMIT 1"),
            vec![],
        );
    }
    script.add(
        "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
        vec![],
    );
    let results: Vec<_> = script.run().into_iter().map(Result::unwrap).collect();
    let row = |index: usize| &results[inserts + index][0];
    assert_same(row(0), &user("author"));
    assert_same(row(1), &campaign("campaign"));
    assert_same(row(2), &membership("author"));
    assert_same(row(3), &faction());
    assert_same(row(4), &entry());
    assert_same(row(5), &session());
    assert_same(row(6), &invite());
    assert_same(row(7), &guess());
    assert_same(row(8), &change());
    assert_same(row(9), &next_game());
    // Lists leave out the mission of a battle, except for its name.
    let mut row_of_battle = row(10).clone();
    let kept = row_of_battle.as_object_mut().unwrap().remove("mission");
    assert_same(&row_of_battle, &battle());
    let kept: PlayedMission = serde_json::from_str(kept.unwrap().as_str().unwrap()).unwrap();
    assert_eq!(kept, played());
    assert_same(row(11), &team());
    assert_same(row(12), &operative());
    assert_same(row(13), &sheet());
    assert_same(row(14), &sheet_version());
    assert_same(row(15), &terrain());
    assert_same(row(16), &mission());
    assert_same(row(17), &picture());
    assert_same(row(18), &war());
    assert_same(row(19), &war_player("author"));

    // A new table needs a record here too.
    let existing: BTreeSet<_> = results
        .last()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        // Its record is in the `galaxy` crate, and the tests of the server cover it.
        .filter(|name| *name != "galaxy_entries")
        // Only the server reads this log.
        .filter(|name| *name != "library_changes")
        .collect();
    assert_eq!(existing, BTreeSet::from(tables));
}

#[test]
fn the_database_refuses_broken_records() {
    let mut script = filled();
    let valid = script.0.len();
    let mut expected = Vec::new();
    let mut refuse = |reason, change: &dyn Fn(&mut Script)| {
        change(&mut script);
        expected.push(reason);
    };

    refuse("UNIQUE", &|s| {
        s.insert(
            "users",
            &User {
                id: "copy".into(),
                ..user("author")
            },
        );
    });
    // A public entry has nobody it is shared with.
    refuse("CHECK", &|s| {
        s.insert(
            "lore_entries",
            &LoreEntry {
                id: "open".into(),
                visibility: Visibility::Public,
                ..entry()
            },
        );
    });
    refuse("CHECK", &|s| {
        s.insert(
            "lore_entries",
            &LoreEntry {
                id: "self".into(),
                shared_with_id: Some("author".into()),
                ..entry()
            },
        );
    });
    // A used code says by whom and when.
    refuse("CHECK", &|s| {
        s.insert(
            "invites",
            &Invite {
                id: "half-used".into(),
                code_hash: "other".into(),
                used_at: None,
                ..invite()
            },
        );
    });
    // Two players have one next game, with the smaller ID first.
    refuse("UNIQUE", &|s| {
        s.insert(
            "next_games",
            &NextGame {
                id: "second".into(),
                ..next_game()
            },
        );
    });
    refuse("CHECK", &|s| {
        s.add(
            "UPDATE next_games SET player_a_id = player_b_id, player_b_id = player_a_id",
            vec![],
        );
    });
    // Nobody fights against themselves.
    refuse("CHECK", &|s| {
        s.add("UPDATE battles SET player_a_id = player_b_id", vec![]);
    });
    refuse("FOREIGN KEY", &|s| {
        s.insert(
            "next_games",
            &NextGame {
                id: "elsewhere".into(),
                campaign_id: "elsewhere".into(),
                ..next_game()
            },
        );
    });
    // Nobody confirms their own report.
    refuse("CHECK", &|s| {
        s.add("UPDATE battles SET confirmed_by_id = 'author'", vec![]);
    });
    refuse("CHECK", &|s| {
        s.add("UPDATE battles SET confirmed_at = NULL", vec![]);
    });
    refuse("CHECK", &|s| {
        s.add("UPDATE battles SET mission = NULL", vec![]);
    });
    refuse("FOREIGN KEY", &|s| {
        s.insert(
            "battles",
            &Battle {
                id: "elsewhere".into(),
                campaign_id: "elsewhere".into(),
                mission_name: None,
                ..battle()
            },
        );
    });
    // Only kill teams of its War fight in a campaign, even if the players are in it.
    for column in ["team_a_id", "team_b_id"] {
        for table in ["next_games", "battles"] {
            refuse("FOREIGN KEY", &|s| {
                s.add(format!("UPDATE {table} SET {column} = 'foreign'"), vec![]);
            });
        }
    }
    refuse("FOREIGN KEY", &|s| {
        s.add("UPDATE battles SET war_id = 'other-war'", vec![]);
    });
    // Only players of the War lead its teams.
    refuse("FOREIGN KEY", &|s| {
        s.insert(
            "teams",
            &Team {
                id: "led-by-stranger".into(),
                owner_id: "stranger".into(),
                ..team()
            },
        );
    });
    refuse("FOREIGN KEY", &|s| {
        s.insert(
            "operatives",
            &Operative {
                id: "lost".into(),
                war_id: "other-war".into(),
                ..operative()
            },
        );
    });
    // Each version of a sheet exists once.
    refuse("UNIQUE", &|s| {
        s.insert("sheet_versions", &sheet_version());
    });
    refuse("FOREIGN KEY", &|s| {
        s.add("UPDATE teams SET sheet_id = 'gone'", vec![]);
    });
    // Something in use stays.
    refuse("FOREIGN KEY", &|s| s.add("DELETE FROM teams", vec![]));
    refuse("FOREIGN KEY", &|s| s.add("DELETE FROM sheets", vec![]));
    refuse("FOREIGN KEY", &|s| s.add("DELETE FROM factions", vec![]));

    let results = script.run();
    assert!(results[..valid].iter().all(Result::is_ok));
    for (index, (result, reason)) in results[valid..].iter().zip(&expected).enumerate() {
        let error = result
            .as_ref()
            .expect_err(&format!("statement {index} should fail"));
        assert!(error.contains(reason), "statement {index}: {error}");
    }
}
