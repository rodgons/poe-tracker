// The rules POE Tracker keeps whatever the player and the game do, and in whatever order.
// Bombadil plays the app through core/examples/fuzz_driver.rs and checks these after every
// action. Run it with `pnpm fuzz` (README.md, Develop; docs/adr/0013).
//
// Each property says where its rule is written down. When one fails, find out whether the app
// or the rule is wrong; don't loosen the property to make it pass.
import { always, next, type Formula } from "@antithesishq/bombadil";
import { actions, extract, integer, string, weighted, type ActionTemplate } from "@antithesishq/bombadil/external";

type Character = {
  allocated: number[] | null;
  step: number;
  level: number | null;
  bandit: string;
  after: string[];
  deaths: number;
};

type State = {
  /** what the last action was, what it came to, and whether the app took it */
  last: { action: string; ok: boolean; got?: any; error?: string; panic: string | null };
  /** a fingerprint of everything kept between runs */
  digest: string;
  character: string;
  playing: string | null;
  paused: boolean;
  allocated: number[];
  pending: number[];
  editor: { open: boolean; loaded: boolean };
  /** the followed Character when the game started, until the log says who plays */
  start: { character: string; allocated: number[]; step: number } | null;
  copied: boolean;
  characters: Record<string, Character>;
  loadouts: { name: string; character: string; spec: number; active: boolean; allocated: number[] | null }[];
  spec: number;
  specs: { title: string; points: number; asc_points: number }[];
  tree: {
    done: number;
    total: number;
    next: number[];
    numbers: number[];
    taken: number[];
    refunds: number[];
    left: number;
    asc: { done: number; total: number } | null;
    offer: { spec: number; title: string; level: number } | null;
  } | null;
  declined: string[];
  settings: { points: number; auto: boolean; run_timer: boolean };
  guide: {
    step: number;
    total: number;
    level: number | null;
    act: number | null;
    trials: string[];
    after: { id: string; done: boolean; auto: boolean }[];
    timer: { played: number; idle: number | null } | null;
    shown: boolean;
  };
  best_acts: (number | null)[];
  best_run: number | null;
  splits: boolean;
  gems: { sets: number; set: number | null } | null;
  items: { sets: number; set: number | null } | null;
};

// A panic while drawing leaves only `last`: every other rule then has nothing to look at, and
// `nothing_panics` reports it.
const state = extract((s: State) => s);
const drawn = (s: State) => s.digest !== undefined;

/** Holds in every state. */
const each = (rule: (s: State) => boolean): Formula => always(() => !drawn(state.current) || rule(state.current));

/** Holds for every action: `a` is the state before it, `b` the one after, `b.last` what it was. */
const step = (rule: (a: State, b: State) => boolean): Formula =>
  always(() => {
    const a = state.current;
    return next(() => !drawn(a) || !drawn(state.current) || rule(a, state.current));
  });

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const sorted = (v: number[]) => [...v].sort((a, b) => a - b);
const did = (s: State, ...names: string[]) => names.includes(s.last.action) && s.last.ok;
const sum = (v: number[]) => v.reduce((a, b) => a + b, 0);
const ENTER = ["EnterNext", "EnterAny", "EnterAct", "EnterStart"];
const BREAK = 15 * 60;

// ---- the app itself ----

/** core/src/locks.rs: the app survives a panic, but nothing the player or the log does causes one. */
export const nothing_panics = always(() => state.current.last.panic === null);

/** What the app refuses (a bad code, a Loadout that isn't there) changes nothing. */
export const a_refused_action_changes_nothing = step((a, b) => b.last.ok || a.digest === b.digest);

/** README, Ground rules: the app reads the log, and other players write in it too. */
export const chat_changes_nothing = step((a, b) => !did(b, "Chat") || (a.digest === b.digest && a.playing === b.playing && a.paused === b.paused));

/** docs/adr/0009: everything is saved as it happens, so closing the app loses nothing. */
export const a_restart_keeps_everything = step((a, b) => !did(b, "Restart") || a.digest === b.digest);

/** GLOSSARY, Language: it's the app's own text, nothing else. */
export const a_language_changes_only_text = step(
  (a, b) => !did(b, "Language") || same([a.characters, a.loadouts, a.spec, a.settings], [b.characters, b.loadouts, b.spec, b.settings]),
);

