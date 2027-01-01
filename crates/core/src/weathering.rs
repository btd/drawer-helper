//! Draws effects over a painted picture. Each has a fixed pattern in the whole picture, and strokes
//! only decide where it is seen. So brushing on never changes what is there already.

use std::sync::Arc;

use image::RgbImage;

use crate::{
    colour::{Lab, screen_rgb},
    effects::{self, Effect, HowMuch},
    ground::Ground,
    model::{cores, on_threads},
    painting::{
        Coats, GRAIN_SIDE, Mixed, best_square, cut_out, grey_copy, mixed, painted, random,
        smooth_noise,
    },
    relief::{Place, Relief, rise},
    strokes::{Cover, Rect, Stroke},
};

const ROWS: u32 = 32;

/// How an effect shows on an area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shows {
    #[default]
    No,
    Yes,
    /// The area is metal, which can be seen in chips.
    OnMetal,
}

/// An effect in one picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub effect: Effect,
    pub how_much: HowMuch,
    /// The colour of its first step.
    pub colour: Lab,
    /// That of the second, if it has one.
    pub second: Option<Lab>,
    /// For each area of the ground.
    pub shows: Vec<Shows>,
    /// `None` shows it everywhere.
    pub strokes: Option<Vec<Stroke>>,
}

impl Layer {
    /// The same lightness without colour.
    #[must_use]
    pub fn grey(mut self) -> Self {
        for colour in [Some(&mut self.colour), self.second.as_mut()] {
            colour
                .into_iter()
                .for_each(|c| *c = Lab::new(c.l, 0.0, 0.0));
        }
        self
    }

    /// Where it may be seen.
    fn pixels(&self, ground: &Ground) -> Vec<u32> {
        let part = self.bounds(ground.size());
        let cover = |strokes: &Vec<Stroke>| Cover::of(strokes, ground.size(), part);
        let cover = self.strokes.as_ref().map(cover);
        let rows =
            (part.top..part.bottom).flat_map(|y| (part.left..part.right).map(move |x| (x, y)));
        let seen = rows.filter(|(x, y)| {
            let area = ground.area(*x, *y).and_then(|a| self.shows.get(a));
            let covered = cover.as_ref().is_none_or(|c| c.at(*x, *y) > 0.0);
            covered && area.is_some_and(|shows| *shows != Shows::No)
        });
        seen.map(|(x, y)| y * ground.size().0 + x).collect()
    }

    /// The part of a picture that it can change.
    pub fn bounds(&self, size: (u32, u32)) -> Rect {
        match &self.strokes {
            None => Rect::whole(size),
            Some(strokes) => {
                let none = Rect {
                    right: 0,
                    bottom: 0,
                    ..Rect::whole(size)
                };
                let bounds = strokes.iter().map(|s| s.bounds(size));
                bounds.fold(none, Rect::with)
            }
        }
    }
}

/// A painted picture with effects, the later ones on top.
pub fn weathered(clean: &RgbImage, ground: &Ground, layers: &[Layer]) -> RgbImage {
    let mut picture = clean.clone();
    let bounds = layers.iter().map(|l| l.bounds(ground.size()));
    if let Some(part) = bounds.reduce(Rect::with) {
        weather(&mut picture, clean, ground, layers, part);
    }
    picture
}

/// What is painted on a picture.
#[derive(Clone, Copy, Debug)]
pub struct Paintwork<'a> {
    pub coats: &'a Coats<'a>,
    /// Effects, the later ones on top. They know the areas in the order of `coats`.
    pub layers: &'a [Layer],
    /// Of the picture, if it has a shape.
    pub relief: Option<&'a Relief>,
    /// How far from above it is seen, in degrees.
    pub above: f64,
}

impl Paintwork<'_> {
    /// The picture in grey with painted areas, without effects.
    pub fn clean(&self, picture: &RgbImage) -> RgbImage {
        painted(picture, self.coats, self.relief)
    }

    /// The picture in grey with painted areas and effects.
    pub fn on(&self, picture: &RgbImage) -> RgbImage {
        self.add(picture, self.clean(picture), self.layers)
    }

    /// The same in black and white.
    pub fn in_grey(&self, picture: &RgbImage) -> RgbImage {
        let layers: Vec<_> = self.layers.iter().cloned().map(Layer::grey).collect();
        self.add(
            picture,
            grey_copy(picture, self.coats, self.relief),
            &layers,
        )
    }

    fn add(&self, picture: &RgbImage, clean: RgbImage, layers: &[Layer]) -> RgbImage {
        if layers.is_empty() {
            return clean;
        }
        weathered(&clean, &self.ground(picture), layers)
    }

    /// What effects are painted on.
    pub fn ground(&self, picture: &RgbImage) -> Ground {
        let areas: Vec<_> = self.coats.iter().map(|(_, outlines)| *outlines).collect();
        Ground::new(picture, &areas, self.relief, self.above)
    }
}

