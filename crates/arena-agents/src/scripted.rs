//! A rule-following bot driven by the hints a content pack gives for each unit.

use crate::{Policy, StagingView};
use arena_content::AiScript;
use arena_kernel::{
    Center, Command, Ctx, Effect, EntityId, EntityKind, Filter, Illegal, PerkId, Target,
    TargetKind, Vec2, World,
};
use std::collections::BTreeMap;

/// How far a kiting unit backs off between attacks.
const KITE_STEP: f64 = 150.0;
/// How far a retreating unit moves per decision.
const RETREAT_STEP: f64 = 300.0;
/// Extra clearance a dodge leaves beyond the projectile's edge.
const DODGE_MARGIN: f64 = 40.0;

/// Which tactics the bot uses on top of its rule list. Each can be switched
/// off, so older results stay reproducible and each tactic can be measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tactics {
    /// Whole team attacks the same, weakest reachable enemy instead of each
    /// unit attacking its nearest one.
    pub focus_fire: bool,
    /// Back off towards allies below this share of health while losing the
    /// trade. Zero turns retreating off.
    pub retreat_below: f64,
    /// Step out of the path of enemy projectiles that fly in a straight line.
    pub dodge: bool,
    /// Aim point-targeted abilities where the enemy will be, not where it is.
    pub lead: bool,
    /// Projectiles arriving sooner than this (seconds) are not dodged.
    pub reaction_s: f64,
}

impl Tactics {
    /// The original bot: nearest target, no retreat, no dodging, no leading.
    pub const BASIC: Tactics = Tactics {
        focus_fire: false,
        retreat_below: 0.0,
        dodge: false,
        lead: false,
        reaction_s: 0.0,
    };

    /// All tactics on. The default.
    pub const SMART: Tactics = Tactics {
        focus_fire: true,
        retreat_below: 0.25,
        dodge: true,
        lead: true,
        reaction_s: 0.2,
    };
}

impl Default for Tactics {
    fn default() -> Tactics {
        Tactics::SMART
    }
}

/// Each decision: dodge an incoming projectile if one will hit; retreat if
/// low and losing; otherwise pick a target, use the first rule whose
/// condition holds and whose action is legal, otherwise attack, otherwise
/// close in.
pub struct Scripted {
    script: AiScript,
    tactics: Tactics,
    /// Last seen position of each unit and when, to estimate velocity.
    seen: BTreeMap<EntityId, (f64, Vec2)>,
    /// Velocity estimates from the last two sightings.
    velocity: BTreeMap<EntityId, Vec2>,
    retreating: bool,
}

impl Scripted {
    pub fn new(script: AiScript) -> Scripted {
        Scripted::with_tactics(script, Tactics::default())
    }

    pub fn with_tactics(script: AiScript, tactics: Tactics) -> Scripted {
        Scripted {
            script,
            tactics,
            seen: BTreeMap::new(),
            velocity: BTreeMap::new(),
            retreating: false,
        }
    }

    fn enemies(w: &World, me: EntityId) -> Vec<EntityId> {
        w.units()
            .filter(|u| w.hostile(me, u.id) && w.ruleset.targetable(w, me, u.id))
            .map(|u| u.id)
            .collect()
    }

    /// Living teammates that act (structures are left out), the unit itself included.
    fn allies(w: &World, me: EntityId) -> Vec<EntityId> {
        w.units()
            .filter(|u| u.alive && !u.slots.is_empty() && !w.hostile(me, u.id))
            .map(|u| u.id)
            .collect()
    }

    fn nearest(w: &World, from: Vec2, among: &[EntityId]) -> Option<EntityId> {
        among.iter().copied().min_by(|a, b| {
            let da = w.ent(*a).map_or(f64::MAX, |e| e.pos.dist(from));
            let db = w.ent(*b).map_or(f64::MAX, |e| e.pos.dist(from));
            da.total_cmp(&db).then(a.cmp(b))
        })
    }