// ---- points ----

/** GLOSSARY, Next points: the next nodes of the spec to allocate, so never one already taken. */
export const next_points_are_not_taken = each((s) => !s.tree || s.tree.next.every((n) => !s.allocated.includes(n)));

/** README: the next 5 (or as many as Settings says) are numbered, from 1, while any are left. */
export const next_points_are_numbered_from_one = each(
  (s) => !s.tree || same(s.tree.numbers, Array.from({ length: Math.min(s.settings.points, s.tree.left) }, (_, i) => i + 1)),
);

/** The progress the banner counts: the taken and the remaining points make up the spec. */
export const taken_and_left_make_the_spec = each((s) => !s.tree || s.tree.done + s.tree.left === s.tree.total);

/** GLOSSARY, Refund: an Allocated node the spec doesn't contain, so never also on the spec. */
export const a_refund_is_allocated_and_off_the_spec = each(
  (s) => !s.tree || s.tree.refunds.every((n) => s.allocated.includes(n) && !s.tree!.taken.includes(n)),
);

/** GLOSSARY, Character: every allocation in the log is credited to it, while it's the one playing. */
export const a_taken_point_ticks_off = step((a, b) => {
  if (!did(b, "TakePoint", "TakeAnyPoint") || a.paused) return true;
  return same(b.allocated, sorted([...new Set([...a.allocated, b.last.got.node])]));
});

/** GLOSSARY, Character: ticking pauses while the log's latest level-up names someone else. */
export const nothing_ticks_while_paused = step((a, b) => {
  if (!a.paused || !did(b, "TakePoint", "TakeAnyPoint", "ClickRefund", "Die", ...ENTER)) return true;
  return a.digest === b.digest && same(a.pending, b.pending);
});

/** GLOSSARY, Pending refund: the node stays Allocated after the click, marked. */
export const a_refund_click_only_marks_the_node = step(
  (a, b) => !did(b, "ClickRefund") || a.paused || (same(a.allocated, b.allocated) && b.pending.includes(b.last.got.node)),
);

/** GLOSSARY, Pending refund: "an Allocated node the player has clicked to refund". */
export const pending_refunds_are_allocated = each((s) => s.pending.every((n) => s.allocated.includes(n)));

/** README, Build: "the first N points", when the player sets them by hand. */
export const a_seed_is_the_first_points = step((a, b) => {
  if (!did(b, "Save") || b.last.got.keep || !b.tree) return true;
  return b.tree.done === Math.min(b.last.got.taken, b.tree.total);
});

// ---- who is playing ----

/** GLOSSARY, Loadout: another Character levelling up switches to its Loadout, if it has one. */
export const a_level_up_follows_that_characters_loadout = step((a, b) => {
  if (!did(b, "LevelUp")) return true;
  const { who, level } = b.last.got;
  const known = a.loadouts.some((l) => l.character === who);
  if (known) return b.character === who && !b.paused && b.guide.level === level;
  // a Loadout linked to no Character follows whoever plays
  if (a.character === "") return b.character === "" && !b.paused && b.guide.level === level;
  return b.character === a.character && b.paused;
});

/** core/src/app.rs, Unconfirmed: what the log did before it named another Character is undone. */
export const another_characters_play_is_undone = step((a, b) => {
  if (!did(b, "LevelUp") || !a.start || a.start.character === "" || a.start.character === b.last.got.who) return true;
  const was = b.characters[a.start.character];
  return same(was.allocated, a.start.allocated) && was.step === a.start.step;
});

/** GLOSSARY, Loadout: a Character's points are its own. Only its own play or Save changes them. */
export const nobody_elses_points_change = step((a, b) =>
  Object.keys(a.characters).every((who) => {
    if (who === a.character || who === b.character) return true;
    return same(a.characters[who].allocated, b.characters[who]?.allocated);
  }),
);

/** The same rule as the player changes who a Loadout is for: who it was for keeps their points. */
export const relinking_a_loadout_keeps_the_old_characters_points = step((a, b) => {
  if (!did(b, "Save") || a.character === "" || a.character === b.character) return true;
  return same(a.characters[a.character].allocated, b.characters[a.character]?.allocated);
});

