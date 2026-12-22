use sim::batch::{nn::*, simd::*};
use sim::learn::PRIV;
use std::time::Instant;
fn main() {
    let steps: usize = std::env::args().nth(1).map_or(6, |x| x.parse().unwrap());
    let nt: usize = std::env::args().nth(2).map_or(4, |x| x.parse().unwrap());
    let mut r = sim::math::Rng::new(1);
    let mut net = Net::new(&[PRIV, 512, 256, 128, 1], 1.0, 1e7, &mut r);
    let mut ms: Vec<Memo> = (0..nt).map(|_| net.memo(32, steps)).collect();
    let mut gs: Vec<Grad> = (0..nt).map(|_| net.grads()).collect();
    let mut t = [0.0; 5];
    let macs = net.dims().windows(2).map(|w| w[0] * w[1]).sum::<usize>() as f64 * (steps * 32 * L) as f64 / 1e9;
    for it in 0..30 {
        let q: Vec<[f64; 4]> = std::thread::scope(|s| ms.iter_mut().zip(&mut gs).map(|(m, g)| { let net = &net; s.spawn(move || {
            ready();
            let a = Instant::now();
            for h in 0..steps { for q in 0..32 { let x = net.slot(m, h, q); for j in 0..PRIV { x[j] = F::of(0.01 * (j + q + it) as f32 % 1.0); } } }
            let t0 = a.elapsed().as_secs_f64();
            for h in 0..steps { net.forward(m, h); }
            let t1 = a.elapsed().as_secs_f64();
            for h in 0..steps { for q in 0..32 { net.out_slope(m, h, q).fill(F::of(0.01)); } net.backward(m, h); }
            let t2 = a.elapsed().as_secs_f64();
            net.slopes(m, steps, g);
            [t0, t1 - t0, t2 - t1, a.elapsed().as_secs_f64() - t2]
        }) }).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
        for i in 0..4 { t[i] += q.iter().map(|x| x[i]).sum::<f64>() / nt as f64; }
        let a = Instant::now();
        net.learn(&gs.iter().collect::<Vec<_>>(), 1e-4, 1.0);
        t[4] += a.elapsed().as_secs_f64();
    }
    println!("ms: fill {:.2} forward {:.2} ({:.0} GMAC/s) backward {:.2} slopes {:.2} ({:.0}) adam {:.2}", t[0] / 0.03, t[1] / 0.03, macs * 30.0 / t[1], t[2] / 0.03, t[3] / 0.03, macs * 30.0 / t[3], t[4] / 0.03);
}