    /// The enemy the whole team should attack: low health counts most, then
    /// closeness to the team's centre. Every teammate computes the same
    /// answer, so they focus the same unit. Structures come last.
    fn focus_target(w: &World, me: EntityId, enemies: &[EntityId]) -> Option<EntityId> {
        let allies = Self::allies(w, me);
        let centre = if allies.is_empty() {
            w.ent(me)?.pos
        } else {
            let sum = allies
                .iter()
                .filter_map(|a| w.ent(*a))
                .fold(Vec2::new(0.0, 0.0), |s, e| s.add(e.pos));
            sum.scale(1.0 / allies.len() as f64)
        };
        let score = |id: EntityId| {
            let Some(e) = w.ent(id) else { return f64::MAX };
            let structure = if e.slots.is_empty() { 10.0 } else { 0.0 };
            w.ruleset.vitality(w, id) + e.pos.dist(centre) / 1500.0 + structure
        };
        enemies
            .iter()
            .copied()
            .min_by(|a, b| score(*a).total_cmp(&score(*b)).then(a.cmp(b)))
    }

    /// Updates position memory and velocity estimates for every unit.
    fn observe(&mut self, w: &World) {
        let now = w.now.secs();
        for u in w.units() {
            if let Some((t, p)) = self.seen.get(&u.id) {
                let dt = now - t;
                if dt > 0.0 {
                    let v = u.pos.sub(*p).scale(1.0 / dt);
                    // A jump (respawn, blink) is not movement.
                    let v = if v.len() > 2000.0 {
                        Vec2::new(0.0, 0.0)
                    } else {
                        v
                    };
                    self.velocity.insert(u.id, v);
                }
            }
            self.seen.insert(u.id, (now, u.pos));
        }
    }

    /// A move that takes the unit out of the path of a straight-flying enemy
    /// projectile that would otherwise hit it, if one is coming and there is
    /// still time to react.
    fn dodge(&self, w: &World, me: EntityId) -> Option<Command> {
        let e = w.ent(me)?;
        let mut threat: Option<(f64, Vec2)> = None;
        for p in w
            .entities
            .values()
            .filter(|p| p.kind == EntityKind::Projectile)
        {
            let Some(proj) = &p.projectile else { continue };
            if proj.homing.is_some() || proj.filter == Filter::Ally || !w.hostile(me, p.id) {
                continue;
            }
            let rel = e.pos.sub(p.pos);
            let along = rel.dot(proj.dir);
            if along <= 0.0 || along > proj.remaining + e.radius {
                continue;
            }
            let lateral = rel.x * proj.dir.y - rel.y * proj.dir.x;
            if lateral.abs() >= p.radius + e.radius {
                continue;
            }
            let eta = along / proj.speed.max(1.0);
            if eta < self.tactics.reaction_s {
                continue;
            }
            // Sidestep to whichever side the unit is already on.
            let side = if lateral >= 0.0 { 1.0 } else { -1.0 };
            let normal = Vec2::new(proj.dir.y, -proj.dir.x).scale(side);
            let needed = p.radius + e.radius - lateral.abs() + DODGE_MARGIN;
            if threat.is_none_or(|(t, _)| eta < t) {
                threat = Some((eta, normal.scale(needed)));
            }
        }
        // Telegraphed skillshots: an enemy winding up an action aimed at a
        // point. Step off the line it will fire along, or out of the circle
        // it will hit, before it lands.
        for caster in w.units().filter(|u| u.alive && w.hostile(me, u.id)) {
            let Some(run) = &caster.action else { continue };
            let Target::Point(aim) = run.target else {
                continue;
            };
            let def = w.defs.action(caster.slots[run.slot].action);
            let Some(list) = def.on_execute else { continue };
            let mut ctx = Ctx::new(caster.id);
            ctx.rank = caster.slots[run.slot].rank;
            ctx.point = Some(aim);
            let windup = run.ends_at.secs() - w.now.secs();
            for fx in &w.defs.effect_lists[list.idx()] {
                let (eta, step) = match fx {
                    Effect::Projectile {
                        speed,
                        radius,
                        range,
                        homing: false,
                        filter,
                        ..
                    } if *filter != Filter::Ally => {
                        let dir = aim.sub(caster.pos).normalized_or(Vec2::new(1.0, 0.0));
                        let reach = range.as_ref().map_or(f64::MAX, |r| w.eval(r, &ctx));
                        let rel = e.pos.sub(caster.pos);
                        let along = rel.dot(dir);
                        let lateral = rel.x * dir.y - rel.y * dir.x;
                        if along <= 0.0
                            || along > reach + e.radius
                            || lateral.abs() >= radius + e.radius
                        {
                            continue;
                        }
                        let side = if lateral >= 0.0 { 1.0 } else { -1.0 };
                        let normal = Vec2::new(dir.y, -dir.x).scale(side);
                        let needed = radius + e.radius - lateral.abs() + DODGE_MARGIN;
                        let eta = windup + along / w.eval(speed, &ctx).max(1.0);
                        (eta, normal.scale(needed))
                    }
                    Effect::Area {
                        center: Center::Point,
                        radius,
                        filter,
                        ..
                    } if *filter != Filter::Ally => {
                        let r = w.eval(radius, &ctx);
                        let gap = e.pos.dist(aim);
                        if gap >= r + e.radius {
                            continue;
                        }
                        let out = e.pos.sub(aim).normalized_or(Vec2::new(1.0, 0.0));
                        (windup, out.scale(r + e.radius - gap + DODGE_MARGIN))
                    }
                    _ => continue,
                };
                if eta >= self.tactics.reaction_s && threat.is_none_or(|(t, _)| eta < t) {
                    threat = Some((eta, step));
                }
            }
        }
        let (_, step) = threat?;
        let mut dest = e.pos.add(step);
        // Near a wall, dodge the other way.
        if dest.clamp(w.size).dist(dest) > 1.0 {
            dest = e.pos.sub(step);
        }
        Some(Command::MoveTo(dest.clamp(w.size)))
    }