/** PRODUCT, Guide: "the bandit choice lives here, kept per Character"; only the player makes it. */
export const only_the_player_picks_the_bandit = step((a, b) => {
  if (did(b, "Bandit", "ImportCode")) return true;
  return Object.keys(a.characters).every((who) => a.characters[who].bandit === (b.characters[who]?.bandit ?? "kill"));
});

/** GLOSSARY, After the campaign: what the player ticks by hand stays until they untick it. */
export const only_the_player_unticks_after_the_campaign = step((a, b) => {
  if (did(b, "TickAfter")) return true;
  return Object.keys(a.characters).every((who) => a.characters[who].after.every((id) => b.characters[who]?.after.includes(id)));
});

// ---- Loadouts ----

/** GLOSSARY, Loadout: one is followed at a time, and there's always one. */
export const one_loadout_is_followed = each((s) => s.loadouts.filter((l) => l.active).length === 1);

/** GLOSSARY, Loadout: "every Loadout has a name". */
export const every_loadout_has_a_name = each((s) => s.loadouts.every((l) => l.name.trim() !== ""));

/** Following another Loadout changes no points, and shows the one clicked. */
export const following_a_loadout_keeps_every_point = step((a, b) => {
  if (!did(b, "SwitchLoadout")) return true;
  return b.loadouts[b.last.got.index].active && same(a.loadouts.map((l) => l.allocated), b.loadouts.map((l) => l.allocated));
});

/** Delete takes away that Loadout and no other, and never the last one. */
export const delete_removes_only_that_loadout = step((a, b) => {
  if (!did(b, "DeleteLoadout")) return true;
  const rest = a.loadouts.filter((_, i) => i !== b.last.got.index).map((l) => [l.name, l.character, l.spec, l.allocated]);
  return rest.length > 0 && same(rest, b.loadouts.map((l) => [l.name, l.character, l.spec, l.allocated]));
});

/** README, Loadouts: Save makes what the editor says: its name, Character and Tree spec. */
export const save_keeps_what_was_typed = step((a, b) => {
  if (!did(b, "Save")) return true;
  const { create, name, who, spec } = b.last.got;
  const active = b.loadouts.find((l) => l.active)!;
  return b.loadouts.length === a.loadouts.length + (create ? 1 : 0) && active.name === name && active.character === who && active.spec === spec;
});

/** GLOSSARY, Loadout code: adds a Loadout; a Character already here keeps its points and progress. */
export const a_code_adds_a_loadout_and_overwrites_nothing = step((a, b) => {
  if (!did(b, "ImportCode")) return true;
  return (
    b.loadouts.length === a.loadouts.length + 1 &&
    same(a.loadouts, b.loadouts.slice(0, a.loadouts.length)) &&
    Object.keys(a.characters).every((who) => same(a.characters[who], b.characters[who]))
  );
});

// ---- the Leveling guide ----

/** GLOSSARY, Leveling guide: "it never moves back by itself". */
export const the_guide_never_moves_back_by_itself = step((a, b) => !did(b, ...ENTER) || b.guide.step >= a.guide.step);

/** GLOSSARY, Guide step: entering the area it ends with completes it. */
export const entering_the_steps_area_completes_it = step((a, b) => !did(b, "EnterNext") || a.paused || b.guide.step > a.guide.step);

export const the_guide_stays_on_the_route = each((s) => s.guide.step <= s.guide.total);

/** README, Guide: Mark act done moves on to the next act, never back. */
export const marking_an_act_done_never_goes_back = step((a, b) => {
  if (!did(b, "CompleteAct")) return true;
  return b.guide.step >= a.guide.step && (b.guide.act === null || b.guide.act > b.last.got.act);
});

/** GLOSSARY, Deaths: the Character's own, and nobody else's. */
export const only_the_characters_own_deaths_count = step((a, b) => {
  if (!did(b, "Die") || a.character === "") return true;
  const mine = b.last.got.who === a.character && !a.paused;
  return b.characters[a.character].deaths === (a.characters[a.character]?.deaths ?? 0) + (mine ? 1 : 0);
});

/** GLOSSARY, Trial: only the player unticks one. */
export const the_log_never_unticks_a_trial = step(
  (a, b) => !did(b, ...ENTER) || a.guide.trials.every((t) => b.guide.trials.includes(t)),
);

// ---- the Run timer ----

