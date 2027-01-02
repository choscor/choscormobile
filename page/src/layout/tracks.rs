use alloc::vec::Vec;

use crate::css::kinds::{Breadth, Track};
use crate::css::values::Length;

pub struct Demand {
    pub start: usize,
    pub span: usize,
    pub least: f32,
    pub most: f32,
    pub auto: f32,
}

#[derive(Clone, Copy)]
struct Sized {
    base: f32,
    limit: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Level {
    Fixed,
    Least,
    Most,
    Auto,
    Part(f32),
}

type Bound = (Level, f32);

fn level(breadth: &Breadth<Length>, available: Option<f32>) -> (Level, f32) {
    match breadth {
        Breadth::Auto => (Level::Auto, 0.0),
        Breadth::MinContent => (Level::Least, 0.0),
        Breadth::MaxContent => (Level::Most, 0.0),
        Breadth::Part(part) => (Level::Part(*part), 0.0),
        Breadth::Length(length) => length
            .at_known(available)
            .map_or((Level::Auto, 0.0), |length| (Level::Fixed, length.max(0.0))),
    }
}

fn share_out(
    sizes: &mut [Sized],
    demand: &Demand,
    wanted: f32,
    gap: f32,
    wants: &dyn Fn(usize) -> bool,
    grows: &dyn Fn(usize) -> f32,
    is_base: bool,
) {
    let range = demand.start..demand.start + demand.span;
    let size = |sized: &Sized| {
        if is_base || sized.limit.is_infinite() {
            sized.base
        } else {
            sized.limit
        }
    };
    let gaps = gap * super::to_f32(demand.span - 1);
    let used: f32 = sizes[range.clone()].iter().map(size).sum::<f32>() + gaps;
    let mut extra = wanted - used;
    if extra <= 0.0 {
        return;
    }
    let takers: Vec<usize> = range.filter(|index| wants(*index)).collect();
    if takers.is_empty() {
        return;
    }
    if is_base {
        let mut open: Vec<usize> = takers
            .iter()
            .copied()
            .filter(|index| sizes[*index].limit.is_finite())
            .collect();
        while !open.is_empty() && extra > 0.001 {
            let part = extra / super::to_f32(open.len());
            let mut rest = Vec::new();
            for index in open {
                let track = &mut sizes[index];
                let room = track.limit - track.base;
                if room <= part {
                    track.base += room.max(0.0);
                    extra -= room.max(0.0);
                } else {
                    track.base += part;
                    extra -= part;
                    rest.push(index);
                }
            }
            open = rest;
        }
    }
    if extra <= 0.001 {
        return;
    }
    let unbounded: Vec<usize> = takers
        .iter()
        .copied()
        .filter(|index| sizes[*index].limit.is_infinite())
        .collect();
    let takers = if is_base && !unbounded.is_empty() {
        unbounded
    } else {
        takers
    };
    let whole: f32 = takers.iter().map(|index| grows(*index)).sum();
    for index in &takers {
        let part = if whole > 0.0 {
            extra * grows(*index) / whole
        } else {
            extra / super::to_f32(takers.len())
        };
        let track = &mut sizes[*index];
        if is_base {
            track.base += part;
        } else if track.limit.is_infinite() {
            track.limit = track.base + part;
        } else {
            track.limit += part;
        }
    }
}

fn part_size(
    sizes: &[Sized],
    parts: &[f32],
    demands: &[Demand],
    free: Option<f32>,
    gap: f32,
) -> f32 {
    let find = |range: core::ops::Range<usize>, space: f32| {
        let mut frozen: Vec<usize> = Vec::new();
        loop {
            let (mut whole, mut left) = (0.0_f32, space);
            for index in range.clone() {
                if parts[index] > 0.0 && !frozen.contains(&index) {
                    whole += parts[index];
                } else {
                    left -= sizes[index].base;
                }
            }
            let size = (left / whole.max(1.0)).max(0.0);
            let before = frozen.len();
            for index in range.clone() {
                if parts[index] > 0.0
                    && !frozen.contains(&index)
                    && sizes[index].base > size * parts[index] + 0.001
                {
                    frozen.push(index);
                }
            }
            if frozen.len() == before {
                return size;
            }
        }
    };
    if let Some(free) = free {
        return find(0..sizes.len(), free);
    }
    let mut size = 0.0_f32;
    for (sized, part) in sizes.iter().zip(parts) {
        if *part > 0.0 {
            size = size.max(sized.base / part.max(1.0));
        }
    }
    for demand in demands {
        let range = demand.start..demand.start + demand.span;
        if parts[range.clone()].iter().any(|part| *part > 0.0) {
            let space = demand.most - gap * super::to_f32(demand.span - 1);
            size = size.max(find(range, space));
        }
    }
    size
}

fn meet(
    sizes: &mut [Sized],
    demands: &[Demand],
    (least, most): (&[Bound], &[Bound]),
    parts: &[f32],
    fit: &[f32],
    gap: f32,
) {
    let mut order: Vec<&Demand> = demands.iter().collect();
    order.sort_by_key(|demand| demand.span);
    for demand in order {
        let range = demand.start..demand.start + demand.span;
        let has_parts = parts[range].iter().any(|part| *part > 0.0);
        let even = |_: usize| 1.0;
        let by_part = |index: usize| parts[index];
        let grows: &dyn Fn(usize) -> f32 = if has_parts { &by_part } else { &even };
        let can = |index: usize| !has_parts || parts[index] > 0.0;
        let is = |index: usize, wanted: Level| can(index) && least[index].0 == wanted;
        let auto = |index| is(index, Level::Auto);
        let least_only = |index| is(index, Level::Least);
        let most_only = |index| is(index, Level::Most);
        share_out(sizes, demand, demand.auto, gap, &auto, grows, true);
        share_out(sizes, demand, demand.least, gap, &least_only, grows, true);
        share_out(sizes, demand, demand.most, gap, &most_only, grows, true);
        for sized in &mut *sizes {
            sized.limit = sized.limit.max(sized.base);
        }
        let limits = |index: usize| !matches!(most[index].0, Level::Fixed | Level::Part(_));
        let larger = |index: usize| matches!(most[index].0, Level::Most | Level::Auto);
        share_out(sizes, demand, demand.least, gap, &limits, &even, false);
        share_out(sizes, demand, demand.most, gap, &larger, &even, false);
        for (sized, fit) in sizes.iter_mut().zip(fit) {
            if fit.is_finite() && sized.limit.is_finite() {
                sized.limit = sized.limit.min(*fit).max(sized.base);
            }
        }
    }
}

pub fn sizes(
    tracks: &[Track<Length>],
    demands: &[Demand],
    available: Option<f32>,
    gap: f32,
    stretches: bool,
) -> Vec<f32> {
    let least: Vec<(Level, f32)> = tracks
        .iter()
        .map(|track| match level(&track.least, available) {
            (Level::Part(_), _) => (Level::Auto, 0.0),
            other => other,
        })
        .collect();
    let most: Vec<(Level, f32)> = tracks
        .iter()
        .map(|track| level(&track.most, available))
        .collect();
    let fit: Vec<f32> = tracks
        .iter()
        .map(|track| {
            let fit = track.fit.as_ref().and_then(|fit| fit.at_known(available));
            fit.unwrap_or(f32::INFINITY)
        })
        .collect();
    let parts: Vec<f32> = most
        .iter()
        .map(|(level, _)| {
            if let Level::Part(part) = level {
                *part
            } else {
                0.0
            }
        })
        .collect();
    let mut sizes: Vec<Sized> = least
        .iter()
        .zip(&most)
        .map(|(least, most)| Sized {
            base: least.1,
            limit: if most.0 == Level::Fixed {
                most.1.max(least.1)
            } else {
                f32::INFINITY
            },
        })
        .collect();
    meet(&mut sizes, demands, (&least, &most), &parts, &fit, gap);
    for (sized, part) in sizes.iter_mut().zip(&parts) {
        if sized.limit.is_infinite() || *part > 0.0 {
            sized.limit = sized.base;
        }
    }
    let gaps = gap * super::to_f32(tracks.len().saturating_sub(1));
    grow(&mut sizes, available.map(|available| available - gaps));
    if parts.iter().any(|part| *part > 0.0) {
        let free = available.map(|available| available - gaps);
        let size = part_size(&sizes, &parts, demands, free, gap);
        for (sized, part) in sizes.iter_mut().zip(&parts) {
            if *part > 0.0 {
                sized.base = sized.base.max(size * part);
            }
        }
    }
    if let (true, Some(available)) = (stretches, available) {
        let used: f32 = sizes.iter().map(|sized| sized.base).sum::<f32>() + gaps;
        let autos = |index: &usize| most[*index].0 == Level::Auto && fit[*index].is_infinite();
        let count = (0..sizes.len()).filter(autos).count();
        if available > used && count > 0 {
            let part = (available - used) / super::to_f32(count);
            for index in (0..tracks.len()).filter(autos) {
                sizes[index].base += part;
            }
        }
    }
    sizes.iter().map(|sized| sized.base).collect()
}

fn grow(sizes: &mut [Sized], available: Option<f32>) {
    let Some(available) = available else {
        for sized in sizes {
            sized.base = sized.limit;
        }
        return;
    };
    let mut free = available - sizes.iter().map(|sized| sized.base).sum::<f32>();
    loop {
        let open = sizes
            .iter()
            .filter(|sized| sized.limit > sized.base + 0.001)
            .count();
        if open == 0 || free <= 0.001 {
            return;
        }
        let part = free / super::to_f32(open);
        for sized in &mut *sizes {
            if sized.limit > sized.base + 0.001 {
                let added = part.min(sized.limit - sized.base);
                sized.base += added;
                free -= added;
            }
        }
    }
}