/// A small picture of each layer alone, where it shows best. `None` if it shows nowhere.
pub fn each_alone(clean: &RgbImage, ground: &Ground, layers: &[Layer]) -> Vec<Option<RgbImage>> {
    let alone = |layer: &Layer| {
        let painted = weathered(clean, ground, std::slice::from_ref(layer));
        let square = best_square(clean, &[&painted], &layer.pixels(ground))?;
        Some(cut_out(&painted, square))
    };
    layers.iter().map(alone).collect()
}

/// The same place with a little, some and a lot of an effect. `None` if it shows nowhere.
pub fn amounts(
    clean: &RgbImage,
    ground: &Ground,
    layer: &Layer,
) -> Option<[RgbImage; HowMuch::ALL.len()]> {
    let painted = HowMuch::ALL.map(|how_much| {
        let layer = Layer {
            how_much,
            ..layer.clone()
        };
        weathered(clean, ground, &[layer])
    });
    let [little, some, lot] = &painted;
    let square = best_square(clean, &[little, some, lot], &layer.pixels(ground))?;
    Some(painted.map(|p| cut_out(&p, square)))
}

/// Draws one part of a picture again. `clean` is the painted picture without effects.
pub fn weather(
    picture: &mut RgbImage,
    clean: &RgbImage,
    ground: &Ground,
    layers: &[Layer],
    part: Rect,
) {
    if part.is_empty() {
        return;
    }
    let layers: Vec<_> = layers.iter().map(|l| Drawn::new(l, ground, part)).collect();
    let bands: Vec<Rect> = (part.top..part.bottom)
        .step_by(ROWS as usize)
        .map(|top| Rect {
            top,
            bottom: (top + ROWS).min(part.bottom),
            ..part
        })
        .collect();
    let drawn = on_threads(&bands, cores(), |band| {
        let places =
            (band.top..band.bottom).flat_map(|y| (band.left..band.right).map(move |x| [x, y]));
        let places: Vec<_> = places.collect();
        let colour = |[x, y]: &[u32; 2]| clean.get_pixel(*x, *y).0.map(f32::from);
        let mut colours: Vec<Mixed> = places.iter().map(colour).collect();
        for layer in &layers {
            layer.put_on(&mut colours, &places, *band);
        }
        let on_screen = |c: Mixed| c.map(|v| v.round().clamp(0.0, 255.0) as u8);
        colours.into_iter().flat_map(on_screen).collect::<Vec<u8>>()
    });
    let wide = part.width() as usize * 3;
    let rows = drawn.iter().flat_map(|band| band.chunks(wide));
    for (y, row) in (part.top..part.bottom).zip(rows) {
        let from = (y as usize * clean.width() as usize + part.left as usize) * 3;
        let to = &mut picture.as_flat_samples_mut().samples[from..from + wide];
        to.copy_from_slice(row);
    }
}

/// A layer with everything that its pattern is made of.
struct Drawn<'a> {
    layer: &'a Layer,
    ground: &'a Ground,
    cover: Option<Cover>,
    colour: Mixed,
    second: Option<Mixed>,
    /// Only for rust.
    runs: Option<Arc<Vec<u8>>>,
    /// Pixels of the ground to those of its patterns.
    by: f32,
}

/// A pixel, and the same place in the patterns.
#[derive(Clone, Copy)]
struct Spot {
    at: [u32; 2],
    x: f32,
    y: f32,
}

impl Spot {
    fn noise(self, size: f32, shift: [f32; 2]) -> f32 {
        // Slanted, so that no border follows the rows of the picture.
        let (x, y) = (0.8 * self.x + 0.6 * self.y, 0.8 * self.y - 0.6 * self.x);
        smooth_noise(x / size + shift[0], y / size + shift[1])
    }

    /// Patches with a ragged border.
    fn cloud(self) -> f32 {
        0.45 * self.noise(60.0, [0.0; 2])
            + 0.33 * self.noise(22.0, [9.0, 0.0])
            + 0.22 * self.noise(7.0, [0.0, 5.0])
    }