    /// Where to aim a point-targeted action at `enemy`: its current position,
    /// or with leading, where it will be when the action lands.
    fn aim_point(&self, w: &World, me: EntityId, slot: usize, enemy: EntityId) -> Option<Vec2> {
        let target = w.ent(enemy)?;
        if !self.tactics.lead {
            return Some(target.pos);
        }
        let e = w.ent(me)?;
        let action = w.defs.action(e.slots[slot].action);
        let mut ctx = Ctx::new(me).with_target(enemy);
        ctx.rank = e.slots[slot].rank;
        let cast = w.eval(&action.cast_time, &ctx);
        let speed = action
            .on_execute
            .and_then(|list| {
                w.defs.effect_lists[list.idx()]
                    .iter()
                    .find_map(|fx| match fx {
                        Effect::Projectile {
                            speed,
                            homing: false,
                            ..
                        } => Some(w.eval(speed, &ctx)),
                        _ => None,
                    })
            })
            .filter(|s| *s > 0.0);
        let v = self
            .velocity
            .get(&enemy)
            .copied()
            .unwrap_or(Vec2::new(0.0, 0.0));
        // Two passes: the flight time depends on where the aim point is.
        let mut point = target.pos;
        for _ in 0..2 {
            let flight = speed.map_or(0.0, |s| e.pos.dist(point) / s);
            point = target.pos.add(v.scale(cast + flight));
        }
        Some(point.clamp(w.size))
    }

