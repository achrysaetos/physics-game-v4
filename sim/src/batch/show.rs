//! Draws a posed body, to judge clips and learned motion by eye.
use super::*;
use crate::film::*;
use crate::math::{v3, Q as Quat};
use crate::person::{self, PersonDef};

pub struct Stage { pub shape: Shape, w: World, tris: Vec<Vec<[usize; 3]>> }

impl Stage {
    pub fn new(who: &str, mats: &[crate::body::Material]) -> Self {
        let d: PersonDef = serde_json::from_slice(&std::fs::read(format!("{}/../spec/people/{who}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
        let mut w = World::new(mats.to_vec());
        person::spawn(&mut w, std::sync::Arc::new(d), V3::ZERO, 0.0);
        let tris = (0..SEGS).map(|i| faces(&w.people[0].def.hulls[NAMES[i]].iter().map(|p| crate::math::arr(*p)).collect::<Vec<_>>())).collect();
        Stage { shape: Shape::of(&w, 0), w, tris }
    }
    pub fn draw(&mut self, f: &mut Film, root: V3, q: Quat, c: &[[f32; 3]; JOINTS]) {
        let p = Pose::of(&self.shape, root, q, c);
        for i in 0..SEGS {
            let b = self.w.people[0].seg[i] as usize;
            self.w.kin[b].q = p.q[i].normalize();
            self.w.kin[b].x = p.o[i] + p.q[i] * self.w.bodies[b].com;
        }
        f.person(&self.w, &self.w.people[0], &self.tris);
    }
    /// From the gym's state vector.
    pub fn state(&mut self, f: &mut Film, s: &[f32]) {
        let mut c = [[0f32; 3]; JOINTS];
        for (i, &(j, x)) in self.shape.act.clone().iter().enumerate() { c[j][x] = s[13 + i]; }
        self.draw(f, v3(s[0] as f64, s[1] as f64, s[2] as f64), Quat::from_xyzw(s[3] as f64, s[4] as f64, s[5] as f64, s[6] as f64).normalize(), &c);
    }
}

/// A sheet or strip of small pictures written by ffmpeg, as one image or a film.
pub struct Sheet { pub w: usize, pub h: usize, pub cols: usize, pub rows: usize, buf: Vec<u8> }
impl Sheet {
    pub fn new(w: usize, h: usize, cols: usize, rows: usize) -> Self { Sheet { w, h, cols, rows, buf: vec![0; w * h * cols * rows * 3] } }
    pub fn put(&mut self, col: usize, row: usize, f: &Film) {
        for y in 0..self.h { let d = ((row * self.h + y) * self.w * self.cols + col * self.w) * 3; self.buf[d..d + self.w * 3].copy_from_slice(&f.frame()[y * self.w * 3..(y + 1) * self.w * 3]); }
    }
    pub fn film(&self, path: &str, fps: u32) -> std::process::Child {
        std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", self.w * self.cols, self.h * self.rows), "-r", &fps.to_string(), "-i", "-", "-pix_fmt", "yuv420p", "-crf", "22", "-movflags", "+faststart", path]).stdin(std::process::Stdio::piped()).spawn().expect("ffmpeg")
    }
    pub fn raw(&self) -> &[u8] { &self.buf }
    pub fn save(&self, path: &str) {
        use std::io::Write;
        let mut p = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", self.w * self.cols, self.h * self.rows), "-i", "-", "-frames:v", "1", path]).stdin(std::process::Stdio::piped()).spawn().expect("ffmpeg");
        p.stdin.take().unwrap().write_all(&self.buf).unwrap();
        p.wait().unwrap();
    }
}
