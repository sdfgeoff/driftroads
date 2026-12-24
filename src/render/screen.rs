//! Viewport selection and overlays for a complete frame.
use super::*;
use crate::Session;

impl Render {
    pub fn frame(&mut self, game: &Session, (w, h): (u32, u32)) {
        self.timings.begin(&self.gl, "Frame setup");
        let t = &TRACKS[game.level];
        let cars = &game.cars;
        unsafe {
            self.gl
                .clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        if self.reference.is_some() {
            self.view([0, 0, w as i32, h as i32], t, cars, 0, true);
            return;
        }
        let count = if (game.menu && self.rig.page != Page::Cars)
            || (!game.menu && (game.paused || game.finished))
        {
            1
        } else {
            game.players
        };
        if !game.menu {
            self.prepare_race(t, cars);
        }
        let order = standings(cars);
        for i in 0..count {
            let id = if game.menu && self.rig.page == Page::Inspect {
                self.rig.player
            } else if !game.menu && game.finished {
                order[0]
            } else {
                i
            };
            let [x, y, vw, vh] = viewport(i, count, (w, h));
            let width = 720. * vw as f32 / vh as f32;
            let bottom = h as i32 - y - vh;
            if game.menu && matches!(self.rig.page, Page::Map | Page::Controls | Page::Settings) {
                unsafe {
                    self.gl.viewport(x, bottom, vw, vh);
                }
            } else {
                self.view([x, bottom, vw, vh], t, cars, id, game.menu);
            }
            self.timings.begin(&self.gl, "HUD");
            if game.menu {
                self.menu(width, game.level, game.players, id);
            } else {
                let c = &cars[id];
                if !game.paused && !game.finished && (!self.rig.cockpit[id] || c.wait > 0.) {
                    self.gauge(width, c);
                }
                let rank = order.iter().position(|&n| n == id).unwrap() + 1;
                if !game.finished {
                    let tint = TINT[id];
                    self.rect(0., 0., width, 61., 0x07081a);
                    self.rect(20., 48., width - 40., 2., 0x313052);
                    self.text(20., 16., 2.4, &format!("P{}   {}", id + 1, t.name), tint);
                    self.text(
                        width - 158.,
                        16.,
                        2.4,
                        &format!("{:06.2}", c.finish.unwrap_or(game.time).max(0.)),
                        WHITE,
                    );
                    if !game.paused {
                        for x in [width - 38., width - 28.] {
                            self.rect(x, 16., 5., 18., WHITE);
                        }
                    }
                    for (n, car) in cars.iter().enumerate() {
                        self.rect(
                            20.,
                            45. + n as f32 * 5.,
                            (width - 40.) * (car.progress() / t.end()).clamp(0., 1.),
                            3.,
                            TINT[n],
                        );
                    }
                    self.center(
                        width / 2.,
                        17.,
                        2.,
                        &format!("{} / {}", rank, cars.len()),
                        WHITE,
                    );
                    if !game.paused && c.boosting() && c.finish.is_none() {
                        self.center(
                            width * 0.5,
                            87.,
                            2.5,
                            if c.stacked() {
                                "STRIP + OVERDRIVE"
                            } else if c.strip_boost > 0. {
                                "STRIP BOOST"
                            } else {
                                "OVERDRIVE"
                            },
                            GOLD,
                        );
                        for (remaining, y, color) in [
                            (c.strip_boost, 116., GOLD),
                            (c.overdrive, if c.stacked() { 122. } else { 116. }, 0x54efff),
                        ] {
                            if remaining > 0. {
                                self.rect(
                                    width * 0.5 - 80.,
                                    y,
                                    160. * remaining / c.chassis.duration,
                                    3.,
                                    color,
                                );
                            }
                        }
                    }
                }
                if game.paused {
                    self.rect(0., 0., width, 720., 0x06091b);
                    self.uv_overlay();
                }
                let msg = if game.paused {
                    "PAUSED".into()
                } else if game.finished {
                    if game.players == 1 && order[0] == 1 {
                        "CPU WINS".into()
                    } else {
                        format!("P{} WINS", order[0] + 1)
                    }
                } else if c.finish.is_some() {
                    format!("FINISHED  #{}", rank)
                } else if game.time < 0. {
                    format!("{}", (-game.time).ceil())
                } else if c.yaw.cos() < -0.1 && c.wait <= 0. {
                    "WRONG WAY".into()
                } else if game.time < 0.6 {
                    "GO".into()
                } else {
                    String::new()
                };
                if !msg.is_empty() {
                    let size = (width / 100.).min(4.5);
                    let y = if game.finished { 24. } else { 152. };
                    self.rect(width / 2. - 190., y, 380., 62., 0x08091d);
                    self.center(width / 2., y + 14., size, &msg, WHITE);
                }
                if game.finished || game.paused {
                    let size = (width / 520.).min(1.);
                    let x = width * 0.5 - 210. * size;
                    let row = action_row(game.finished);
                    let labels = if game.finished {
                        for (place, &n) in order.iter().enumerate() {
                            let y = row + 66. + place as f32 * 42.;
                            let who = if game.players == 1 && n == 1 {
                                "CPU".into()
                            } else {
                                format!("P{}", n + 1)
                            };
                            self.rect(x, y, 414. * size, 39., 0x070914);
                            self.text(
                                x + 18. * size,
                                y + 11.,
                                2.1 * size,
                                &format!("{}     {}", place + 1, who),
                                TINT[n],
                            );
                            self.text(
                                x + 263. * size,
                                y + 11.,
                                2.1 * size,
                                &format!("{:.3} s", cars[n].finish.unwrap()),
                                WHITE,
                            );
                        }
                        ["Rematch", "Next map", "Menu"]
                    } else {
                        ["Resume", "Restart", "Menu"]
                    };
                    for (n, label) in labels.iter().enumerate() {
                        let left = x + n as f32 * 140. * size;
                        self.rect(
                            left,
                            row,
                            134. * size,
                            52.,
                            if n == 0 { CY } else { 0x070914 },
                        );
                        self.text(
                            left + 14. * size,
                            row + 18.,
                            2.05 * size,
                            label,
                            if n == 0 { 0x070914 } else { WHITE },
                        );
                    }
                }
                if count > 1 {
                    self.rect(0., 0., width, 3., 0x08091d);
                    self.rect(0., 0., 3., 720., 0x08091d);
                }
            }
            self.hud(width);
            self.timings.end(&self.gl);
        }
    }
}
