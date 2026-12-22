//! Measure completed frames, excluding presentation, startup and shader warmup.
use super::*;
use glow::HasContext;

pub fn run(r: &mut Render, size: (u32, u32)) {
    unsafe {
        println!(
            "{} | {}x{} | {} samples",
            r.gl.get_parameter_string(glow::RENDERER),
            size.0,
            size.1,
            r.gl.get_parameter_i32(glow::SAMPLES)
        );
    }
    println!(
        "Dynamic reflections {} | shadows {}",
        r.rig.reflections, r.rig.shadows
    );
    r.timings.enabled = std::env::args().any(|arg| arg == "--passes");
    if r.timings.enabled {
        println!("views,pass,mean_gpu_ms");
    }
    for players in [1, 2, 4] {
        let mut game = Session::menu(players, 0);
        game.start(r);
        game.time = 0.;
        let t = &TRACKS[0];
        let mut totals = std::collections::BTreeMap::new();
        let mut triangles = 0;
        let mut times = Vec::new();
        for frame in 0..210 {
            let now = Instant::now();
            for _ in 0..2 {
                let keys: Vec<_> = game.cars.iter().map(|c| c.ai(t)).collect();
                tick(&mut game.cars, t, keys);
                game.time += DT;
                r.rig.advance(DT);
            }
            r.frame(&game, size);
            unsafe {
                r.gl.finish();
            }
            if r.timings.enabled {
                r.timings.collect(&r.gl, &mut totals);
                if frame == 29 {
                    totals.clear();
                }
            }
            if frame >= 30 {
                triangles += r.shadow_triangles;
                times.push(now.elapsed().as_secs_f64() * 1000.);
            }
        }
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        println!(
            "{players}P {:.1} fps | mean {mean:.2} ms | p95 {:.2} ms | {} course shadow triangles/frame",
            1000. / mean,
            times[170],triangles/times.len()
        );
        for (label, ns) in totals {
            println!(
                "{players},{label},{:.6}",
                ns as f64 / times.len() as f64 / 1e6
            );
        }
    }
    r.timings.release(&r.gl);
}