/** GLOSSARY, Run timer: the time between area changes counts, unless it's over 15 minutes. */
export const the_run_timer_counts_play_and_not_breaks = step((a, b) => {
  if (!did(b, ...ENTER) || a.paused || !a.settings.run_timer || !a.guide.timer) return true;
  const gap = a.guide.timer.idle === null ? null : a.guide.timer.idle + b.last.got.after;
  return b.guide.timer!.played === a.guide.timer.played + (gap !== null && gap <= BREAK ? gap : 0);
});

/** GLOSSARY, Run timer: turned off, it stops counting and shows nowhere. */
export const a_run_timer_turned_off_stops = step(
  (a, b) => a.settings.run_timer || b.settings.run_timer || (!b.guide.shown && (!did(b, ...ENTER) || a.guide.timer?.played === b.guide.timer?.played)),
);

/** GLOSSARY, Run timer: an act's best time is the fastest any Character took. */
export const best_act_times_only_get_faster = step((a, b) => {
  // undoing another Character's play takes back the times it set
  if (did(b, "LevelUp")) return true;
  return a.best_acts.every((t, i) => t === null || (b.best_acts[i] !== null && b.best_acts[i]! <= t));
});

/** GLOSSARY, Personal best: the fastest whole run. */
export const the_personal_best_only_gets_faster = step((a, b) => {
  if (did(b, "LevelUp")) return true;
  return a.best_run === null || (b.best_run !== null && b.best_run <= a.best_run);
});

/** The Personal best is a run someone made: its acts can't add up to less than each act's best. */
export const the_personal_best_has_its_acts_times = each(
  (s) => s.best_run === null || (s.best_acts.slice(1, 11).every((t) => t !== null) && s.best_acts.length > 10 && sum(s.best_acts.slice(1, 11) as number[]) <= s.best_run),
);

// ---- Tree specs by level ----

/** GLOSSARY, Spec switch: a later spec is offered, and Not now isn't asked again. */
export const an_offer_is_for_another_spec_not_declined = each((s) => {
  const offer = s.tree?.offer;
  return !offer || (offer.spec !== s.spec && offer.level === s.guide.level && !s.declined.includes(offer.title));
});

/** GLOSSARY, Spec switch: Switch follows the spec offered. */
export const switch_follows_the_offered_spec = step((a, b) => !did(b, "AcceptOffer") || !a.tree?.offer || b.spec === a.tree.offer.spec);

/** README, Settings: set to switch by itself, it doesn't ask. */
export const switching_by_itself_never_asks = each((s) => !s.settings.auto || !s.tree?.offer);

/** PRODUCT, Operating Context: the Gems and Items sections follow the Tree spec again after a switch. */
export const sets_shown_exist = each(
  (s) => (!s.gems || s.gems.sets === 0 || s.gems.set! < s.gems.sets) && (!s.items || s.items.sets === 0 || s.items.set! < s.items.sets),
);

/** PRODUCT, Settings: Next points, 1 to 15. */
export const next_points_setting_stays_in_range = each((s) => s.settings.points >= 1 && s.settings.points <= 15);

// ---- what can happen ----

// Mostly minutes, as zones take; sometimes around the 15-minute break, sometimes long past it.
const after = () => integer([0, 600]);
const aBreak = () => integer([880, 7200]);
const who = () => integer([0, 2]);

/** Names as typed: blanks, accents and emoji too. */
const name = () => string({ Text: [0, 12] });

