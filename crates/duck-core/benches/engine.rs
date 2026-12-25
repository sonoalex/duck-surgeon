//! Engine cost for one second of audio in 128-sample blocks. `cargo bench -p duck-core`
//! The time in microseconds / 10 000 is the share of one core in percent.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use duck_core::{factory, CurveTable, Engine, Scope, Settings, Transport, Trigger};

const BLOCK: usize = 128;

fn engine(c: &mut Criterion) {
    let table = CurveTable::new(&factory(3));
    let scope = Scope::default();
    let base = Settings::default();
    let audio = Settings {
        trigger: Trigger::Audio,
        ..base
    };
    let split = Settings {
        split_hz: Some(150.0),
        ..base
    };
    let phase = Settings {
        phase: 90.0,
        ..base
    };
    let all = Settings {
        phase: 90.0,
        split_hz: Some(150.0),
        ..audio
    };
    let cases = [
        ("sync", base, None),
        ("sync + band split", split, None),
        ("sync + phase", phase, None),
        ("audio trigger", audio, None),
        ("everything + editor open", all, Some(&scope)),
    ];
    for sr in [48_000usize, 96_000] {
        for (name, set, scope) in &cases {
            let kick: Vec<f32> = (0..sr)
                .map(|i| {
                    let t = (i % (sr / 2)) as f32 / sr as f32;
                    (t * 340.0).sin() * (-t * 8.0).exp()
                })
                .collect();
            let bass: Vec<f32> = (0..sr).map(|i| (i as f32 * 0.01).sin()).collect();
            let mut e = Engine::new(sr as f32);
            let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
            c.bench_function(&format!("{name}, 1 s at {sr}"), |b| {
                b.iter(|| {
                    for k in 0..sr / BLOCK {
                        let at = k * BLOCK..(k + 1) * BLOCK;
                        l.copy_from_slice(&bass[at.clone()]);
                        r.copy_from_slice(&bass[at.clone()]);
                        let t = Transport {
                            playing: true,
                            bpm: 128.0,
                            beat: Some(at.start as f64 / sr as f64 * 128.0 / 60.0),
                        };
                        let kick = Some((&kick[at.clone()], &kick[at]));
                        e.process(&mut l, &mut r, kick, set, t, &table, *scope);
                        black_box(&l);
                    }
                })
            });
        }
    }
}

criterion_group! {
    name = benches;
    // The runs are very even: a second each is plenty.
    config = Criterion::default()
        .warm_up_time(std::time::Duration::from_millis(500))
        .measurement_time(std::time::Duration::from_secs(1));
    targets = engine
}
criterion_main!(benches);