    /// The ally an ally-targeted action goes to: the most injured unit on the
    /// team (itself included) within the action's range, preferring a
    /// teammate over itself when they are equally hurt. Structures are skipped.
    fn ally(w: &World, me: EntityId, slot: usize) -> EntityId {
        let Some(e) = w.ent(me) else { return me };
        let mut ctx = Ctx::new(me);
        ctx.rank = e.slots[slot].rank;
        let range = w
            .defs
            .action(e.slots[slot].action)
            .range
            .as_ref()
            .map(|r| w.eval(r, &ctx));
        Self::allies(w, me)
            .into_iter()
            .filter(|id| *id == me || range.is_none_or(|r| w.edge_distance(me, *id) <= r))
            .min_by(|a, b| {
                let va = w.ruleset.vitality(w, *a);
                let vb = w.ruleset.vitality(w, *b);
                va.total_cmp(&vb)
                    .then((*a == me).cmp(&(*b == me)))
                    .then(a.cmp(b))
            })
            .unwrap_or(me)
    }

    /// Aims a slot's action at `enemy` the obvious way for its targeting kind.
    fn aim(&self, w: &World, me: EntityId, slot: usize, enemy: EntityId) -> Command {
        let action = w
            .ent(me)
            .map(|e| e.slots[slot].action)
            .expect("caller checked the slot");
        let target = match w.defs.action(action).target {
            TargetKind::None => Target::None,
            TargetKind::Point => self
                .aim_point(w, me, slot, enemy)
                .map_or(Target::None, Target::Point),
            TargetKind::Unit(Filter::Ally) => Target::Entity(Self::ally(w, me, slot)),
            TargetKind::Unit(_) => Target::Entity(enemy),
        };
        Command::Use { slot, target }
    }

    /// Whether to back off: low on health and losing the trade. Once
    /// retreating, the unit keeps going until it has recovered some health
    /// or the enemy is now the weaker one.
    fn should_retreat(&mut self, w: &World, me: EntityId, enemy: EntityId) -> bool {
        let limit = self.tactics.retreat_below;
        if limit <= 0.0 {
            return false;
        }
        let mine = w.ruleset.vitality(w, me);
        let theirs = w.ruleset.vitality(w, enemy);
        self.retreating = if self.retreating {
            mine < limit + 0.15 && theirs > mine
        } else {
            mine < limit && theirs > mine + 0.1
        };
        self.retreating
    }

    /// A step away from the nearest enemy, bending towards the healthiest ally.
    fn retreat_move(w: &World, me: EntityId, enemies: &[EntityId]) -> Option<Command> {
        let e = w.ent(me)?;
        let threat = Self::nearest(w, e.pos, enemies).and_then(|id| w.ent(id))?;
        let mut dir = e.pos.sub(threat.pos).normalized_or(Vec2::new(1.0, 0.0));
        let helper = Self::allies(w, me)
            .into_iter()
            .filter(|a| *a != me)
            .max_by(|a, b| {
                w.ruleset
                    .vitality(w, *a)
                    .total_cmp(&w.ruleset.vitality(w, *b))
                    .then(b.cmp(a))
            })
            .and_then(|id| w.ent(id));
        if let Some(h) = helper {
            let towards = h.pos.sub(e.pos).normalized_or(dir);
            dir = dir.add(towards.scale(0.5)).normalized_or(dir);
        }
        let mut dest = e.pos.add(dir.scale(RETREAT_STEP)).clamp(w.size);
        // Cornered: slide along the wall instead of standing still.
        if dest.dist(e.pos) < RETREAT_STEP * 0.5 {
            let along = Vec2::new(-dir.y, dir.x);
            dest = e.pos.add(along.scale(RETREAT_STEP)).clamp(w.size);
        }
        Some(Command::MoveTo(dest))
    }

    /// The first rule whose condition holds and whose action is legal.
    /// While retreating, only actions that do not target an enemy are used
    /// (shields, heals, self buffs), so the unit does not turn to fight.
    fn rule_command(
        &self,
        w: &World,
        me: EntityId,
        enemy: EntityId,
        defensive: bool,
    ) -> Option<Command> {
        let e = w.ent(me)?;
        for rule in &self.script.rules {
            let Some(slot) = e.slot_by_key(&rule.slot) else {
                continue;
            };
            let kind = w.defs.action(e.slots[slot].action).target;
            if defensive && !matches!(kind, TargetKind::None | TargetKind::Unit(Filter::Ally)) {
                continue;
            }
            let mut ctx = Ctx::new(me).with_target(enemy);
            ctx.rank = e.slots[slot].rank;
            if rule.when.as_ref().is_some_and(|c| w.eval(c, &ctx) == 0.0) {
                continue;
            }
            let cmd = self.aim(w, me, slot, enemy);
            if w.legal(me, &cmd).is_ok() {
                return Some(cmd);
            }
        }
        None
    }
}

