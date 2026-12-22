//! Where things are, for the scores: in the shop as ever, or in a place opened beside it.

use crate::dsp::{Block, MAX_BLOCK};
use crate::engine::{Engine, EMITTERS, MUZZLES};
use crate::ground::{Ground, PLAIN};
use crate::materials::{Family, Mat};
use crate::objects::Known;
use crate::room::*;
use crate::space::Outside;

impl Engine {
    /// Opens place `slot` from the text of its `area.json`, or the same place again. Panes and props go on counting where the
    /// shop's and those of earlier places end, as they do in the simulation.
    pub fn set_area(&mut self, slot: usize, json: &str) -> Result<(), String> {
        let mut o = self.outside.take().unwrap_or_else(|| Box::new(Outside::new(self.seed, EMITTERS, MUZZLES)));
        let read = o.open(slot, json, &self.room, &self.mats);
        if read.is_ok() || slot > 0 {
            self.outside = Some(o);
        }
        read?;
        self.map.keep = 2.8;
        self.panes_stamp += 1;
        Ok(())
    }

    pub(crate) fn hold(&self, p: V3) -> V3 {
        match &self.outside {
            None => self.room.clamp_inside(p, 1e-3),
            Some(o) => o.hold(&self.room, p, 1e-3),
        }
    }
    pub(crate) fn together(&self, a: V3, b: V3) -> bool {
        self.outside.as_ref().is_none_or(|o| o.together(&self.room, a, b))
    }
    pub fn flight(&self, p: V3, d: V3) -> f32 {
        self.outside.as_ref().map_or_else(|| self.room.flight(p, d), |o| o.flight(&self.room, p, d))
    }

    /// Number and size of the fixed thing of material `mat` nearest to a contact point.
    pub(crate) fn solid_at(&self, p: V3, mat: usize) -> Option<(i32, V3)> {
        let own = self.room.solid_at(p, mat).map(|(i, s)| (i as i32, s.dims()));
        own.or_else(|| self.outside.as_ref()?.solid_at(p, mat))
    }
    /// Number of the pane at a contact point.
    pub(crate) fn pane_at(&self, p: V3, mat: usize) -> Option<usize> {
        let solids = self.room.solids.len();
        match self.room.solid_at(p, mat) {
            Some((i, _)) => i.checked_sub(solids),
            None => self.outside.as_ref()?.pane_at(p, mat),
        }
    }
    pub(crate) fn pane(&self, i: usize) -> Option<&Slab> {
        self.room.panes.get(i).or_else(|| self.outside.as_ref()?.pane(i))
    }
    pub fn prop(&self, i: usize) -> Option<&Known> {
        self.room.props.get(i).or_else(|| self.outside.as_ref()?.prop(i - self.room.props.len()))
    }

    /// Whether a point lies beyond the shop's walls, with a place open there.
    pub(crate) fn abroad(&self, p: V3) -> bool {
        self.outside.as_ref().is_some_and(|o| o.space_of(&self.room, p) > 0)
    }
    /// Height of the floor or ground under a point.
    pub(crate) fn floor_under(&self, p: V3) -> f32 {
        self.outside.as_ref().filter(|o| o.space_of(&self.room, p) > 0).map_or(0.0, |o| o.ground(p).0)
    }
    /// What the fixed side of a contact is laid with, if it is the ground outdoors.
    pub(crate) fn underfoot(&self, p: V3, id: i32) -> &'static Ground {
        let Some(o) = self.outside.as_ref().filter(|o| id <= 0 && o.space_of(&self.room, p) > 0) else { return &PLAIN };
        let (y, g) = o.ground(p);
        g.filter(|_| (p[1] - y).abs() < 0.15).unwrap_or(&PLAIN)
    }
    /// A material as it feels at a contact: the simulation's one concrete is flags here and asphalt there.
    pub(crate) fn felt(&self, mat: usize, id: i32, p: V3) -> Mat {
        let m = self.mats.list[mat];
        if m.family == Family::Stone { self.underfoot(p, id).on(m) } else { m }
    }

    pub(crate) fn room_tone(&mut self, b: &Block, l: &mut [f32], r: &mut [f32]) {
        let Some(w) = self.outside.as_ref().map(|o| o.indoors) else { return self.tone(b, l, r) };
        let mut x = [[0.0f32; MAX_BLOCK]; 2];
        let [a, c] = &mut x;
        self.tone(b, &mut a[..b.n], &mut c[..b.n]);
        l.iter_mut().zip(a).for_each(|(o, x)| *o += *x * w);
        r.iter_mut().zip(c).for_each(|(o, x)| *o += *x * w);
    }
}