    fn grain(self) -> f32 {
        self.noise(2.0, [0.0; 2])
    }
}

/// Darker in the shade, so that the shape can still be seen.
fn shaded(colour: Mixed, light: f32) -> Mixed {
    colour.map(|v| v * (0.72 + 0.35 * light))
}

fn darker(colour: Mixed, by: f32) -> Mixed {
    colour.map(|v| v * by)
}

/// Both ends of a range that moves down with the amount.
fn less(range: [f32; 2], more: [f32; 2], amount: f32) -> [f32; 2] {
    [range[0] - more[0] * amount, range[1] - more[1] * amount]
}

impl<'a> Drawn<'a> {
    fn new(layer: &'a Layer, ground: &'a Ground, part: Rect) -> Self {
        let on_screen = |colour: Lab| screen_rgb(colour).map(f32::from);
        let goes = || {
            let shows = layer.shows.iter();
            shows.map(|s| *s != Shows::No).collect::<Vec<_>>()
        };
        let strokes = layer.strokes.as_ref();
        Self {
            layer,
            ground,
            cover: strokes.map(|s| Cover::of(s, ground.size(), part)),
            colour: on_screen(layer.colour),
            second: layer.second.map(on_screen),
            runs: (layer.effect == Effect::Rust).then(|| ground.runs_down(&goes())),
            by: GRAIN_SIDE / ground.size().0.max(ground.size().1) as f32,
        }
    }

    fn put_on(&self, colours: &mut [Mixed], places: &[[u32; 2]], band: Rect) {
        let drops = (self.layer.effect == Effect::Blood).then(|| self.drops(band));
        for (index, (colour, [x, y])) in colours.iter_mut().zip(places).enumerate() {
            let area = self.ground.area(*x, *y);
            let shows = area.and_then(|a| self.layer.shows.get(a)).copied();
            let shows = shows.unwrap_or_default();
            let cover = self.cover.as_ref().map_or(1.0, |c| c.at(*x, *y));
            if shows == Shows::No || cover <= 0.0 {
                continue;
            }
            let spot = Spot {
                at: [*x, *y],
                x: (*x as f32 + 0.5) * self.by,
                y: (*y as f32 + 0.5) * self.by,
            };
            let place = self.ground.place(*x, *y);
            let (own, share) = match &drops {
                Some(drops) => (self.blood(place), 0.95 * drops[index]),
                None => self.pattern(spot, place, shows),
            };
            *colour = mixed(*colour, own, share * cover);
        }
    }

    /// The colour at a place, and how much of it covers what is below.
    fn pattern(&self, spot: Spot, place: Place, shows: Shows) -> (Mixed, f32) {
        let amount = self.layer.how_much.share();
        match self.layer.effect {
            Effect::Glaze => {
                let shade = effects::GLAZE_SHADE + effects::GLAZE_SHADE_MORE * amount;
                let even = effects::GLAZE + effects::GLAZE_MORE * amount;
                (self.colour, even + shade * rise(0.75, 0.25, place.light))
            }
            Effect::Chips => {
                let patch = 0.55 * spot.noise(5.0, [0.0; 2]) + 0.45 * spot.noise(14.0, [0.0; 2]);
                let rare = effects::CHIPS - effects::CHIPS_MORE * amount;
                let chip = 0.5 * place.edge.min(0.5) + 0.9 * (patch - rare);
                let share = rise(0.0, 0.05, chip) * rise(0.05, 0.3, place.edge);
                let colour = match self.second.filter(|_| shows == Shows::OnMetal) {
                    Some(metal) => {
                        let [from, to] = effects::CHIPS_METAL;
                        let inside = rise(from, to, spot.noise(4.0, [3.0, 0.0]));
                        mixed(self.colour, metal, inside)
                    }
                    None => self.colour,
                };
                (colour, share)
            }
            Effect::Rust => {
                let [x, y] = spot.at;
                let at = (y * self.ground.size().0 + x) as usize;
                let run = self.runs.as_ref().map_or(0, |runs| runs[at]);
                let [from, to] = less(effects::RUST_LANES, [effects::RUST_LANES_MORE; 2], amount);
                let lane = 0.7 * smooth_noise(spot.x / 4.5, spot.y / 160.0)
                    + 0.3 * smooth_noise(spot.x / 14.0, 3.0);
                let run = f32::from(run) / 255.0 * rise(from, to, lane);
                let cloud = spot.cloud();
                let [from, to] = less(
                    effects::RUST_PATCHES,
                    [effects::RUST_PATCHES_MORE; 2],
                    amount,
                );
                let patch = rise(0.4, 0.8, place.hollow) * rise(from, to, cloud);
                let light = self.second.unwrap_or(self.colour);
                let share = (1.7 * spot.grain() * cloud).min(1.0);
                (
                    mixed(self.colour, light, share),
                    (0.75 * run + 0.55 * patch).min(0.92),
                )
            }
            Effect::Mud => {
                let (cloud, grain) = (spot.cloud(), spot.grain());
                let [from, to] = less(effects::MUD, effects::MUD_MORE, amount);
                let patch = rise(from, to, cloud + 0.28 * place.hollow);
                let wet = darker(self.colour, 0.75);
                let colour = mixed(wet, self.colour, f32::midpoint(grain, cloud));
                (
                    shaded(colour, place.light).map(|v| 1.1 * v),
                    (patch * (0.75 + 0.25 * grain)).min(0.95),
                )
            }
            Effect::Blood => (self.colour, 0.0),
        }
    }

