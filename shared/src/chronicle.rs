use crate::{Battle, LoreSummary};

/// Something that the chronicle tells about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chapter<'a> {
    Game(&'a Battle),
    Story(&'a LoreSummary),
}

/// The history of a campaign from its start: the confirmed games, and the lore entries with a place
/// between them. It only knows what it is given, so it has no gap where a player may not see
/// something. The games come as the API gives them, the latest first.
pub fn chronicle<'a>(battles: &'a [Battle], lore: &'a [LoreSummary]) -> Vec<Chapter<'a>> {
    let games = battles.iter().rev().filter(|battle| battle.is_confirmed());
    let stories = lore.iter().filter(|entry| entry.chronicle_at.is_some());
    let mut chapters: Vec<_> = games
        .map(Chapter::Game)
        .chain(stories.map(Chapter::Story))
        .collect();
    // Games that were reported in the same second keep their order.
    chapters.sort_by_key(|chapter| match chapter {
        Chapter::Game(battle) => (battle.reported_at, None),
        Chapter::Story(entry) => (
            entry.chronicle_at.unwrap_or_default(),
            Some((entry.created_at, &entry.id)),
        ),
    });
    chapters
}

/// The last game that was reported until a time, confirmed or not. The games come the latest first.
pub fn last_game(battles: &[Battle], time: i64) -> Option<&Battle> {
    battles.iter().find(|battle| battle.reported_at <= time)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LoreKind, Outcome, Visibility};

    fn game(id: &str, reported_at: i64, confirmed: bool) -> Battle {
        Battle {
            id: id.into(),
            war_id: "war".into(),
            campaign_id: "campaign".into(),
            place: "place".into(),
            player_a_id: "ansel".into(),
            team_a_id: "one team".into(),
            player_b_id: "bram".into(),
            team_b_id: "other team".into(),
            outcome: Outcome::Draw,
            story: String::new(),
            fighters: Vec::new(),
            reported_by_id: "ansel".into(),
            reported_at,
            confirmed_by_id: confirmed.then(|| "bram".into()),
            confirmed_at: confirmed.then_some(100),
            mission_name: None,
        }
    }

    fn story(id: &str, chronicle_at: Option<i64>, created_at: i64) -> LoreSummary {
        LoreSummary {
            id: id.into(),
            author_id: "ansel".into(),
            kind: LoreKind::Story,
            title: String::new(),
            opening: String::new(),
            visibility: Visibility::Public,
            links: Vec::new(),
            chronicle_at,
            created_at,
            updated_at: 0,
        }
    }

    fn told(battles: &[Battle], lore: &[LoreSummary]) -> Vec<String> {
        let chapters = chronicle(battles, lore).into_iter();
        let ids = chapters.map(|chapter| match chapter {
            Chapter::Game(battle) => battle.id.clone(),
            Chapter::Story(entry) => entry.id.clone(),
        });
        ids.collect()
    }

    #[test]
    fn stories_stand_between_the_games_that_count() {
        let battles = [
            game("late", 30, true),
            game("open", 20, false),
            game("same", 10, true),
            game("early", 10, true),
        ];
        let lore = [
            story("second", Some(10), 8),
            story("codex", None, 1),
            story("last", Some(30), 2),
            story("start", Some(0), 9),
            story("first", Some(10), 7),
        ];
        assert_eq!(
            told(&battles, &lore),
            ["start", "early", "same", "first", "second", "late", "last"]
        );
        assert!(told(&[], &[]).is_empty());
    }

    #[test]
    fn a_place_is_after_the_last_game_until_then() {
        let battles = [game("open", 20, false), game("early", 10, true)];
        let after = |time| last_game(&battles, time).map(|battle| battle.id.as_str());
        assert_eq!(after(0), None);
        assert_eq!(after(10), Some("early"));
        assert_eq!(after(19), Some("early"));
        assert_eq!(after(50), Some("open"));
    }
}