impl Policy for Scripted {
    /// Buys the pack's suggested build in order, skipping whatever does not fit.
    fn stage(&mut self, view: &StagingView) -> Vec<PerkId> {
        let unit = view.defs.unit(view.unit);
        let mut chosen: Vec<PerkId> = Vec::new();
        for perk in &self.script.build {
            chosen.push(*perk);
            if view
                .ruleset
                .validate_loadout(view.defs, unit, &chosen, view.budget)
                .is_err()
            {
                chosen.pop();
            }
        }
        chosen
    }

    fn act(&mut self, w: &World, me: EntityId) -> Command {
        if self.tactics.lead {
            self.observe(w);
        }
        let Some(e) = w.ent(me).filter(|e| e.alive) else {
            self.retreating = false;
            return Command::None;
        };
        // Moving now would throw away an attack or cast that is about to land.
        // The one exception: a dodge may cancel a wind-up that moving cancels
        // anyway (a basic attack), as a player would.
        if w.is_winding_up(me) {
            let cancellable = e
                .action
                .as_ref()
                .is_some_and(|run| w.defs.action(e.slots[run.slot].action).cancel_on_move);
            if self.tactics.dodge && cancellable && w.ruleset.can_move(w, me) {
                if let Some(cmd) = self.dodge(w, me) {
                    return cmd;
                }
            }
            return Command::None;
        }
        let enemies = Self::enemies(w, me);
        let target = if self.tactics.focus_fire {
            Self::focus_target(w, me, &enemies)
        } else {
            Self::nearest(w, e.pos, &enemies)
        };
        let Some(enemy) = target else {
            return Command::Stop;
        };
        let enemy_pos = w.ent(enemy).map_or(e.pos, |x| x.pos);
        let can_move = w.ruleset.can_move(w, me);

        if self.tactics.dodge && can_move {
            if let Some(cmd) = self.dodge(w, me) {
                return cmd;
            }
        }

        if self.should_retreat(w, me, enemy) {
            if let Some(cmd) = self.rule_command(w, me, enemy, true) {
                return cmd;
            }
            if can_move {
                if let Some(cmd) = Self::retreat_move(w, me, &enemies) {
                    return cmd;
                }
            }
        }

        if let Some(cmd) = self.rule_command(w, me, enemy, false) {
            return cmd;
        }

        let attack_slot = self
            .script
            .attack_slot
            .as_deref()
            .and_then(|k| e.slot_by_key(k));
        let Some(slot) = attack_slot.or(if e.slots.is_empty() { None } else { Some(0) }) else {
            return Command::None;
        };
        let attack = self.aim(w, me, slot, enemy);
        match w.legal(me, &attack) {
            Ok(()) => attack,
            Err(Illegal::OnCooldown) => {
                let mut ctx = Ctx::new(me);
                ctx.rank = e.slots[slot].rank;
                let range = w
                    .defs
                    .action(e.slots[slot].action)
                    .range
                    .as_ref()
                    .map(|r| w.eval(r, &ctx));
                let in_range = range.is_none_or(|r| w.edge_distance(me, enemy) <= r);
                if !in_range {
                    Command::MoveTo(enemy_pos)
                } else if self.script.kite {
                    let away = e.pos.sub(enemy_pos).normalized_or(Vec2::new(1.0, 0.0));
                    Command::MoveTo(e.pos.add(away.scale(KITE_STEP)))
                } else {
                    // Hold position between attacks.
                    Command::None
                }
            }
            Err(_) => Command::MoveTo(enemy_pos),
        }
    }
}
