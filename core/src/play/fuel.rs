//! The fuel of the modules in play (specs/engine-core.md, 4.8): over its budget a module is warned about, at the hard limit it traps.
use super::host::Host;
use super::machine::host;
use super::routes::Module;
use crate::wasm::{AsContextMut, Val};

/// What one module may burn in a tick or a load before the run ends, so that a call that never returns doesn't hang the game: about
/// 100 times the largest load measured, and seconds of a tight loop compiled, under a minute interpreted.
pub const HARD_LIMIT: i64 = 1 << 33;

/// What the presentation module may burn in one `Load` or `Frame`.
pub const FRAME_LIMIT: i64 = 2147483647;

/// A module that burned more than its budget.
#[derive(Debug, PartialEq)]
pub struct Over {
    pub module: Module,
    pub used: i64,
    pub budget: i64,
}

pub fn set<C: AsContextMut<Data = Host>>(c: &mut C, m: Module, fuel: i64) {
    let mi = &mut host(c).mods[m as usize];
    mi.fuel = fuel;
    if let Some(f) = mi.fuel_set {
        let _ = f.call(&mut *c, &[Val::I64(fuel)], &mut []);
    }
}

fn left<C: AsContextMut<Data = Host>>(c: &mut C, m: Module) -> Option<i64> {
    let f = host(c).mods[m as usize].fuel_get?;
    let mut r = [Val::I64(0)];
    f.call(&mut *c, &[], &mut r).ok()?;
    match r[0] {
        Val::I64(v) => Some(v),
        _ => None,
    }
}

/// Gives every simulation module the hard limit again. Peers must do this at the same points of a tick, so that a module that reaches
/// the limit does so at the same call on each; a frame does it too, since its queries are no part of a tick.
pub fn refill<C: AsContextMut<Data = Host>>(c: &mut C) {
    for m in Module::INBOX_ORDER.iter().copied().chain([Module::Mission]) {
        set(c, m, HARD_LIMIT);
    }
}

/// The modules that burned more than their budget since the last `refill`.
pub fn over_budget<C: AsContextMut<Data = Host>>(c: &mut C) -> Vec<Over> {
    let mut v = Vec::new();
    for m in Module::INBOX_ORDER.iter().copied().chain([Module::Mission]) {
        let mi = &host(c).mods[m as usize];
        let (fuel, budget) = (mi.fuel, mi.fuel_budget);
        if let (Some(budget), Some(left)) = (budget, left(c, m)) {
            if fuel - left > budget {
                v.push(Over { module: m, used: fuel - left, budget });
            }
        }
    }
    v
}

/// Warns of the modules over their budget: the first time, and again when a module burns twice what the last warning said, so that a
/// module that is over in every tick doesn't fill the log.
pub fn warn<C: AsContextMut<Data = Host>>(c: &mut C) {
    for o in over_budget(c) {
        let h = host(c);
        let mi = &mut h.mods[o.module as usize];
        if o.used >= mi.fuel_warned.saturating_mul(2) {
            mi.fuel_warned = o.used;
            eprintln!("warning: {} burned {} fuel at tick {}, over its fuel_budget of {}", o.module.name(), o.used, h.tick, o.budget);
        }
    }
}

/// `warn` for a load. It burns far more than a tick, so the ticks after it are warned about on their own.
pub fn warn_load<C: AsContextMut<Data = Host>>(c: &mut C) {
    warn(c);
    for mi in &mut host(c).mods {
        mi.fuel_warned = 0;
    }
}

/// The message of a trap of `m` when its fuel ran out, None for any other trap.
pub fn ran_out<C: AsContextMut<Data = Host>>(c: &mut C, m: Module) -> Option<String> {
    let left = left(c, m)?;
    let h = host(c);
    (left < 0).then(|| format!("{} ran out of fuel at tick {}: it burned more than the hard limit of {}", m.name(), h.tick, h.mods[m as usize].fuel))
}

#[cfg(test)]
mod tests {
    use super::super::machine::{call_void, Machine};
    use super::*;

    const SLOT: &str = "NopAfterFeatureEnum";

    #[test]
    fn a_module_over_its_budget_plays_on() {
        let mut m = Machine::new().unwrap();
        let c = &mut m.store;
        host(c).mods[Module::Features as usize].fuel_budget = Some(0);
        refill(c);
        assert_eq!(over_budget(c), []);
        call_void(c, Module::Features, SLOT, &[]).unwrap();
        let over = over_budget(c);
        assert_eq!(over.len(), 1);
        assert_eq!((over[0].module, over[0].budget), (Module::Features, 0));
        assert!(host(c).fatal.is_none());
        warn(c);
        assert_eq!(host(c).mods[Module::Features as usize].fuel_warned, over[0].used);
        refill(c);
        assert_eq!(over_budget(c), []);
    }

    #[test]
    fn a_module_at_the_hard_limit_ends_the_run() {
        let mut m = Machine::new().unwrap();
        let c = &mut m.store;
        host(c).tick = 7;
        set(c, Module::Features, 0);
        assert!(call_void(c, Module::Features, SLOT, &[]).is_err());
        assert_eq!(host(c).fatal.as_deref(), Some("features ran out of fuel at tick 7: it burned more than the hard limit of 0"));
    }

    #[test]
    fn the_hard_limit_is_above_every_budget() {
        let mut m = Machine::new().unwrap();
        let budgets: Vec<i64> = host(&mut m.store).mods.iter().filter_map(|mi| mi.fuel_budget).collect();
        assert_eq!(budgets.len(), 15);
        assert!(budgets.iter().all(|b| *b < HARD_LIMIT));
    }
}