    fn blood(&self, place: Place) -> Mixed {
        mixed(darker(self.colour, 0.45), self.colour, place.light)
    }

    /// How much of each pixel in the band is covered by drops. They are drawn one by one, because
    /// most places are far from all.
    fn drops(&self, band: Rect) -> Vec<f32> {
        const SIDE: f32 = effects::BLOOD_SQUARE;
        let wide = band.width() as usize;
        let mut covered = vec![0.0_f32; wide * band.height() as usize];
        let amount = self.layer.how_much.share();
        let kept = effects::BLOOD + effects::BLOOD_MORE * amount;
        let [least, more] = effects::BLOOD_DROPS;
        // A large drop runs down up to six times its size.
        let reach = least + more + 2.0;
        let squares = |from: u32, to: u32, before: f32| {
            let first = (from as f32 * self.by - before) / SIDE;
            let last = (to as f32 * self.by + reach) / SIDE;
            first.floor() as i32..=last.floor() as i32
        };
        for row in squares(band.top, band.bottom, 7.0 * reach) {
            for column in squares(band.left, band.right, reach) {
                for number in 0..3 {
                    let chance = |of: i32| {
                        random(
                            column * 31 + number * 7 + of * 101,
                            row * 57 + of * 13 + number,
                        )
                    };
                    if chance(9) > kept {
                        continue;
                    }
                    let drop = Drop {
                        x: (column as f32 + chance(1)) * SIDE,
                        y: (row as f32 + chance(2)) * SIDE,
                        size: least + more * chance(3).powi(3),
                        longer: 2.0 + 4.0 * chance(6),
                    };
                    self.draw(&drop, band, &mut covered);
                }
            }
        }
        covered
    }

    fn draw(&self, drop: &Drop, band: Rect, covered: &mut [f32]) {
        let size = drop.size;
        let runs = if size > effects::BLOOD_RUNS {
            self.ground.shortened(size * drop.longer)
        } else {
            0.0
        };
        // The border is uneven by less than half of the size.
        let around = 1.5 * size + 1.0;
        let pixel = |v: f32, least: u32, most: u32| (v / self.by).clamp(least as f32, most as f32);
        let left = pixel(drop.x - around, band.left, band.right).floor() as u32;
        let right = pixel(drop.x + around, band.left, band.right).ceil() as u32;
        let top = pixel(drop.y - around, band.top, band.bottom).floor() as u32;
        let bottom = pixel(drop.y + around.max(runs), band.top, band.bottom).ceil() as u32;
        for y in top..bottom {
            for x in left..right {
                let (across, down) = ((x as f32 + 0.5) * self.by, (y as f32 + 0.5) * self.by);
                let uneven = smooth_noise(across / 5.0, down / 5.0) - 0.5;
                let away = (across - drop.x).hypot(down - drop.y) + uneven * size * 0.8;
                let mut share = rise(size, 0.8 * size, away);
                let below = down - drop.y;
                if below > 0.0 && below < runs {
                    let half = 0.24 * size * (1.0 - 0.4 * below / runs);
                    share = share.max(rise(half + 1.0, half - 0.5, (across - drop.x).abs()));
                }
                let at = (y - band.top) as usize * band.width() as usize + (x - band.left) as usize;
                covered[at] = covered[at].max(share);
            }
        }
    }
}

/// A drop at a place of the pattern.
struct Drop {
    x: f32,
    y: f32,
    size: f32,
    /// How far it runs down if it is large, in its sizes.
    longer: f32,
}
