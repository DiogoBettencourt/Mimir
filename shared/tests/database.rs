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
        name: "The Ashen Reach".into(),
        template: Template::RelicCrusade,
        description: "About it".into(),
        created_at: 1_798_000_000,
    }
}

fn membership() -> Membership {
    Membership {
        campaign_id: "campaign".into(),
        user_id: "author".into(),
        joined_at: 1_798_000_000,
    }
}

fn faction() -> Faction {
    Faction {
        id: "faction".into(),
        campaign_id: "campaign".into(),
        name: "Lantern Guard".into(),
        colour: "#ffb040".into(),
    }
}

fn system(id: &str, campaign_id: &str) -> System {
    System {
        id: id.into(),
        campaign_id: campaign_id.into(),
        name: "Cinder Gate".into(),
        x: 2.1,
        y: 0.0,
        z: -3.3,
    }
}

fn planet() -> Planet {
    Planet {
        id: "planet".into(),
        campaign_id: "campaign".into(),
        system_id: "system-1".into(),
        controller_id: Some("faction".into()),
        holding_team_id: Some("team".into()),
        name: "Hoarfall".into(),
        kind: PlanetKind::Ice,
        seed: u32::MAX,
        x: -1.5,
        y: 0.1,
        z: 7.7,
        radius: 1.3,
    }
}

fn route() -> Route {
    Route::new("campaign".into(), "system-2".into(), "system-1".into()).unwrap()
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
            kind: LinkKind::Planet,
            id: "planet".into(),
        }],
        chronicle_at: Some(1_798_000_000),
        holders: vec![Holding {
            kind: LinkKind::Team,
            id: "team".into(),
            since: 0,
        }],
        created_at: 1_798_000_000,
        updated_at: 1_798_000_001,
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
        campaign_id: "campaign".into(),
        planet_id: "planet".into(),
        side_a_id: "faction".into(),
        side_b_id: "rival".into(),
        team_a_id: Some("team".into()),
        team_b_id: Some("rivals".into()),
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

fn battle() -> Battle {
    Battle {
        id: "battle".into(),
        campaign_id: "campaign".into(),
        planet_id: "planet".into(),
        side_a_id: "faction".into(),
        side_b_id: "rival".into(),
        team_a_id: Some("team".into()),
        team_b_id: Some("rivals".into()),
        outcome: Outcome::SideB,
        new_holder_id: Some("rival".into()),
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
    }
}

fn team() -> Team {
    Team {
        id: "team".into(),
        campaign_id: "campaign".into(),
        faction_id: "faction".into(),
        owner_id: "author".into(),
        name: "The Lamplighters".into(),
        kind: "Lamp keepers".into(),
        ktdash: Some("https://ktdash.app/rosters/abc".into()),
        story: "They keep the lamps.".into(),
        created_at: 1_798_000_000,
        sheet_id: Some("sheet".into()),
    }
}