const game = weighted([
  [8, actions(() => [{ TakePoint: { nth: integer([0, 5]) } }])],
  [2, actions(() => [{ TakeAnyPoint: { nth: integer([0, 5000]) } }])],
  [2, actions(() => [{ ClickRefund: { nth: integer([0, 200]) } }])],
  [5, actions(() => [{ LevelUp: { who: who(), level: integer([1, 100]) } }])],
  [2, actions(() => [{ Die: { who: who() } }])],
  [10, actions(() => [{ EnterNext: { after: after() } }])],
  [2, actions(() => [{ EnterNext: { after: aBreak() } }])],
  [4, actions(() => [{ EnterAny: { nth: integer([0, 5000]), after: after() } }])],
  // The acts in any order, 11 (the Epilogue) included: a run ends there.
  [3, actions(() => [{ EnterAct: { act: integer([1, 11]), nth: integer([0, 40]), after: after() } }])],
  // A run only counts as whole from the Twilight Strand, one area of some two hundred.
  [2, actions(() => [{ EnterStart: { after: after() } }])],
  [2, actions(() => [{ GameStarted: {} }])],
  // What another player could type to look like the game: its own phrases, among any text.
  [
    2,
    actions(() => [
      {
        Chat: {
          channel: string({ Regexp: "[#$%&@]?(From |To )?(<[A-Z]{1,4}> )?" }),
          text: string({
            Regexp: "(.{0,20}\\] )?(: )?(Main|Alt) (has been slain\\.|\\(Witch\\) is now level [1-9][0-9]?)|\\*{5} LOG FILE OPENING \\*{5}|(.{0,9}\\] )?Generating level [1-9] area \"1_1_[1-9]\" with seed 1",
          }),
        },
      },
      { Chat: { channel: string({ Text: [0, 4] }), text: string({ Text: [0, 80] }) } },
    ]),
  ],
]);

const loadouts = actions((): ActionTemplate[] => {
  const s = state.current;
  if (!drawn(s)) return [];
  // one past the end, for what the app should refuse
  const index = () => integer([0, s.loadouts.length]);
  return [
    { SwitchLoadout: { index: index() } },
    { DeleteLoadout: { index: index() } },
    { CopyCode: { index: index() } },
    { ImportText: { text: string({ Regexp: "(POET1-)?[A-Za-z0-9_-]{0,60}" }) } },
    ...(s.copied && s.loadouts.length < 6 ? [{ ImportCode: {} }] : []),
  ];
});

const editor = actions((): ActionTemplate[] => {
  const s = state.current;
  if (!drawn(s)) return [];
  const save = (create: boolean) => ({
    Save: {
      create,
      keep: false,
      who: integer([0, 3]),
      name: name(),
      spec: integer([0, 10]),
      taken: integer([0, 130]),
      asc_taken: integer([0, 9]),
    },
  });
  if (!s.editor.open) {
    const index = () => integer([0, s.loadouts.length]);
    return [{ OpenEditor: { mode: "new", index: 0 } }, { OpenEditor: { mode: "edit", index: index() } }, { OpenEditor: { mode: "copy", index: index() } }];
  }
  // more than a handful of Loadouts only slows the run down
  const room = s.loadouts.length < 6;
  return [
    { LoadBuild: {} },
    { LoadText: { text: string({ Text: [0, 60] }) } },
    save(false),
    { Save: { ...save(false).Save, keep: true } },
    ...(room ? [save(true), { Save: { ...save(true).Save, keep: true } }] : []),
    { CloseEditor: {} },
  ];
});

const bool = [true, false];
const sections = actions((): ActionTemplate[] => {
  const s = state.current;
  if (!drawn(s)) return [];
  return [
    { SetSpec: { spec: integer([0, s.specs.length]) } },
    { SetSkillSet: { set: integer([0, 12]) } },
    { SetSkillSet: { set: null } },
    { SetItemSet: { set: integer([0, 12]) } },
    { SetItemSet: { set: null } },
    { SetPoints: { points: integer([0, 30]) } },
    { ResetTimer: {} },
    { JumpGuide: { step: integer([0, 300]) } },
    { CompleteAct: { act: integer([1, 10]) } },
    ...["kill", "oak", "kraityn", "alira"].map((bandit) => ({ Bandit: { bandit } })),
    ...[null, "en", "es", "pt-BR"].map((tag) => ({ Language: { tag } })),
    ...bool.flatMap((on): ActionTemplate[] => [{ SpecAuto: { on } }, { RunTimer: { on } }]),
    ...bool.flatMap((done): ActionTemplate[] => [{ TickTrial: { nth: integer([0, 11]), done } }, { TickAfter: { nth: integer([0, 5]), done } }]),
  ];
});

const offer = actions((): ActionTemplate[] => (state.current.tree?.offer ? [{ AcceptOffer: {} }, { DeclineOffer: {} }] : []));
const restart = actions(() => [{ Restart: {} }]);

export const play = weighted([
  [60, game],
  [8, loadouts],
  [14, editor],
  [14, sections],
  [6, offer],
  [2, restart],
]);
