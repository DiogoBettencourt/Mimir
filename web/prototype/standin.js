// Stands in for Mimir's server, so that the real app can run on a page without one.
// Everything here is made up, and what happens is kept on this device only.
{
const SCRIPT = new URL(document.currentScript.src);
const BASE = new URL('.', SCRIPT).pathname;
// Someone may write the name of the folder in small letters, which the app would not recognise.
if (!location.pathname.startsWith(BASE) && location.pathname.toLowerCase().startsWith(BASE.toLowerCase())) {
  history.replaceState(null, '', BASE + location.pathname.slice(BASE.length) + location.search + location.hash);
}
const now = () => Math.floor(Date.now() / 1000);
const day = 24 * 60 * 60;
const random = () => Math.random().toString(36).slice(2, 14);

const PLAYERS = [{ id: 'you', name: 'You' }, { id: 'A', name: 'Sample friend A' }, { id: 'B', name: 'Sample friend B' }];
/** How the galaxy of a campaign starts. */
const begin = (campaign, at) => ({ number: 1, campaign, player: 'you', at, deed: { type: 'begin', system: SYSTEMS.Firstlight } });
/** A War with one campaign, which is all that the prototype has in a War. */
const newCampaign = (id, name, description, war, joined = PLAYERS.map((one) => one.id)) => ({
  war: { id: `${id}-war`, name: war, created_at: now() },
  joined,
  campaign: { id, war_id: `${id}-war`, name, template: 'conquest', description, created_at: now() },
  factions: [['Ashen Concord', '#ff7a45', 'flame'], ['Lantern Host', '#ffc04d', 'lantern'], ['Rust Synod', '#ff4f6d', 'cog'], ['Thornborn', '#8fdc4a', 'thorns']]
    .map(([name, colour, sign], index) => ({ id: `${id}-faction-${index}`, war_id: `${id}-war`, name, colour, sign })),
  teams: [], operatives: [], next_games: [], battles: [], lore: [], galaxy: [begin(id, now())], invites: [],
});
const side = (player, team) => ({ player, team });
/** As the server keeps them: text, or nothing. */
const asText = (list) => (list?.length ? JSON.stringify(list) : null);
const WINNER = { side_a: 0, side_b: 1, draw: null };
/** What a confirmed game becomes in the galaxy. */
const fightOf = (one) => ({
  type: 'fight', battle: one.id, place: one.place, winner: WINNER[one.outcome],
  sides: [side(one.player_a_id, one.team_a_id), side(one.player_b_id, one.team_b_id)],
});

// Sheets with made-up stats and rules.
const rule = (id, kind, name, text, cost = '', page = '') => ({ id, kind, name, cost, text, page });
const weapon = (name, attacks, hit, damage, critical, rules = [], note = '') => ({ name, attacks, hit, damage, critical, note, rules });
const profile = (id, name, wounds, actions, movement, save, weapons = [], rules = []) =>
  ({ id, name, wounds, actions, movement, save, weapons, rules, page: '' });
const sheet = (id, owner_id, name, content) => ({
  id, owner_id, name, content: JSON.stringify(content), revision: 1, created_at: now(), updated_at: now(), removed_at: null, versions: [],
});
const startSheets = () => [
  sheet('sheet-lamps', 'you', 'Sample lamp keepers', {
    operatives: [
      profile('p-sniper', 'Sniper', 9, 2, 6, 4, [weapon('Sample long lamp', 4, 2, 3, 5, ['r-glare'], 'Too bright to carry in the dark'), weapon('Sample stick', 3, 5, 1, 2)], ['r-light']),
      profile('p-leader', 'Leader', 11, 3, 6, 3, [weapon('Sample lantern', 5, 3, 3, 4, ['r-glare'])], ['r-light', 'r-signal']),
      profile('p-medic', 'Medic', 10, 2, 6, 4, [weapon('Sample stick', 3, 5, 1, 2)], ['r-bandage']),
      profile('p-scout', 'Scout', 8, null, 7, null),
    ],
    rules: [
      rule('r-oil', 'ploy', 'More oil', 'Sample rule: light one lamp again that went out this turn.', '1 CP'),
      rule('r-shutters', 'ploy', 'Close the shutters', 'Sample rule: nobody sees your lamps until the next turn.', '1 CP'),
      rule('r-wicks', 'equipment', 'Spare wicks', 'Sample rule: once in the game, one lamp does not go out.'),
      rule('r-light', 'ability', 'Lamp light', 'Sample rule: friends next to this one can see in the dark.'),
      rule('r-signal', 'action', 'Signal', 'Sample rule: one friend that sees this lamp may move a little.', '1 AP'),
      rule('r-bandage', 'action', 'Bandage', 'Sample rule: one friend nearby gets some wounds back.', '1 AP'),
      rule('r-glare', 'weapon', 'Glare', 'Sample rule: whoever is hit looks away until its next turn.'),
    ],
  }),
  sheet('sheet-cogs', 'A', 'Sample cog cult', {
    operatives: [
      profile('p-cog', 'Leader', 12, 2, 5, 3, [weapon('Sample hammer', 4, 3, 4, 5)], ['r-rust']),
      profile('p-gunner', 'Gunner', 10, 2, 5, 3, [weapon('Sample nail gun', 5, 4, 3, 4, [], 'Loud')], ['r-rust']),
    ],
    rules: [
      rule('r-rust', 'ability', 'Rust thick', 'Sample rule: ignore the first scratch in each turn.'),
      rule('r-press', 'ploy', 'Press on', 'Sample rule: one of yours may move after it fights.', '1 CP'),
    ],
  }),
];

// Systems of the galaxy that every campaign starts with, from galaxy/settings/standard.json.
const SYSTEMS = {
  Firstlight: 'DBBJ-009P-P00E', 'The Crownless': 'DG5E-0083-G093', Candlegate: 'D8DS-ZZTJ-000E',
  Cinderhome: 'C4TD-002H-400R', 'Mother Briar': 'DNVH-ZZMP-G004', Synod: 'DQ2J-00AA-600E',
};

/** A sample campaign, with a few games around the system where everyone starts. */
function startCampaign() {
  const one = newCampaign('war', 'Sample campaign', 'Sample data, to try everything with. Switch players to see it as a friend does.', 'Sample War');
  const at = (planet) => `${SYSTEMS.Firstlight}.${planet}`;
  const faction = (name) => one.factions.find((other) => other.name === name).id;
  const team = (id, name, fights, owner_id, ships, story = '', sheet_id = null) =>
    ({ id, war_id: 'war-war', faction_id: faction(fights), owner_id, name, kind: 'Sample kill team', ktdash: null, story, sheet_id, ships, created_at: now() });
  one.teams = [
    team('lamps', 'The Lamplighters', 'Lantern Host', 'you', 'cathedral', 'Sample story: they keep one lamp burning on every planet they hold.', 'sheet-lamps'),
    team('knives', 'Quiet Knives', 'Thornborn', 'you', 'living'),
    team('cogs', 'Ninth Cog', 'Rust Synod', 'A', 'scrap', '', 'sheet-cogs'),
    team('embers', 'Last Embers', 'Ashen Concord', 'B', 'tomb'),
  ];
  one.operatives = [
    ['vesna', 'lamps', 'Vesna', 'Wick', 'Sniper', 'p-sniper'], ['ilse', 'lamps', 'Ilse', '', 'Leader', 'p-leader'], ['tam', 'lamps', 'Tam', '', 'Medic', 'p-medic'], ['joss', 'lamps', 'Joss', '', 'Scout', 'p-scout'],
    ['nettle', 'knives', 'Nettle', '', 'Leader'], ['rook', 'knives', 'Rook', '', 'Sniper'],
    ['osk', 'cogs', 'Osk', '', 'Leader', 'p-cog'], ['brann', 'cogs', 'Brann', 'Rivet', 'Gunner', 'p-gunner'], ['pell', 'cogs', 'Pell', '', 'Scout'],
    ['sorrel', 'embers', 'Sorrel', '', 'Leader'], ['cade', 'embers', 'Cade', '', 'Gunner'],
  ].map(([id, team_id, name, nickname, role, profile_id = null]) => ({ id, war_id: 'war-war', team_id, name, nickname, role, story: '', profile_id, created_at: now() }));

  const fighter = (operative_id, kills, fate = 'standing', scar = '') => ({ operative_id, kills, fate, scar });
  const [you, knives, cogs, embers] = [side('you', 'lamps'), side('you', 'knives'), side('A', 'cogs'), side('B', 'embers')];
  const battle = (id, planet, a, b, outcome, story, days, fighters, confirmed = true) => ({
    id, war_id: 'war-war', campaign_id: 'war', place: at(planet), player_a_id: a.player, team_a_id: a.team, player_b_id: b.player, team_b_id: b.team,
    outcome, story, fighters: asText(fighters), reported_by_id: confirmed ? a.player : b.player, reported_at: now() - days * day,
    confirmed_by_id: confirmed ? b.player : null, confirmed_at: confirmed ? now() - days * day + 600 : null,
  });
  const battles = [
    battle('game-1', 5, you, cogs, 'side_a', 'Sample story: the last lift came down with nobody in it.', 10, [fighter('vesna', 2), fighter('osk', 1, 'taken_out')]),
    battle('game-2', 4, cogs, knives, 'side_a', 'Sample story: they held the bridge until dark.', 8, [fighter('osk', 3), fighter('pell', 0, 'fallen', 'Went back for the lift'), fighter('nettle', 1, 'taken_out')]),
    battle('game-3', 3, knives, embers, 'side_a', 'Sample story: nobody heard them come.', 6, [fighter('rook', 2), fighter('cade', 1)]),
    battle('game-4', 2, you, embers, 'side_a', 'Sample story: they left one lamp burning on the ice.', 4, [fighter('vesna', 2, 'taken_out', 'Lost an eye on the ice'), fighter('ilse', 0), fighter('sorrel', 1)]),
    battle('game-5', 5, cogs, you, 'side_a', 'Sample story: the storm took both flags, but only one side came back for theirs.', 2, [fighter('osk', 1), fighter('tam', 0)]),
    battle('game-6', 1, you, embers, 'side_a', 'Sample story: the well was dry when they reached it.', 0, [fighter('cade', 1, 'fallen', 'Held the well until it was gone')], false),
  ];
  const counted = battles.filter((other) => other.confirmed_by_id);
  one.galaxy = [begin('war', now() - 20 * day)].concat(counted.map((other, index) => ({ number: index + 2, campaign: 'war', player: other.confirmed_by_id, at: other.confirmed_at, deed: fightOf(other) })));
  one.battles = battles.toReversed();
  one.next_games = [{ id: 'plan-1', war_id: 'war-war', campaign_id: 'war', place: at(5), player_a_id: 'A', team_a_id: 'cogs', player_b_id: 'you', team_b_id: 'lamps', mission_id: null }];

  // Stories: some for everyone, one between you and a friend, one only for you, and one that you cannot see.
  const story = (id, author_id, kind, title, body, days, links, visibility = 'public', shared_with_id = null, chronicle_at = null) => ({
    id, campaign_id: 'war', author_id, kind, title, body, visibility, shared_with_id, chronicle_at, holders: [],
    links: links.map(([kind, id]) => ({ kind, id })), created_at: now() - days * day, updated_at: now() - days * day,
  });
  const after = (id) => battles.find((other) => other.id === id).reported_at;
  one.lore = [
    story('lamp', 'you', 'relic', 'The Cold Lamp', 'Sample story: it burns without heat, and nobody knows who lit it.\n\nThe Lamplighters carry it to every planet they mean to keep. So far, it has never gone out.', 1,
      [['team', 'lamps'], ['place', at(2)], ['entry', 'oath']]),
    story('oath', 'A', 'story', 'What Osk promised', 'Sample story: Osk swore to bring the lamp down to the forges. This one is only for the two of you.', 2,
      [['operative', 'osk'], ['entry', 'lamp']], 'private', 'you', after('game-3')),
    story('lift', 'A', 'event', 'The nine days of the lift', 'Sample story: for nine days, the lift ran by itself. On the tenth, it stopped between two floors, and Pell went back for it.', 9,
      [['place', at(5)], ['operative', 'pell'], ['team', 'cogs']], 'public', null, after('game-1')),
    story('eye', 'you', 'operative', 'What Vesna saw', 'Sample story: she lost an eye on the ice. She has not told anyone what the other one saw. Only you can read this.', 3,
      [['operative', 'vesna'], ['place', at(2)]], 'private'),
    story('briar', 'you', 'faction', 'Why the Thornborn left', 'Sample story: the gardens grew over the gates, and nobody cut them back.', 20,
      [['faction', faction('Thornborn')], ['team', 'knives']], 'public', null, 0),
    story('plan', 'B', 'event', 'A plan for the embers', 'Sample story that only friend B can read.', 3, [['team', 'embers']], 'private', null, after('game-4')),
  ];
  one.lore[0].pictures = [{ id: 'sample-ice', about: 'Sample picture: the ice that the lamp was left on', width: 1600, height: 1600 }];
  one.lore[0].holders = [
    { kind: 'faction', id: faction('Thornborn'), since: 0 }, { kind: 'operative', id: 'osk', since: after('game-1') }, { kind: 'team', id: 'lamps', since: after('game-4') },
  ];
  return one;
}

/** A second sample campaign, whose games are all over the galaxy, to watch in the replay. */
function startLongWar() {
  const one = newCampaign('long-war', 'Sample long war', 'Sample data: 24 games in 6 systems. Open the galaxy and choose “Replay the war”.', 'Sample War of 24 games');
  const sides = {
    you: ['you', 'long-lamps', 'The Lamplighters', 1], A: ['A', 'long-cogs', 'Ninth Cog', 2], B: ['B', 'long-embers', 'Last Embers', 0],
  };
  one.teams = Object.values(sides).map(([owner_id, id, name, faction]) => ({
    id, war_id: 'long-war-war', faction_id: one.factions[faction].id, owner_id, name, kind: 'Sample kill team', ktdash: null, story: '', sheet_id: null, created_at: now() - 90 * day,
  }));
  // Who won against whom, and on which planet of which system. Without a winner, it was a draw.
  const games = [
    ['you', 'A', 'Firstlight', 1], ['A', 'you', 'Firstlight', 2], ['you', 'B', 'Candlegate', 1], ['B', 'A', 'Cinderhome', 1], ['A', 'you', 'Firstlight', 1], ['A', 'you', 'Firstlight', 1],
    ['you', 'B', 'Candlegate', 2], ['you', 'B', 'Candlegate', 3, 'draw'], ['B', 'you', 'Candlegate', 3], ['you', 'B', 'Candlegate', 4], ['you', 'A', 'Candlegate', 5],
    ['B', 'A', 'The Crownless', 1], ['A', 'B', 'The Crownless', 2], ['B', 'A', 'The Crownless', 3], ['you', 'A', 'Firstlight', 2], ['you', 'A', 'Firstlight', 2],
    ['B', 'you', 'Mother Briar', 2], ['you', 'B', 'Cinderhome', 1], ['you', 'B', 'Cinderhome', 1],
    ['you', 'B', 'Mother Briar', 1], ['you', 'B', 'Mother Briar', 2], ['you', 'B', 'Mother Briar', 2], ['you', 'A', 'Mother Briar', 3], ['A', 'B', 'Synod', 1],
  ];
  const battles = games.map(([winner, loser, system, planet, outcome = 'side_a'], index) => {
    const reported_at = now() - (games.length - index) * 4 * day;
    return {
      id: `long-${index + 1}`, war_id: 'long-war-war', campaign_id: 'long-war', place: `${SYSTEMS[system]}.${planet}`,
      player_a_id: sides[winner][0], team_a_id: sides[winner][1], player_b_id: sides[loser][0], team_b_id: sides[loser][1],
      outcome, story: '', fighters: null, reported_by_id: winner, reported_at, confirmed_by_id: loser, confirmed_at: reported_at + 600,
    };
  });
  const first = now() - 95 * day;
  one.galaxy = [begin('long-war', first), { number: 2, campaign: 'long-war', player: 'you', at: first, deed: { type: 'warp', on: false } }]
    .concat(battles.map((battle, index) => ({ number: index + 3, campaign: 'long-war', player: battle.confirmed_by_id, at: battle.confirmed_at, deed: fightOf(battle) })));
  one.battles = battles.toReversed();
  return one;
}

let storage;
try { storage = window.localStorage; } catch { /* The browser keeps nothing for this page. */ }
// Another version of this file starts over, because it may not understand what an older one kept.
const KEY = `mimir-prototype-${SCRIPT.searchParams.get('v')}`;
let state;
try { state = JSON.parse(storage.getItem(KEY)); } catch { /* It starts over. */ }
const isNew = !state;
/** Only a friend takes part in it, so that there is a campaign to join. */
const startOther = () => newCampaign('other', 'Sample campaign to join', 'Sample data: a friend started this campaign, and you are in its War already.', 'Sample War of a friend', ['A']);
state ??= { campaigns: [startCampaign(), startLongWar(), startOther()], sheets: startSheets() };
const save = () => { try { storage.setItem(KEY, JSON.stringify(state)); } catch { /* Kept until the page closes. */ } };
let as = 'you';
try { as = storage.getItem(`${KEY}-as`) ?? 'you'; } catch { /* Then it is you. */ }
const user = { ...PLAYERS.find((one) => one.id === as) ?? PLAYERS[0], discord_id: '0', created_at: 1 };

const answer = (status, body) => new Response(body === undefined ? null : JSON.stringify(body), {
  status, headers: { 'content-type': 'application/json' },
});
const refuse = (status, code, message) => answer(status, { code, message });
const teamOf = (one, id) => one.teams.find((other) => other.id === id);

const last = (one) => one.galaxy.at(-1)?.number ?? 0;
const happened = (one, deed) => one.galaxy.push({ number: last(one) + 1, campaign: one.campaign.id, player: user.id, at: now(), deed });
const isBetween = (game, ...players) => players.every((id) => id === game.player_a_id || id === game.player_b_id);
const sidesOf = (one, body) => [body.team_a_id, body.team_b_id].map((id) => side(teamOf(one, id).owner_id, id));

/** What the server does with the galaxy, without checking the rules. */
function galaxy(method, one, number, body) {
  if (method === 'GET') return answer(200, one.galaxy);
  if (method === 'POST') {
    if (body.known !== last(one)) return refuse(409, 'conflict', 'Something else happened. Look again.');
    happened(one, body.deed);
    return answer(204);
  }
  one.galaxy = one.galaxy.filter((other) => other.number !== Number(number));
  return answer(204);
}

/** What the server does with next games. */
function nextGames(method, one, id, more, body) {
  const known = one.next_games.find((game) => game.id === id);
  if (id && !known) return refuse(409, 'conflict', 'This game is not planned any more.');
  if (more === 'mission') { known.mission_id = body.mission_id; return answer(204); }
  if (method === 'DELETE') { one.next_games = one.next_games.filter((game) => game !== known); return answer(204); }
  const [a, b] = sidesOf(one, body).sort((one, other) => (one.player < other.player ? -1 : 1));
  const plan = { place: body.place, player_a_id: a.player, team_a_id: a.team, player_b_id: b.player, team_b_id: b.team };
  // Two players have one at a time, and its mission stays when the plan changes.
  const before = one.next_games.find((game) => isBetween(game, a.player, b.player));
  if (before) Object.assign(before, plan);
  else one.next_games.push({ id: `plan-${random()}`, war_id: one.campaign.war_id, campaign_id: one.campaign.id, mission_id: null, ...plan });
  return answer(204);
}

/** A mission as it is now, with the terrain on its board, for a game to keep. */
function played(id, from = table) {
  const mission = from.missions.find((one) => one.id === id);
  if (!mission) return null;
  const pieces = JSON.parse(mission.content).layout?.pieces ?? [];
  return structuredClone({ mission, terrain: from.terrain.filter((one) => pieces.some((piece) => piece.terrain_id === one.id)) });
}
const withMission = (mission) => ({ mission_name: mission?.mission.name ?? null, mission });
/** A game as lists have it, with only the name of its mission. */
const listed = ({ mission, plan, ...battle }) => battle;

/** What the server does with games that were played. */
function battles(method, one, id, confirmation, body) {
  const known = one.battles.find((other) => other.id === id);
  if (id && !known) return refuse(404, 'not_found', 'There is no such game.');
  if (confirmation === 'mission') return known.mission ? answer(200, known.mission) : refuse(404, 'not_found', 'This game has no mission.');
  if (confirmation) {
    const on = method === 'PUT';
    if (on === !!known.confirmed_by_id || on && known.reported_by_id === user.id) return refuse(409, 'conflict', 'Another player has to confirm it.');
    Object.assign(known, { confirmed_by_id: on ? user.id : null, confirmed_at: on ? now() : null });
    if (on) happened(one, fightOf(known));
    else one.galaxy = one.galaxy.filter((other) => other.deed.battle !== known.id);
    return answer(204);
  }
  if (method === 'DELETE') {
    one.battles = one.battles.filter((other) => other !== known);
    const { plan } = known;
    // What the report ended comes back, unless there is another plan by now.
    if (plan && !one.next_games.some((game) => isBetween(game, plan.player_a_id, plan.player_b_id))) {
      one.next_games.push({ ...plan, mission_id: table.missions.some((other) => other.id === plan.mission_id) ? plan.mission_id : null });
    }
    return answer(204);
  }
  const { has_mission = true, ...report } = body;
  const [a, b] = sidesOf(one, body);
  const told = { ...report, story: body.story.trim(), fighters: asText(body.fighters), player_a_id: a.player, player_b_id: b.player, reported_by_id: user.id };
  if (known) { Object.assign(known, told, has_mission ? {} : withMission(null)); return answer(204); }
  const plan = one.next_games.find((game) => isBetween(game, a.player, b.player)) ?? null;
  const battle = { ...told, id: `game-${random()}`, war_id: one.campaign.war_id, campaign_id: one.campaign.id, reported_at: now(), confirmed_by_id: null, confirmed_at: null, plan, ...withMission(has_mission && plan?.mission_id ? played(plan.mission_id) : null) };
  one.battles.unshift(battle);
  one.next_games = one.next_games.filter((game) => !isBetween(game, a.player, b.player));
  return answer(200, listed(battle));
}

const KTDASH = /^(?:https:\/\/)?(?:www\.)?ktdash\.app\/([\w\-/.?=&%#]+)$/;

/** What the server does with kill teams and operatives. */
function people(method, one, part, id, body) {
  const list = one[part];
  const known = list.find((other) => other.id === id);
  if (method === 'DELETE') {
    const has = (other) => part === 'teams' && [other.team_a_id, other.team_b_id].includes(id);
    if (one.battles.some(has) || one.next_games.some(has) || one.operatives.some((other) => other.team_id === id)) return refuse(409, 'conflict', 'This kill team has operatives or games, so it stays.');
    if (one.battles.some((other) => (JSON.parse(other.fighters ?? '[]')).some((fighter) => fighter.operative_id === id))) return refuse(409, 'conflict', 'A game names this operative, so it stays.');
    one[part] = list.filter((other) => other !== known);
    return answer(204);
  }
  const fields = Object.fromEntries(Object.entries(body).map(([name, value]) => [name, value.trim?.() ?? value]));
  if (!fields.name) return refuse(400, 'invalid', 'The name is missing.');
  if (part === 'teams') {
    const page = fields.ktdash && fields.ktdash.match(KTDASH)?.[1];
    if (fields.ktdash && !page) return refuse(400, 'invalid', 'Use the address of a roster in KTDash, such as https://ktdash.app/rosters/abc, or leave it empty.');
    fields.ktdash = page ? `https://ktdash.app/${page}` : null;
  }
  if (known) {
    Object.assign(known, fields);
    return answer(204);
  }
  const added = { id: `${part}-${list.length + 1}-${now()}`, war_id: one.campaign.war_id, created_at: now(), ...fields };
  list.push(added);
  return answer(200, added);
}

/** What the server does with factions. One that is still needed stays. */
function aboutFactions(method, one, id, { name, colour, sign, icon = null }) {
  const known = one.factions.find((other) => other.id === id);
  if (id && !known) return refuse(404, 'not_found', 'There is nothing at this address.');
  if (method === 'DELETE') {
    const team = one.teams.find((other) => other.faction_id === id);
    if (team) return refuse(409, 'conflict', `“${team.name}” fights for this faction. Choose another one for that kill team first.`);
    const story = one.lore.filter(mayRead).find((entry) => [...entry.links, ...(entry.holders ?? [])].some((link) => link.kind === 'faction' && link.id === id));
    if (story) return refuse(409, 'conflict', `The story “${story.title}” names this faction. Take it out of that story first.`);
    if (one.factions.length === 1) return refuse(409, 'conflict', 'A campaign needs at least one faction. Add another one first.');
    one.factions = one.factions.filter((other) => other !== known);
    return answer(204);
  }
  if (!name.trim()) return refuse(400, 'invalid', 'The name is missing.');
  const fields = { name: name.trim(), colour, sign, icon };
  if (known) { Object.assign(known, fields); return answer(204); }
  one.factions.push({ id: random(), war_id: one.campaign.war_id, ...fields });
  return answer(200, one.factions.at(-1));
}

const withoutVersions = ({ versions, ...one }) => one;

function saveSheet(one, name, content) {
  one.versions.unshift({ revision: one.revision, name: one.name, content: one.content, updated_at: one.updated_at });
  Object.assign(one, { name, content, revision: one.revision + 1, updated_at: now() });
  return answer(200, withoutVersions(one));
}

function newSheet(name, content) {
  const one = { ...sheet(`sheet-${random()}`, user.id, name, {}), content };
  state.sheets.push(one);
  return answer(200, withoutVersions(one));
}

/** What the server does with sheets. */
function aboutSheets(method, [id, part, revision], body) {
  const player = (one) => PLAYERS.find((other) => other.id === one.owner_id);
  if (!id) {
    if (method === 'POST') {
      const from = state.sheets.find((one) => one.id === body.copy_of);
      return body.name.trim() ? newSheet(body.name.trim(), from?.content ?? '{}') : refuse(400, 'invalid', 'The name is missing.');
    }
    const size = (one) => { const { operatives = [], rules = [] } = JSON.parse(one.content); return { operatives: operatives.length, rules: rules.length }; };
    return answer(200, state.sheets.map((one) => ({ id: one.id, name: one.name, owner_id: one.owner_id, owner_name: player(one).name, removed_at: one.removed_at, ...size(one) })));
  }
  const one = state.sheets.find((other) => other.id === id);
  if (!one) return refuse(404, 'not_found', 'There is nothing at this address.');
  const teams = [...state.campaigns].flatMap(({ campaign, teams }) => teams.filter((team) => team.sheet_id === id)
    .map((team) => ({ campaign_id: campaign.id, campaign_name: campaign.name, team_id: team.id, team_name: team.name })));
  if (part === 'versions' && method === 'GET') {
    return answer(200, one.versions.map((version) => {
      const { operatives = [], rules = [] } = JSON.parse(version.content);
      return { revision: version.revision, name: version.name, updated_at: version.updated_at, operatives: operatives.length, rules: rules.length };
    }));
  }
  if (part === 'versions') {
    const version = one.versions.find((other) => other.revision === Number(revision));
    return saveSheet(one, version.name, version.content);
  }
  if (part === 'restore') { one.removed_at = null; return answer(204); }
  if (method === 'GET') return answer(200, { sheet: withoutVersions(one), owner: player(one), teams });
  if (method === 'DELETE') {
    if (teams.length) return refuse(409, 'conflict', 'A kill team still uses this sheet. It may be the team of a friend, in a campaign of theirs.');
    one.removed_at = now();
    return answer(204);
  }
  if (one.owner_id !== user.id) return refuse(403, 'forbidden', 'Only the player who filled it in can change it.');
  if (body.revision !== one.revision) return refuse(409, 'conflict', 'This sheet was changed in the meantime. Open it again before you change it.');
  return saveSheet(one, body.name.trim(), JSON.stringify(body.content));
}

/** Has a team use a sheet, and links its operatives to the entries that are called like them. */
function chooseSheet(method, one, team, body) {
  if (method === 'DELETE') { team.sheet_id = null; return answer(204); }
  const people = one.operatives.filter((other) => other.team_id === team.id);
  const like = (list, other) => list.find((entry) => [other.role, other.name].some((name) => name && name.toLowerCase() === entry.name.toLowerCase()));
  let chosen = state.sheets.find((other) => other.id === body.sheet_id);
  if (!chosen) {
    const operatives = [];
    for (const other of people) if (!like(operatives, other)) operatives.push({ id: random(), name: other.role || other.name });
    newSheet(team.kind || team.name, JSON.stringify({ operatives, rules: [] }));
    chosen = state.sheets.at(-1);
  }
  const { operatives = [] } = JSON.parse(chosen.content);
  team.sheet_id = chosen.id;
  for (const other of people) {
    if (!operatives.some(({ id }) => id === other.profile_id)) other.profile_id = like(operatives, other)?.id ?? null;
  }
  return answer(200, withoutVersions(chosen));
}

// The pictures of stories and factions are too large for the place where everything else is kept.
const PICTURES = 'mimir-prototype-pictures';
/** Does something with the pictures that this browser keeps. */
const withPictures = (what) => new Promise((done, fail) => {
  const opening = indexedDB.open(PICTURES);
  opening.onupgradeneeded = () => opening.result.createObjectStore('files');
  opening.onerror = () => fail(opening.error);
  opening.onsuccess = () => {
    const work = opening.result.transaction('files', 'readwrite');
    const asked = what(work.objectStore('files'));
    work.oncomplete = () => { opening.result.close(); done(asked.result); };
    work.onabort = () => { opening.result.close(); fail(work.error); };
  };
});
const forgetPictures = () => withPictures((files) => files.clear()).catch(() => { /* Nothing was kept. */ });
if (isNew) forgetPictures();

/** Keeps a picture in this browser only. */
async function addPicture(file) {
  const id = `picture-${random()}`;
  try {
    const { width, height } = await createImageBitmap(file);
    await withPictures((files) => files.put(file, id));
    return answer(200, { id, about: '', width, height });
  } catch {
    return refuse(400, 'invalid', 'This browser does not keep pictures for the prototype.');
  }
}

/** Where the icon of a faction is, or a picture of a story that the player may read. */
async function findPicture(campaign, list, owner, id) {
  const known = state.campaigns.find((one) => one.campaign.id === campaign)?.[list].find((one) => one.id === owner);
  const picture = list === 'factions' ? known?.icon === id : known && mayRead(known) && known.pictures?.find((one) => one.id === id);
  if (id === 'sample-ice') return picture && `${BASE}pictures/ice.webp`;
  const file = picture && await withPictures((files) => files.get(id)).catch(() => undefined);
  return file && URL.createObjectURL(file);
}
// Pictures do not go through `fetch`, so this gives them the address that works here.
HTMLImageElement.prototype.setAttribute = function setAttribute(name, value) {
  const asked = name === 'src' && value.match(/^\/api\/campaigns\/([^/]+)\/(lore|factions)\/([^/]+)\/(?:pictures|icons)\/([^/]+)$/);
  if (!asked) { Element.prototype.setAttribute.call(this, name, value); return; }
  findPicture(...asked.slice(1)).then((address) => { if (address) this.src = address; });
};

const mayRead = (one) => one.visibility === 'public' || [one.author_id, one.shared_with_id].includes(user.id);

/** What the server does with stories. A link to a hidden one is left out without a word. */
function stories(method, one, id, body, search) {
  const readable = one.lore.filter(mayRead);
  const seen = (entry) => entry.links.filter((link) => link.kind !== 'entry' || readable.some((other) => other.id === link.id));
  const whole = (entry) => ({ ...entry, links: asText(seen(entry)), holders: asText(entry.holders), pictures: asText(entry.pictures) });
  const known = readable.find((other) => other.id === id);
  if (id && !known) return refuse(404, 'not_found', 'There is nothing at this address.');
  if (method === 'GET' && id) return answer(200, whole(known));
  if (method === 'GET') {
    const words = search.toLowerCase().split(/\s+/).filter(Boolean);
    const found = readable.filter(({ title, body }) => words.every((word) => `${title}\n${body}`.toLowerCase().includes(word)));
    found.sort((a, b) => b.updated_at - a.updated_at);
    return answer(200, found.map((entry) => {
      const { body: text, campaign_id, shared_with_id, holders, pictures, ...rest } = whole(entry);
      return { ...rest, opening: text.slice(0, 160) };
    }));
  }
  if (method === 'DELETE') {
    one.lore = one.lore.filter((other) => other !== known);
    return answer(204);
  }
  const { seen_at, ...edit } = body;
  Object.assign(edit, { title: edit.title.trim(), body: edit.body.trim() });
  edit.holders = edit.kind === 'relic' ? edit.holders.toSorted((a, b) => a.since - b.since) : [];
  if (!edit.title) return refuse(400, 'invalid', 'The title is missing.');
  if (!edit.body) return refuse(400, 'invalid', 'The text is missing.');
  if (known) {
    const hidden = known.links.filter((link) => !seen(known).includes(link));
    Object.assign(known, edit, { links: [...hidden, ...edit.links], updated_at: now() });
    return answer(204);
  }
  const entry = { id: `story-${random()}`, campaign_id: one.campaign.id, author_id: user.id, created_at: now(), updated_at: now(), ...edit };
  one.lore.push(entry);
  return answer(200, whole(entry));
}

// The terrain that Mimir starts with, and one sample mission. Changes stay on this device.
const KEPT = `${KEY}-table`;
const item = (id, name, content) => ({ id, name, content: JSON.stringify(content), revision: 1, created_at: 0, updated_at: 0 });
const startTable = () => ({
  terrain: [["bunker", "Bunker", {"origin": "Kill Team: Armageddon", "count": 2, "shape": {"kind": "rectangle"}, "size": {"width": 600, "depth": 400, "height": 300}, "is_measured": false}], ["large-ruin", "Large ruin", {"origin": "Kill Team: Armageddon", "count": 1, "shape": {"kind": "l_shape", "wall": 100}, "size": {"width": 800, "depth": 600, "height": 500}, "is_measured": false}], ["small-ruin", "Small ruin", {"origin": "Kill Team: Armageddon", "count": 2, "shape": {"kind": "l_shape", "wall": 100}, "size": {"width": 400, "depth": 400, "height": 300}, "is_measured": false}], ["heavy-wreck", "Heavy wreck", {"origin": "Kill Team: Armageddon", "count": 3, "shape": {"kind": "rectangle"}, "size": {"width": 400, "depth": 200, "height": 200}, "is_measured": false}], ["light-wreck", "Light wreck", {"origin": "Kill Team: Armageddon", "count": 3, "shape": {"kind": "rectangle"}, "size": {"width": 300, "depth": 200, "height": 100}, "is_measured": false}], ["light-debris", "Light debris", {"origin": "Kill Team: Armageddon", "count": 4, "shape": {"kind": "circle"}, "size": {"width": 200, "depth": 200, "height": 100}, "is_measured": false}], ["hab-bunker", "STC Hab-Bunker", {"origin": "Ultimate Starter Set, 2023", "count": 1, "shape": {"kind": "rectangle"}, "size": {"width": 600, "depth": 500, "height": 400}, "is_measured": false}], ["stockade", "Stockade", {"origin": "Ultimate Starter Set, 2023", "count": 8, "shape": {"kind": "rectangle"}, "size": {"width": 500, "depth": 100, "height": 200}, "is_measured": false}]].map((one) => item(...one)),
  missions: [item('sample', 'Sample: the last lamp', {
    kind: 'rescue',
    layout: {
      width: 3000, depth: 2200,
      pieces: [['bunker', 1500, 1100, 30], ['large-ruin', 850, 500, 0], ['small-ruin', 2250, 1700, 180], ['heavy-wreck', 2100, 450, 60], ['light-debris', 1000, 1650, 0], ['stockade', 1650, 1900, 0]]
        .map(([terrain_id, x, y, turn]) => ({ terrain_id, x, y, turn })),
      zones: [{ side: 'a', x: 150, y: 1100, width: 300, depth: 2200 }, { side: 'b', x: 2850, y: 1100, width: 300, depth: 2200 }],
      objectives: [{ x: 1500, y: 450 }, { x: 700, y: 1200 }, { x: 2350, y: 1050 }],
    },
    terms: {
      killzone: 'A sample market at night', turns: 4, briefing: 'Sample text: one lamp still burns here, and both sides want to carry it home.',
      scoring: 'Sample text: one point for each objective you hold when a turn ends.', twists: 'Sample twist: the last lamp goes out in turn 3.', events: '',
      consequences: 'Sample text: the winner writes where the lamp goes next.',
    },
  })],
  changes: [],
});
let table;
try { table = JSON.parse(localStorage.getItem(KEPT)); } catch { /* Then it only lasts until the page closes. */ }
table ??= startTable();
// One of the sample games was played with the sample mission.
const remembered = state.campaigns.find((one) => one.campaign.id === 'war')?.battles.find((one) => one.id === 'game-5');
if (remembered && remembered.mission_name === undefined) Object.assign(remembered, withMission(played('sample', startTable())));
const keepTable = () => { try { localStorage.setItem(KEPT, JSON.stringify(table)); } catch { /* As above. */ } };

/** What the server does with terrain and missions. */
function library(method, list, [id, part, action], body) {
  const find = (id) => table[list].find((one) => one.id === id);
  const usedBy = (id) => table.missions.find((one) => JSON.parse(one.content).layout?.pieces?.some((piece) => piece.terrain_id === id));
  const change = (old, now_, undoes = false) => {
    const at = table[list].findIndex((one) => one.id === (old ?? now_).id);
    if (at < 0) table[list].push(now_);
    else table[list].splice(at, 1, ...(now_ ? [now_] : []));
    table.changes.unshift({ id: random(), list, old, now: now_, made_at: now(), is_undo: undoes, player: user.name });
    table.changes.length = Math.min(table.changes.length, 60);
    keepTable();
  };
  if (id === 'changes' && method === 'GET') {
    return answer(200, table.changes.filter((one) => one.list === list).slice(0, 20).map((one) => ({
      id: one.id, player: one.player ?? 'You', made_at: one.made_at, name: (one.now ?? one.old).name, is_undo: one.is_undo, action: !one.old ? 'added' : one.now ? 'edited' : 'removed',
    })));
  }
  if (id === 'changes') {
    const { old, now: then } = table.changes.find((one) => one.id === part);
    const current = find((then ?? old).id) ?? null;
    const said = (one) => one && `${one.name}${one.content}`;
    if (said(current) !== said(then)) return refuse(409, 'conflict', 'This was changed again later. Undo the later change first.');
    if (!old && list === 'terrain' && usedBy(then.id)) return refuse(409, 'conflict', `The mission “${usedBy(then.id).name}” uses this piece. Take it off that board first.`);
    change(current, old && { ...old, revision: (current ?? old).revision + 1 }, true);
    return answer(204);
  }
  if (!id && method === 'GET') {
    return answer(200, list === 'terrain' ? table.terrain : table.missions.map((one) => {
      const { kind = null, layout } = JSON.parse(one.content);
      return { id: one.id, name: one.name, kind, pieces: layout?.pieces?.length ?? 0 };
    }));
  }
  const one = id && find(id);
  if (id && !one) return refuse(404, 'not_found', 'There is nothing at this address.');
  if (method === 'GET') return answer(200, one);
  if (method === 'DELETE') {
    const mission = list === 'terrain' && usedBy(id);
    if (mission) return refuse(409, 'conflict', `The mission “${mission.name}” uses this piece. Take it off that board first.`);
    if (state.campaigns.some((other) => other.next_games.some((game) => game.mission_id === id))) return refuse(409, 'conflict', 'A planned game still uses this mission. It may be in a campaign of friends.');
    change(one, null);
    return answer(204);
  }
  if (one && body.revision !== one.revision) return refuse(409, 'conflict', 'Someone else changed this in the meantime. Look at it again before you change it.');
  if (one && list === 'terrain' && !body.content.size && usedBy(id)) return refuse(409, 'conflict', `The mission “${usedBy(id).name}” uses this piece. Take it off that board first.`);
  const saved = { ...item(id ?? random(), body.name.trim(), body.content), revision: (one?.revision ?? 0) + 1 };
  change(one ?? null, saved);
  return answer(200, saved);
}

const aboutWar = ({ war, campaign, joined }) => ({ war, players: PLAYERS, campaigns: [{ campaign, joined }] });

function wars(method, id, part, item, body) {
  if (!id) {
    if (method === 'GET') return answer(200, state.campaigns.map(aboutWar));
    const [war, name] = [body.name.trim(), body.campaign.name.trim()];
    if (!war || !name) return refuse(400, 'invalid', 'The War needs a name, and so does its first campaign.');
    state.campaigns.push(newCampaign(random(), name, body.campaign.description ?? '', war, [user.id]));
    return answer(200, state.campaigns.at(-1).campaign);
  }
  const one = state.campaigns.find((other) => other.war.id === id);
  if (!one) return refuse(404, 'not_found', 'There is nothing here.');
  switch (`${method} ${part ?? ''}`) {
    case 'GET ': return answer(200, aboutWar(one));
    case 'PATCH ':
      if (!body.name.trim()) return refuse(400, 'invalid', 'The name needs 1 to 100 letters.');
      one.war.name = body.name.trim();
      return answer(204);
    case 'GET invites': return answer(200, one.invites);
    case 'POST invites': {
      const hint = `SAMPLE${one.invites.length + 1}`;
      const expires_at = now() + 30 * day;
      one.invites.push({ id: hint, hint, created_by: user.name, expires_at });
      return answer(200, { code: `${hint}-DOES-NOT-WORK`, expires_at });
    }
    case 'DELETE invites':
      one.invites = one.invites.filter((invite) => invite.id !== item);
      return answer(204);
  }
  return refuse(404, 'not_found', 'There is nothing here.');
}

function respond(method, [top, id, part, item, more], body, search) {
  if (top === 'me') return as === 'out' ? refuse(401, 'signed_out', 'Sign in to continue.') : answer(200, user);
  if (top === 'auth') { become('out'); return answer(204); }
  if (top === 'join') return refuse(400, 'invalid', 'Codes do not work in the prototype, because it has no server.');
  if (top === 'sheets') return aboutSheets(method, [id, part, item], body);
  if (top === 'terrain' || top === 'missions') return library(method, top, [id, part, item], body);
  if (top === 'wars') return wars(method, id, part, item, body);
  if (top !== 'campaigns') return refuse(404, 'not_found', 'There is nothing here.');
  const one = state.campaigns.find((other) => other.campaign.id === id);
  if (!one) return refuse(404, 'not_found', 'There is no such campaign.');
  if (method === 'POST' && part === 'join') {
    if (!one.joined.includes(user.id)) one.joined.push(user.id);
    return answer(204);
  }
  if (method !== 'GET' && !one.joined.includes(user.id)) return refuse(403, 'forbidden', 'Join the campaign first to take part in it.');
  if (part === 'lore') return stories(method, one, item, body, search);
  if (part === 'galaxy') return galaxy(method, one, item, body);
  if (part === 'next-games') return nextGames(method, one, item, more, body);
  if (part === 'battles') return battles(method, one, item, more, body);
  if (part === 'factions') return aboutFactions(method, one, item, body);
  if (part === 'teams' && more === 'sheet') return chooseSheet(method, one, teamOf(one, item), body);
  if (part === 'teams' && more === 'operatives') return people(method, one, 'operatives', undefined, { ...body, team_id: item });
  if (part === 'teams' || part === 'operatives') return people(method, one, part, item, body);
  switch (`${method} ${part ?? ''}`) {
    case 'GET ': {
      const { campaign, factions, teams, operatives, next_games, battles } = one;
      return answer(200, { campaign, players: PLAYERS.filter((player) => one.joined.includes(player.id)), war_players: PLAYERS, factions, teams, operatives, next_games, battles: battles.map(listed) });
    }
    case 'PATCH ':
      for (const key of ['name', 'description']) if (body[key] != null) one.campaign[key] = body[key];
      return answer(204);
    case 'GET changes': return answer(200, []);
  }
  return refuse(404, 'not_found', 'There is nothing here.');
}

const realFetch = window.fetch.bind(window);
window.fetch = async (input, init) => {
  const request = input instanceof Request ? input : undefined;
  const url = new URL(request?.url ?? input, location.origin);
  if (!url.pathname.startsWith('/api/')) return realFetch(input, init);
  if (/^\/api\/campaigns\/[^/]+\/pictures$/.test(url.pathname)) return addPicture(await request.blob());
  const text = request ? await request.text() : init?.body;
  const method = request?.method ?? init?.method ?? 'GET';
  const response = respond(method, url.pathname.slice(5).split('/'), text ? JSON.parse(text) : {}, url.searchParams.get('search') ?? '');
  if (method !== 'GET') save();
  return response;
};

/** Goes on as another player, or signed out. */
function become(who) {
  save();
  try { storage.setItem(`${KEY}-as`, who); } catch { /* Then it stays the same player. */ }
  forgetPage();
}

// There is no Discord here, so the way in leads straight to the sample player.
document.addEventListener('submit', (event) => {
  if (!event.target.action.endsWith('/api/auth/discord')) return;
  event.preventDefault();
  become('you');
  location.reload();
}, true);

// In the frame of view.html, the app is as sharp as the screen can show it, and no sharper.
const framed = window.name === 'mimir-view';
if (framed) Object.defineProperty(window, 'devicePixelRatio', { get: () => Math.max(1, parent.devicePixelRatio * (parent.shownAt ?? 1)) });

/** A page that nobody has seen yet starts with the one that comes with the prototype. */
if (as !== 'out' && user.id !== 'you') window.firstPage = '';
else if (as !== 'out') {
  const { page, planet } = window.firstOfAll;
  window.firstPage = page.replaceAll('{base}/', BASE);
  window.firstPlanet = { planet, picture: `${BASE}first-planet.webp` };
}

const addBar = () => {
  const bar = document.createElement('aside');
  bar.id = 'prototype';
  bar.setAttribute('aria-label', 'Prototype');
  bar.innerHTML = `
    <b>Sample data</b>
    <label>As <select><option value="you">You</option><option value="A">Sample friend A</option><option value="B">Sample friend B</option><option value="out">Signed out</option></select></label>
    <a target="_self" ${framed ? 'hidden' : ''}></a>
    <button type="button">Start over</button>`;
  document.body.prepend(bar);

  const choice = bar.querySelector('select');
  choice.value = as === 'out' ? 'out' : user.id;
  choice.closest('label').hidden = !storage;
  choice.addEventListener('change', () => { become(choice.value); location.reload(); });

  // On a phone it leads to the view of a computer, and the other way round.
  const other = bar.querySelector('a');
  const size = innerWidth <= 760 ? 'computer' : 'phone';
  other.textContent = `See it on a ${size}`;
  other.href = `${BASE}view.html`;
  other.addEventListener('click', () => { other.href = `${BASE}view.html?on=${size}#${location.pathname}${location.search}`; });

  const again = bar.querySelector('button');
  let sure = false;
  again.addEventListener('click', () => {
    if (!sure) {
      sure = true;
      again.textContent = 'Really?';
      setTimeout(() => { sure = false; again.textContent = 'Start over'; }, 4000);
      return;
    }
    for (const kept of [KEY, `${KEY}-as`, KEPT]) try { storage.removeItem(kept); } catch { /* Nothing was kept. */ }
    forgetPage();
    forgetPictures().then(() => { location.href = BASE; });
  });
};
// Before the app, so that nothing moves when it is there.
new MutationObserver((_, waiting) => {
  if (!document.body) return;
  waiting.disconnect();
  addBar();
}).observe(document.documentElement, { childList: true });
}
