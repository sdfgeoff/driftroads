use super::*;
#[test]
fn every_chassis_completes_every_course_without_a_fall() {
    let mut failures = vec![];
    for t in TRACKS.iter() {
        for chassis in &CHASSIS {
            let mut c = Car::new(2.);
            c.chassis = chassis;
            for _ in 0..12000 {
                let prior = c.falls;
                c.step(t, c.ai(t));
                if c.falls != prior {
                    failures.push((
                        t.name.as_str(),
                        chassis.name,
                        c.distance,
                        c.road.local(c.p).x,
                    ));
                }
                if c.distance >= t.end() {
                    break;
                }
            }
            assert!(c.distance >= t.end(), "{} {}", t.name, chassis.name);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
#[test]
fn flight() {
    let mut c = Car::new(0.);
    c.v.z = 30.;
    for _ in 0..60 {
        c.step(
            &TRACKS[0],
            Input {
                jump: true,
                steer: 1.,
                ..Default::default()
            },
        );
    }
    assert!(c.yaw > 0.7 && c.p.x == 0. && c.v.z == 30.);
}
#[test]
fn miss() {
    let mut c = Car::new(-20.);
    let t = &TRACKS[0];
    c.place(t, t.gaps[0].0, 0.);
    c.v = c.road.forward() * 60.;
    for _ in 0..6 {
        c.step(t, Input::default());
    }
    assert!(c.air && c.wait == 0.);
    while c.air {
        c.step(&TRACKS[0], Input::default())
    }
    assert_eq!(c.distance, t.gaps[0].1 + 4.);
    assert_eq!(c.v, Vec3::ZERO);
}
#[test]
fn bump() {
    let mut c = [Car::new(-1.), Car::new(1.)];
    c[0].v.x = 5.;
    c[1].v.x = -5.;
    tick(&mut c, &TRACKS[0], [Input::default(); 2]);
    assert!(c[0].v.x < 0. && c[1].v.x > 0.);
}

#[test]
fn duels_finish_on_every_track() {
    for t in TRACKS.iter() {
        let mut cars = [Car::new(-2.), Car::new(2.)];
        for _ in 0..14400 {
            let keys = [cars[0].ai(t), cars[1].ai(t)];
            tick(&mut cars, t, keys);
            if cars.iter().any(|c| c.distance >= t.end()) {
                break;
            }
        }
        assert!(cars.iter().any(|c| c.distance >= t.end()), "{}", t.name);
    }
}

#[test]
fn falls_below_the_road_before_reset() {
    let mut c = Car::new(13.5);
    c.v.z = 72.;
    for _ in 0..60 {
        c.step(&TRACKS[0], Input::default());
    }
    assert!(c.air && c.p.y < -3. && c.pitch > 0. && c.trail.len() == 60);
}
#[test]
fn late_launch_never_triggers_overdrive() {
    let t = &TRACKS[0];
    for (speed, success) in [(72., true), (19., false)] {
        let mut c = Car::new(-20.);
        c.place(t, t.gaps[0].0 - 5., 0.);
        c.v.z = speed;
        for _ in 0..98 {
            c.step(
                t,
                Input {
                    jump: true,
                    ..Default::default()
                },
            );
        }
        assert!(!c.boosting());
        assert_eq!(c.charge, 4.);
        assert_eq!(c.air, !success);
    }
}

#[test]
fn exhaust_preserves_throttle_history() {
    let mut car = Car::new(0.);
    car.v = vec3(3., 12., 4.);
    assert_eq!(car.speed(), 18.);
    car.v.z = 72.;
    for _ in 0..32 {
        car.step(
            &TRACKS[0],
            Input {
                overdrive: true,
                ..Default::default()
            },
        );
    }
    let full = car.trail[0].power;
    for _ in 0..20 {
        car.step(
            &TRACKS[0],
            Input {
                brake: true,
                ..Default::default()
            },
        );
    }
    assert!(car.trail[0].power < full * 0.3);
    assert_eq!(car.trail[20].power, full);
    let idle = car.trail[0].power;
    car.v = Vec3::ZERO;
    car.emit(Input::default());
    assert!(car.trail[0].power < idle);
}

#[test]
fn wing_trails_mirror_through_turns() {
    let mut left = Car::new(0.);
    let mut right = Car::new(0.);
    for _ in 0..12 {
        left.v.z = 60.;
        right.v.z = 60.;
        left.step(
            &TRACKS[0],
            Input {
                steer: -1.,
                ..Default::default()
            },
        );
        right.step(
            &TRACKS[0],
            Input {
                steer: 1.,
                ..Default::default()
            },
        );
    }
    let l = &left.trail[0];
    let r = &right.trail[0];
    assert_eq!(l.wing(1.), r.wing(-1.));
    assert!(l.wing(1.) > l.wing(-1.));
}

#[test]
fn boost_requires_a_fresh_press_and_cannot_be_spent_in_flight() {
    let mut car = Car::new(0.);
    let press = Input {
        overdrive: true,
        ..Default::default()
    };
    for _ in 0..115 {
        car.step(&TRACKS[0], press);
    }
    assert!(car.speed() > 310.);
    for _ in 0..32 {
        car.step(&TRACKS[0], press);
    }
    assert_eq!(car.overdrive, 0.);
    assert!((3.0..3.1).contains(&car.charge));
    car.step(
        &TRACKS[0],
        Input {
            jump: true,
            ..Default::default()
        },
    );
    let energy = car.charge;
    let v = car.v.z;
    car.step(&TRACKS[0], press);
    assert_eq!(car.v.z, v);
    assert_eq!(car.charge, energy);
}

#[test]
fn empty_cells_and_brakes_limit_boost() {
    let mut c = Car::new(0.);
    let key = Input {
        overdrive: true,
        ..Default::default()
    };
    c.charge = 0.;
    c.step(&TRACKS[0], key);
    assert!(!c.boosting());
    c.charge = 1.;
    c.step(&TRACKS[0], Input::default());
    c.step(&TRACKS[0], key);
    assert_eq!(c.charge, 0.);
    assert!(c.overdrive > 0.);
    c.step(
        &TRACKS[0],
        Input {
            brake: true,
            ..Default::default()
        },
    );
    assert!(c.flap > 0. && c.overdrive == 0.);
}

#[test]
fn matching_the_bend_recharges_faster_than_crossing_it() {
    let t = &TRACKS[0];
    let z = 166.;
    let slope = t.at(z).forward().x / t.at(z).forward().z;
    let earned = |heading: f32| {
        let mut c = Car::new(0.);
        c.place(t, z, 0.);
        c.charge = 0.;

        c.v = vec3(heading * 60., 0., 60.);
        c.step(t, Input::default());
        c.charge
    };
    assert!(earned(slope) > 3. * earned(0.));
}

#[test]
fn shake_is_a_short_impulse_and_engine_trail_spans_a_second() {
    let mut car = Car::new(0.);
    car.v.z = 60.;
    assert_eq!(car.boost_kick(), Vec3::ZERO);
    car.step(
        &TRACKS[0],
        Input {
            overdrive: true,
            ..Default::default()
        },
    );
    let kick = car.boost_kick().length();
    assert!(kick > 0.4);
    for _ in 0..60 {
        car.step(&TRACKS[0], Input::default());
    }
    assert!(car.boost_kick().length() < kick * 0.04);
    for _ in 0..64 {
        car.step(&TRACKS[0], Input::default());
    }
    assert!(car.trail[0].p.z - car.trail[120].p.z > 80.);
}

#[test]
fn release_keeps_heading_and_traction_aligns_velocity() {
    let mut c = Car::new(0.);
    for _ in 0..15 {
        c.step(
            &TRACKS[0],
            Input {
                steer: 1.,
                ..Input::default()
            },
        );
    }
    let heading = c.yaw;
    for _ in 0..100 {
        c.step(&TRACKS[0], Input::default());
    }
    assert!(heading > 0.2 && (heading - c.yaw).abs() < 0.001);
    assert!((heading - c.v.x.atan2(c.v.z)).abs() < 0.001);
}
#[test]
fn four_finish_times_are_locked_and_sorted() {
    let t = &TRACKS[0];
    let mut cars = crate::grid(4, [0; 4]);
    for (c, d) in cars.iter_mut().zip([0.43, 0.13, 3., 6.]) {
        c.place(t, t.end() - d, c.p.x);
        c.v.z = 60.;
    }
    tick(&mut cars, t, [Input::default(); 4]);
    let first = cars[1].finish.unwrap();
    assert!(first < cars[0].finish.unwrap());
    assert!(cars[2].finish.is_none() && cars[3].finish.is_none());
    assert_eq!(standings(&cars), [1, 0, 2, 3]);
    for _ in 0..30 {
        tick(&mut cars, t, [Input::default(); 4]);
    }
    assert_eq!(cars[1].finish, Some(first));
    assert!(cars.iter().all(|c| c.finish.is_some()));
}
#[test]
fn barriers_can_be_jumped_or_avoided() {
    let t = &TRACKS[6];
    for (offset, jump, crash) in [(-4., false, true), (-4., true, false), (4., false, false)] {
        let mut car = Car::new(0.);
        car.place(t, 167., offset);
        car.v.z = 60.;
        for _ in 0..55 {
            car.step(
                t,
                Input {
                    jump,
                    ..Default::default()
                },
            );
        }
        assert_eq!(car.wait > 0., crash);
        assert_eq!(car.exploded, crash);
        if crash {
            let point = car.p;
            let restart = car.reset;
            assert!(car.height().abs() < 0.01);
            while car.wait > 0. {
                assert_eq!(car.p, point);
                car.step(t, Input::default());
            }
            assert!(!car.exploded);
            assert_eq!(car.distance, restart);
            assert_eq!(car.v, Vec3::ZERO);
        }
    }
}
#[test]
fn four_cars_complete_every_track() {
    for t in TRACKS.iter() {
        let mut cars = crate::grid(4, [0; 4]);
        for _ in 0..18000 {
            let inputs = std::array::from_fn::<_, 4, _>(|i| cars[i].ai(t));
            tick(&mut cars, t, inputs);
            if cars.iter().all(|c| c.finish.is_some()) {
                break;
            }
        }
        assert!(cars.iter().all(|c| c.finish.is_some()), "{}", t.name);
    }
}

#[test]
fn inverted_driving_keeps_progress_and_speed() {
    let t = TRACKS.iter().find(|t| t.name == "ORBITAL").unwrap();
    let mut c = Car::new(0.);
    let mut inverted = false;
    let mut backwards = false;
    for _ in 0..6000 {
        let old = c.progress();
        c.step(t, c.ai(t));
        assert!(c.progress() > old && c.progress() - old < 1.);
        if c.road.up().y < -0.98 {
            inverted = true;
            assert!(c.v.z < 0. && c.speed() > 210. && (c.rotation() * Vec3::Y).y < -0.8);
        }
        if c.v.z < -35. {
            backwards = true;
        }
        if c.progress() >= t.end() {
            break;
        }
    }
    assert!(inverted && backwards && c.progress() >= t.end() && c.falls == 0);
}

#[test]
fn airborne_steering_does_not_redirect_a_jump_on_an_incline() {
    let t = TRACKS.iter().find(|t| t.name == "ORBITAL").unwrap();
    let mut cars = [Car::new(0.), Car::new(0.)];
    for c in &mut cars {
        c.place(t, 792., 0.);
        assert!(c.road.forward().y > 0.1);
        c.v = c.road.forward() * 60.;
    }
    for _ in 0..40 {
        for (id, c) in cars.iter_mut().enumerate() {
            c.step(
                t,
                Input {
                    jump: true,
                    steer: if id == 0 { 1. } else { -1. },
                    ..Input::default()
                },
            );
        }
        assert!(cars[0].air && cars[1].air);
        assert_eq!(cars[0].p, cars[1].p);
        assert_eq!(cars[0].v, cars[1].v);
    }
    assert!((cars[0].yaw - cars[1].yaw).abs() > 1.);
}

#[test]
fn afterburn_takeoff_windows_at_cruise() {
    let t = TRACKS.iter().find(|t| t.name == "AFTERBURN").unwrap();
    for &(start, end) in &t.gaps {
        // Sweep the input by one physics tick at a time on the centreline.
        let mut cleared = 0;
        for ticks in 1..=60 {
            let mut car = Car::new(0.);
            car.place(t, start - ticks as f32 * DT * FASTBACK.cruise, 0.);
            car.v = car.road.forward() * FASTBACK.cruise;
            for i in 0..100 {
                car.step(
                    t,
                    Input {
                        jump: i == 0,
                        ..Default::default()
                    },
                );
                if !car.air || car.wait > 0. {
                    break;
                }
            }
            if car.distance >= end && !car.air && car.wait == 0. {
                cleared += 1;
            }
        }
        let window = cleared as f32 * DT;
        assert!(
            (0.20..=0.301).contains(&window),
            "gap at {start}: {window}s"
        );
    }
}

#[test]
fn barricade_slaloms_require_subsecond_choices_at_full_throttle() {
    let t = TRACKS.iter().find(|t| t.name == "BARRICADE").unwrap();
    let mut obstacles: Vec<_> = t.gaps.iter().chain(&t.blocks).map(|&(s, _)| s).collect();
    obstacles.sort_by(f32::total_cmp);
    let mut pairs = 0;
    for pair in obstacles.windows(2) {
        let spacing = pair[1] - pair[0];
        if spacing < FASTBACK.throttle_speed {
            pairs += 1;
        }
    }
    assert!(pairs >= 11);
}

#[test]
fn selected_chassis_controls_speed_and_overdrive_through_respawn() {
    let t = &TRACKS[0];
    for (model, chassis) in CHASSIS.iter().enumerate() {
        let mut cars = crate::grid(1, [model, 0, 0, 0]);
        let c = &mut cars[0];
        let gas = Input {
            gas: true,
            ..Input::default()
        };
        for _ in 0..160 {
            c.step(t, Input::default());
        }
        assert!((c.speed() / 3.6 - chassis.cruise).abs() < 0.01);
        for _ in 0..66 {
            c.step(t, gas);
        }
        assert!((c.speed() / 3.6 - chassis.throttle_speed).abs() < 0.01);
        assert_eq!(c.charge, 4.);
        c.step(
            t,
            Input {
                overdrive: true,
                ..gas
            },
        );
        assert_eq!(c.overdrive, chassis.duration);
        for _ in 0..40 {
            c.step(t, gas);
        }
        assert!((c.speed() / 3.6 - chassis.throttle_speed * chassis.multiplier).abs() < 0.01);
        c.place(t, 0., 0.);
        for _ in 0..120 {
            c.step(t, Input { brake: true, ..gas });
        }
        assert!((c.speed() / 3.6 - 24.).abs() < 0.01);
        assert!(!c.boosting());
        c.place(t, 10., t.width + 5.);
        for _ in 0..200 {
            c.step(t, Input::default());
        }
        assert_eq!(c.chassis.name, chassis.name);
    }
}

#[test]
fn tight_courses_reward_lifting_off() {
    for t in TRACKS
        .iter()
        .filter(|t| matches!(t.name.as_str(), "KNIFE EDGE" | "SWITCHBACK"))
    {
        let mut c = Car::new(2.);
        for _ in 0..6000 {
            let mut k = c.ai(t);
            k.gas = true;
            k.overdrive = c.overdrive == 0.;
            k.brake = false;
            c.step(t, k);
            if c.distance >= t.end() || c.wait > 0. {
                break;
            }
        }
        assert!(c.falls > 0, "{} was cleared at continuous throttle", t.name);
    }
}

#[test]
fn last_contact_depends_on_chassis_and_heading() {
    let t = &TRACKS[0];
    let (start, end) = t.gaps[0];
    for chassis in &CHASSIS {
        let mut c = Car::new(0.);
        c.chassis = chassis;
        let [w, tail, nose] = chassis.footprint;
        for side in [-1., 1.] {
            assert!(c.supported(t, side * (t.width + w - 0.01)));
            assert!(!c.supported(t, side * (t.width + w + 0.01)));
        }
        c.distance = start + tail - 0.01;
        assert!(c.supported(t, 0.));
        c.distance += 0.02;
        assert!(!c.supported(t, 0.));
        c.distance = end - nose + 0.01;
        assert!(c.supported(t, 0.));
        c.distance -= 0.02;
        assert!(!c.supported(t, 0.));
        c.distance = end - 2.;
        c.yaw = std::f32::consts::FRAC_PI_4;
        assert!(c.supported(t, 0.));
        assert!(!c.supported(t, t.width + 0.5));
        c.distance = 40.;
        c.yaw = std::f32::consts::FRAC_PI_2;
        assert!(c.supported(t, t.width + 2.));
    }
}

#[test]
fn can_launch_after_the_centre_passes_the_lip() {
    let t = &TRACKS[0];
    let (start, end) = t.gaps[0];
    let mut c = Car::new(0.);
    c.place(t, start, 0.);
    c.v = c.road.forward() * 60.;
    for i in 0..105 {
        c.step(
            t,
            Input {
                jump: i == 4,
                ..Default::default()
            },
        );
        assert_eq!(c.wait, 0.);
    }
    assert!(c.distance > end && !c.air && c.overdrive == 0.);
}

#[test]
fn off_road_flight_keeps_velocity_steering_and_trails_until_timeout() {
    let t = &TRACKS[0];
    let mut c = Car::new(t.width + 3.);
    c.v.z = 60.;
    c.overdrive = 0.8;
    c.step(t, Input::default());
    let takeoff = c.v;
    for i in 2..192 {
        c.step(
            t,
            Input {
                steer: 1.,
                ..Default::default()
            },
        );
        assert!(c.air && !c.jumped && c.wait == 0. && c.falls == 0);
        assert_eq!(c.v.z, takeoff.z);
        assert_eq!(c.v.x, takeoff.x);
        assert!(!c.trail.is_empty());
        if i == 40 {
            assert!(c.overdrive > 0. && c.yaw > 0.5 && c.thrust > 0.);
        }
    }
    c.step(t, Input::default());
    assert_eq!(c.falls, 1);
    assert!(!c.air && c.v == Vec3::ZERO && c.trail.is_empty());
}
#[test]
fn catching_the_edge_cancels_the_timer() {
    let t = &TRACKS[0];
    let mut c = Car::new(t.width + 1.6);
    c.v = vec3(-8., 0., 60.);
    c.step(t, Input::default());
    assert!(c.air);
    for _ in 0..200 {
        c.step(t, Input::default());
    }
    assert!(!c.air && c.airtime == 0. && c.falls == 0);
}
#[test]
fn crossing_below_the_finish_does_not_win() {
    let t = &TRACKS[0];
    let mut c = Car::new(0.);
    c.place(t, t.end() - 2., 0.);
    c.air = true;
    c.launch_up = c.road.up();
    c.p -= c.launch_up * 3.;
    c.v = c.road.forward() * 60.;
    for _ in 0..10 {
        tick(std::slice::from_mut(&mut c), t, [Input::default()]);
    }
    assert!(c.distance > t.end() && c.finish.is_none() && c.air);
}

#[test]
fn overlapping_cars_separate_without_repeated_kicks() {
    for speed in [0., 2.] {
        let mut a = Car::new(-1.);
        let mut b = Car::new(1.);
        a.v = vec3(-speed, 0., 60.);
        b.v = vec3(speed, 0., 60.);
        assert!(collide(&mut a, &mut b, &TRACKS[0]));
        assert!(!collide(&mut a, &mut b, &TRACKS[0]));
        assert_eq!((a.v.x, b.v.x, a.impact, b.impact), (-speed, speed, 0., 0.));
    }
}

#[test]
fn rear_quarter_hits_rotate_the_target_and_square_hits_do_not() {
    let t = &TRACKS[0];
    for side in [-1., 1.] {
        let mut a = Car::new(0.);
        let mut b = Car::new(0.);
        a.place(t, 20., -side * 2.5);
        b.place(t, 23.6, 0.);
        a.v = vec3(side * 9., 0., 60.);
        b.v = Vec3::Z * 60.;
        assert!(collide(&mut a, &mut b, t));
        assert!(b.spin * side < -1. && b.v.x * side > 0.);
        assert!((a.v.x + b.v.x - side * 9.).abs() < 0.001);
        for _ in 0..30 {
            b.step(t, Input::default());
        }
        assert!(b.yaw * side < -0.15 && b.spin.abs() < 1.);
    }
    let (mut a, mut b) = (Car::new(0.), Car::new(0.));
    b.place(t, 4.9, 0.);
    a.v.z = 72.;
    b.v.z = 60.;
    assert!(collide(&mut a, &mut b, t));
    assert_eq!((a.spin, b.spin), (0., 0.));
    assert!(a.v.z < 72. && b.v.z > 60.);
}

#[test]
fn short_runups_restart_beyond_the_gap_without_spending_boost() {
    for t in TRACKS.iter() {
        for &(start, end) in &t.gaps {
            let mut c = Car::new(0.);
            c.place(t, start - 5., t.width + 2.);
            c.charge = 0.;
            c.step(t, Input::default());
            assert!(c.air && c.wait == 0.);
            while c.air {
                c.step(t, Input::default());
            }
            assert_eq!(c.distance, end + 4., "{} {}", t.name, start);
            assert_eq!(c.v, Vec3::ZERO);
            assert_eq!(c.charge, 0.);
            assert!(c.supported(t, 0.));
            assert_eq!(c.restart_distance(t, start - 50.), start - 50.);
        }
    }
}

#[test]
fn recovery_keeps_the_passing_lane_clear() {
    let t = &TRACKS[0];
    let mut cars = [Car::new(0.), Car::new(0.)];
    cars[0].recover(30.);
    cars[0].wait = DT;
    cars[1].place(t, 29., 0.);
    cars[1].v.z = 60.;
    tick(&mut cars, t, [Input::default(); 2]);
    assert!(cars[0].p.x.abs() >= 2.7);
    assert_eq!(cars[0].v, Vec3::ZERO);
    assert_eq!(cars[1].impact, 0.);
}

#[test]
fn four_simultaneous_restarts_leave_room_on_the_narrowest_course() {
    let t = TRACKS
        .iter()
        .min_by(|a, b| a.width.total_cmp(&b.width))
        .unwrap();
    let mut cars = crate::grid(4, [0, 1, 2, 3]);
    for c in &mut cars {
        c.recover(20.);
        c.wait = DT;
    }
    tick(&mut cars, t, [Input::default(); 4]);
    for (i, c) in cars.iter().enumerate() {
        assert!(c.p.x.abs() + c.chassis.footprint[0] <= t.width);
        assert_eq!(c.v, Vec3::ZERO);
        for b in &cars[..i] {
            assert!((c.p.x - b.p.x).abs() >= 2.7);
        }
    }
}

#[test]
fn a_clean_pit_can_be_broken_off_by_braking() {
    let t = &TRACKS[0];
    let mut cars = crate::grid(2, [2, 4, 0, 0]);
    cars[0].place(t, 2., -2.5);
    cars[1].place(t, 5.75, 2.);
    for c in &mut cars {
        c.v = Vec3::Z * 60.;
    }
    for i in 0..156 {
        let steer = match i {
            48..64 => 1.,
            76..=155 => (-cars[0].yaw * 10. - cars[0].p.x * 0.25).clamp(-1., 1.),
            _ => 0.,
        };
        tick(
            &mut cars,
            t,
            [
                Input {
                    steer,
                    brake: (72..112).contains(&i),
                    ..Input::default()
                },
                Input::default(),
            ],
        );
    }
    assert!(cars[0].yaw.abs() < 0.1 && cars[0].p.x.abs() < 1.);
    assert!(cars[1].yaw < -0.15 && cars[1].p.x < 0.);
}

#[test]
fn finish_keeps_motion_and_trails_then_parks_each_car_separately() {
    let t = &TRACKS[0];
    let mut cars = crate::grid(4, [0; 4]);
    for (i, c) in cars.iter_mut().enumerate() {
        c.place(t, t.end() - 2. - i as f32 * 4., c.p.x);
        c.v = c.road.forward() * 60.;
    }
    let step = |cars: &mut [Car]| tick(cars, t, [Input::default(); 4]);
    for _ in 0..6 {
        step(&mut cars);
    }
    let time = cars[0].finish.unwrap();
    let samples = cars[0].trail.len();
    assert!(samples > 1 && cars[0].v.length() > 50.);
    step(&mut cars);
    assert!(cars[0].trail.len() > samples);
    for _ in 0..40 {
        step(&mut cars);
    }
    assert!(cars.iter().all(|c| c.finish.is_some()));
    assert!(!results_ready(&cars));
    for _ in 0..360 {
        step(&mut cars);
    }
    assert!(results_ready(&cars));
    assert_eq!(cars[0].finish, Some(time));
    assert_eq!(standings(&cars), [0, 1, 2, 3]);
    for (i, c) in cars.iter().enumerate() {
        assert_eq!(c.distance, t.end() + PARK);
        assert_eq!(c.v, Vec3::ZERO);
        assert!(c.trail.is_empty());
        assert!(cars[..i].iter().all(|other| other.p.distance(c.p) > 3.5));
    }
}

#[test]
fn airborne_finish_lands_on_each_courses_runout() {
    for t in TRACKS.iter() {
        let mut cars = [Car::new(0.)];
        cars[0].place(t, t.end() - 0.2, 0.);
        cars[0].v = cars[0].road.forward() * 60.;
        tick(
            &mut cars,
            t,
            [Input {
                jump: true,
                ..Input::default()
            }],
        );
        for _ in 0..20 {
            tick(&mut cars, t, [Input::default()]);
        }
        assert!(
            cars[0].finish.is_some() && cars[0].air && cars[0].height() > 0.,
            "{}",
            t.name
        );
        for _ in 0..340 {
            tick(&mut cars, t, [Input::default()]);
        }
        assert!(
            results_ready(&cars) && !cars[0].air && cars[0].height().abs() < 0.01,
            "{}",
            t.name
        );
    }
}

#[test]
fn offset_rear_hits_separate_instead_of_steering_together() {
    let t = &TRACKS[0];
    for offset in [0.4, 1., 1.8, 2.3, -0.4, -1., -1.8, -2.3] {
        let mut cars = crate::grid(2, [0; 4]);
        cars[0].place(t, 10., -offset / 2.);
        cars[1].place(t, 15.05, offset / 2.);
        cars[0].v = Vec3::Z * 82.;
        cars[1].v = Vec3::Z * 60.;
        for _ in 0..90 {
            tick(&mut cars, t, [Input::default(); 2]);
        }
        assert!(cars[0].p.x * offset < -offset * offset * 0.5);
        assert!(cars[1].p.x * offset > offset * offset * 0.5);
        assert!((cars[0].p.x + cars[1].p.x).abs() < 0.1);
    }
}

#[test]
fn moving_hazards_hit_at_the_rendered_position_and_leave_the_other_lane_open() {
    for t in TRACKS.iter() {
        for h in &t.hazards {
            if let Motion::Rotor { offset } = h.motion {
                let mut hits = 0;
                for i in 1..=360 {
                    let time = i as f32 * DT;
                    let mut c = Car::new(0.);
                    c.elapsed = time - DT;
                    c.place(t, h.at, offset);
                    c.step(t, Input::default());
                    let ang = h.angle(time);
                    if ang.abs() < 0.12 {
                        assert!(c.exploded)
                    }
                    if ang.abs() > 0.5 {
                        assert!(!c.exploded)
                    }
                    hits += usize::from(c.exploded);
                    let mut pass = Car::new(0.);
                    pass.elapsed = time - DT;
                    pass.place(t, h.at, -offset);
                    pass.step(t, Input::default());
                    assert_eq!(pass.wait, 0.);
                }
                assert!(hits > 0 && hits < 360);
                continue;
            }
            for time in [0.2, 0.8, 1.6, 2.3] {
                let (x, y) = h.pose(time);
                let mut c = Car::new(0.);
                c.elapsed = time - DT;
                c.place(t, h.at, x);
                c.step(t, Input::default());
                assert_eq!(
                    c.exploded,
                    y < 1.55 + crate::track::BALL_RADIUS,
                    "{} {} {time}",
                    t.name,
                    h.at
                );
                let mut pass = Car::new(0.);
                pass.elapsed = time - DT;
                pass.place(t, h.at, -x.signum() * 7.);
                pass.step(t, Input::default());
                assert_eq!(pass.wait, 0.);
            }
        }
    }
}

#[test]
fn glancing_contact_conserves_linear_momentum_and_dissipates_energy() {
    let t = &TRACKS[0];
    for angle in [-0.45, -0.2, 0., 0.2, 0.45] {
        let (mut a, mut b) = (Car::new(-1.), Car::new(1.));
        b.place(t, 1.2, 1.);
        a.yaw = angle;
        a.v = vec3(8., 0., 70.);
        b.v = vec3(-5., 0., 60.);
        let energy = |c: &Car| {
            c.v.length_squared() + c.spin * c.spin / Hull::new(c, Vec3::Y).inverse_inertia()
        };
        let before = energy(&a) + energy(&b);
        let sum = a.v + b.v;
        assert!(collide(&mut a, &mut b, t));
        assert!((sum - a.v - b.v).length() < 0.0001);
        assert!(energy(&a) + energy(&b) < before);
    }
}

#[test]
fn strips_give_each_driver_a_free_chassis_boost_once() {
    for t in TRACKS.iter() {
        for strip in &t.strips {
            for chassis in &CHASSIS {
                let mut car = Car::new(0.);
                car.chassis = chassis;
                car.place(t, strip.at, strip.offset);
                car.v = car.road.forward() * 60.;
                car.charge = 0.;
                car.step(t, Input::default());
                assert_eq!(car.strip_boost, chassis.duration);
                assert!(car.overdrive == 0. && car.speed() > 216.);
                assert!(car.trail.front().unwrap().boost);
                car.step(t, Input::default());
                assert_eq!(car.strip_boost, chassis.duration - DT);
                assert_eq!(car.charge, 0.);
            }
        }
    }
}

#[test]
fn strip_entry_respects_braking_air_and_lane() {
    let t = TRACKS.iter().find(|t| t.name == "ORBITAL").unwrap();
    let pad = &t.strips[0];
    for (lane, jump, brake) in [
        (0., false, false),
        (pad.offset, true, false),
        (pad.offset, false, true),
    ] {
        let mut c = Car::new(0.);
        c.place(t, pad.at - 2., lane);
        c.v = c.road.forward() * 60.;
        c.step(
            t,
            Input {
                jump,
                ..Default::default()
            },
        );
        for i in 0..65 {
            c.step(
                t,
                Input {
                    brake: brake && i < 8,
                    ..Default::default()
                },
            );
            assert!(!c.boosting());
        }
        assert!(c.distance > pad.at + crate::track::BoostStrip::LENGTH);
    }
}

#[test]
fn strip_and_overdrive_stack_in_either_order_or_together() {
    let t = TRACKS.iter().find(|t| t.name == "ORBITAL").unwrap();
    let pad = &t.strips[0];
    for delay in [-12, 0, 12] {
        let mut c = Car::new(0.);
        c.place(t, pad.at, pad.offset);
        c.v = c.road.forward() * FASTBACK.boost_speed();
        if delay < 0 {
            c.overdrive = FASTBACK.duration + delay as f32 * DT;
            c.charge -= 1.;
        }
        for i in 0..42 {
            c.step(
                t,
                Input {
                    overdrive: i >= delay,
                    ..Default::default()
                },
            );
        }
        assert!(c.stacked());
        assert_eq!(c.charge, 3.);
        assert!((c.v.length() - FASTBACK.boost_speed() * 1.2).abs() < 0.1);
        if delay == 0 {
            c.step(
                t,
                Input {
                    brake: true,
                    ..Default::default()
                },
            );
            assert!(!c.boosting());
        } else {
            let mut remaining = c.overdrive.min(c.strip_boost);
            while remaining > 0. {
                c.step(
                    t,
                    Input {
                        overdrive: true,
                        ..Default::default()
                    },
                );
                remaining -= DT;
            }
            assert_eq!(c.overdrive > 0., delay > 0);
            assert_eq!(c.strip_boost > 0., delay < 0);
            assert!(c.v.length() > FASTBACK.boost_speed());
            assert_eq!(c.charge, 3.);
        }
    }
}

#[test]
fn shared_strip_only_stacks_for_the_driver_using_overdrive() {
    let t = TRACKS.iter().find(|t| t.name == "ORBITAL").unwrap();
    let pad = &t.strips[0];
    let mut cars = crate::grid(2, [0; 4]);
    for (i, c) in cars.iter_mut().enumerate() {
        c.place(t, pad.at - 3. - i as f32 * 9., pad.offset);
        c.v = c.road.forward() * FASTBACK.boost_speed();
    }
    for _ in 0..36 {
        tick(
            &mut cars,
            t,
            [
                Input {
                    overdrive: true,
                    ..Default::default()
                },
                Input::default(),
            ],
        );
    }
    assert!(cars[0].stacked());
    assert_eq!(cars[0].charge, 3.);
    assert!(cars[1].strip_boost > 0. && !cars[1].stacked());
    assert_eq!(cars[1].charge, 4.);
    assert!((cars[0].speed() / cars[1].speed() - 1.2).abs() < 0.001);
}
