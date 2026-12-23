use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::text::FontSource;
use helsinking_sim::{Item, Race, RaceConfig, Racer, Track, TrackId};

use crate::models::{boat, racer, things};
use crate::palette::{INK, Ink, PAPER};
use crate::portrait::{self, Pose};
use crate::shape::Shape;
use crate::textures::data_image;

pub const MELTING: [&str; 6] = ["1979", "2009", "2019", "2030", "2040", "2050"];
const MAP_SIZE: usize = 160;
const STICKER: usize = 144;

#[derive(Resource, Clone)]
pub struct Look {
    pub text: Handle<Font>,
    pub melted: Vec<Handle<Font>>,
    pub items: Vec<Handle<Image>>,
    pub racers: Vec<Handle<Image>>,
    pub maps: Vec<Chart>,
}

#[derive(Clone, Debug)]
pub struct Chart {
    pub image: Handle<Image>,
    low: Vec2,
    span: f32,
}

impl Chart {
    pub fn share(&self, at: Vec2, mirrored: bool) -> Vec2 {
        let at = if mirrored { Vec2::new(-at.x, at.y) } else { at };
        let share = (at - self.low) / self.span;
        if mirrored { Vec2::new(1.0 - share.x, share.y) } else { share }
    }
}

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "fonts/helsinking-text.ttf");
        embedded_asset!(app, "fonts/climate-crisis-1979.ttf");
        embedded_asset!(app, "fonts/climate-crisis-2009.ttf");
        embedded_asset!(app, "fonts/climate-crisis-2019.ttf");
        embedded_asset!(app, "fonts/climate-crisis-2030.ttf");
        embedded_asset!(app, "fonts/climate-crisis-2040.ttf");
        embedded_asset!(app, "fonts/climate-crisis-2050.ttf");
        app.add_systems(PreStartup, gather);
    }
}

pub fn item_portrait(item: Item) -> Shape {
    things::item(item)
}

pub fn racer_portrait(who: Racer) -> Shape {
    let whole = racer::racer(who);
    let mut bust = Shape::new();
    bust.add(&whole, bevy::math::Affine3A::IDENTITY);
    bust.keep(|p| p.y > 0.30 && p.z < 0.45);
    bust
}

fn gather(mut commands: Commands, server: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    let font = |name: &str| server.load(format!("embedded://helsinking_view/fonts/{name}.ttf"));
    let items = Item::ALL
        .map(|item| {
            images.add(portrait::image(&item_portrait(item), Pose::three_quarter(0.35, 0.35), STICKER))
        })
        .to_vec();
    let racers = Racer::ALL
        .map(|who| {
            images.add(portrait::image(&racer_portrait(who), Pose::three_quarter(2.72, 0.12), STICKER))
        })
        .to_vec();
    let maps = TrackId::ALL.map(|id| chart(&Race::new(&RaceConfig::demo(id, 1)).track, &mut images)).to_vec();
    commands.insert_resource(Look {
        text: font("helsinking-text"),
        melted: MELTING.iter().map(|year| font(&format!("climate-crisis-{year}"))).collect(),
        items,
        racers,
        maps,
    });
}

fn chart(track: &Track, images: &mut Assets<Image>) -> Chart {
    let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
    for sample in &track.samples {
        (low, high) = (low.min(sample.position), high.max(sample.position));
    }
    let span = (high - low).max_element() * 1.12;
    let low = (low + high) / 2.0 - span / 2.0;
    let pixel = span / MAP_SIZE as f32;
    let (line, rim) = (pixel * 3.4, pixel * 6.0);
    let mut paint = Vec::with_capacity(MAP_SIZE * MAP_SIZE);
    for i in 0..MAP_SIZE * MAP_SIZE {
        let at = low + (Vec2::new((i % MAP_SIZE) as f32, (i / MAP_SIZE) as f32) + 0.5) * pixel;
        let count = track.samples.len();
        let nearest = (0..count)
            .map(|k| {
                let (a, b) = (track.samples[k].position, track.samples[(k + 1) % count].position);
                let t = ((at - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                at.distance(a.lerp(b, t))
            })
            .fold(f32::MAX, f32::min);
        let inner = ((line - nearest) / pixel + 0.5).clamp(0.0, 1.0);
        let outer = ((rim - nearest) / pixel + 0.5).clamp(0.0, 1.0);
        let [paper, ink] = [PAPER.array(), INK.array()];
        paint.push(std::array::from_fn(|c| match c {
            3 => outer * (0.72 + 0.28 * inner),
            _ => ink[c] + (paper[c] - ink[c]) * inner,
        }));
    }
    let bytes = portrait::srgb_bytes(&paint);
    let image = images.add(data_image(MAP_SIZE, MAP_SIZE, TextureFormat::Rgba8UnormSrgb, bytes, false));
    Chart { image, low, span }
}

pub type Lettering = (Text, TextFont, TextColor, TextLayout);

impl Look {
    pub fn loud(&self, words: impl Into<String>, size: f32, ink: Ink) -> Lettering {
        lettering(words.into(), self.melted[0].clone(), size, ink)
    }

    pub fn plain(&self, words: impl Into<String>, size: f32, ink: Ink) -> Lettering {
        lettering(words.into(), self.text.clone(), size, ink)
    }

    pub fn melting(&self, words: impl Into<String>, stage: usize, size: f32, ink: Ink) -> Lettering {
        lettering(words.into(), self.melted[stage.min(MELTING.len() - 1)].clone(), size, ink)
    }

    pub fn item(&self, item: Item) -> Handle<Image> {
        let index = Item::ALL.iter().position(|&other| other == item).unwrap_or(0);
        self.items[index].clone()
    }

    pub fn face(&self, racer: Racer) -> Handle<Image> {
        self.racers[racer as usize].clone()
    }

    pub fn map(&self, track: TrackId) -> &Chart {
        &self.maps[track as usize]
    }
}

fn lettering(words: String, font: Handle<Font>, size: f32, ink: Ink) -> Lettering {
    (
        Text::new(words),
        TextFont { font: FontSource::Handle(font), font_size: FontSize::Vh(size), ..default() },
        TextColor(ink.color()),
        TextLayout::no_wrap(),
    )
}

pub fn drop_shadow() -> BoxShadow {
    BoxShadow::new(INK.color().with_alpha(0.55), vh(0.0), vh(1.0), vh(0.0), vh(0.0))
}

pub fn round(radius: f32) -> BorderRadius {
    BorderRadius::all(vh(radius))
}

pub fn paddle(boat_of: Racer) -> Ink {
    boat::livery(boat_of).hull
}