fn operative() -> Operative {
    Operative {
        id: "operative".into(),
        campaign_id: "campaign".into(),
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
    script.insert("campaigns", &campaign("campaign"));
    script.insert("campaigns", &campaign("elsewhere"));
    script.insert("memberships", &membership());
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
            ..team()
        },
    );
    script.insert("systems", &system("system-1", "campaign"));
    script.insert("systems", &system("system-2", "campaign"));
    script.insert("systems", &system("system-3", "elsewhere"));
    script.insert("planets", &planet());
    script.insert("routes", &route());
    script.insert("lore_entries", &entry());
    script.insert("sessions", &session());
    script.insert("invites", &invite());
    script.insert("invite_guesses", &guess());
    script.insert("changes", &change());
    // Without the pieces that the list starts with.
    script.add("DELETE FROM terrain", vec![]);
    script.insert("terrain", &terrain());
    script.insert("missions", &mission());
    script.insert("next_games", &next_game());
    script.insert("battles", &battle());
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
        "systems",
        "planets",
        "routes",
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
    assert_same(row(2), &membership());
    assert_same(row(3), &faction());
    assert_same(row(4), &system("system-1", "campaign"));
    assert_same(row(5), &planet());
    assert_same(row(6), &route());
    assert_same(row(7), &entry());
    assert_same(row(8), &session());
    assert_same(row(9), &invite());
    assert_same(row(10), &guess());
    assert_same(row(11), &change());
    assert_same(row(12), &next_game());
    assert_same(row(13), &battle());
    assert_same(row(14), &team());
    assert_same(row(15), &operative());
    assert_same(row(16), &sheet());
    assert_same(row(17), &sheet_version());
    assert_same(row(18), &terrain());
    assert_same(row(19), &mission());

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
    refuse("UNIQUE", &|s| s.insert("routes", &route()));
    refuse("CHECK", &|s| {
        s.insert(
            "routes",
            &Route {
                system_a_id: "system-2".into(),
                system_b_id: "system-1".into(),
                ..route()
            },
        );
    });
    // Rows of different campaigns cannot be joined.
    refuse("FOREIGN KEY", &|s| {
        s.insert(
            "routes",
            &Route {
                system_b_id: "system-3".into(),
                ..route()
            },
        );
    });
    refuse("FOREIGN KEY", &|s| {
        s.insert(
            "planets",
            &Planet {
                id: "lost".into(),
                system_id: "system-3".into(),
                ..planet()
            },
        );
    });
    refuse("FOREIGN KEY", &|s| {
        s.insert(
            "planets",
            &Planet {
                id: "lost".into(),
                campaign_id: "elsewhere".into(),
                system_id: "system-3".into(),
                ..planet()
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
    // A campaign has one next game, between two sides.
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
            "UPDATE next_games SET side_b_id = side_a_id, team_b_id = team_a_id",
            vec![],
        );
    });
    // Both sides have a team, or neither has one.
    refuse("CHECK", &|s| {
        s.add("UPDATE battles SET team_a_id = NULL", vec![]);
    });
    // A team fights for its own faction, and keeps it once it has a game.
    refuse("FOREIGN KEY", &|s| {
        s.add(
            "UPDATE battles SET side_a_id = 'rival', team_a_id = 'team'",
            vec![],
        );
    });
    refuse("FOREIGN KEY", &|s| {
        s.add(
            "UPDATE teams SET faction_id = 'rival' WHERE id = 'team'",
            vec![],
        );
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
    // Nobody confirms their own report, and a draw changes nothing.
    refuse("CHECK", &|s| {
        s.add("UPDATE battles SET confirmed_by_id = 'author'", vec![]);
    });
    refuse("CHECK", &|s| {
        s.add("UPDATE battles SET confirmed_at = NULL", vec![]);
    });
    refuse("CHECK", &|s| {
        s.add("UPDATE battles SET outcome = 'draw'", vec![]);
    });
    refuse("FOREIGN KEY", &|s| {
        s.insert(
            "battles",
            &Battle {
                id: "elsewhere".into(),
                campaign_id: "elsewhere".into(),
                ..battle()
            },
        );
    });
    // Only players of the campaign lead its teams.
    refuse("FOREIGN KEY", &|s| {
        s.insert(
            "teams",
            &Team {
                id: "led-by-friend".into(),
                owner_id: "friend".into(),
                ..team()
            },
        );
    });
    refuse("FOREIGN KEY", &|s| {
        s.insert(
            "operatives",
            &Operative {
                id: "lost".into(),
                campaign_id: "elsewhere".into(),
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
    refuse("FOREIGN KEY", &|s| s.add("DELETE FROM systems", vec![]));

    let results = script.run();
    assert!(results[..valid].iter().all(Result::is_ok));
    for (index, (result, reason)) in results[valid..].iter().zip(&expected).enumerate() {
        let error = result
            .as_ref()
            .expect_err(&format!("statement {index} should fail"));
        assert!(error.contains(reason), "statement {index}: {error}");
    }
}
