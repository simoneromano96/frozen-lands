use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext},
    prelude::*,
    reflect::TypePath,
};
use serde::Deserialize;
use std::io;

#[derive(Asset, Clone, TypePath, Debug, Deserialize)]
pub(super) struct LevelDefinition {
    pub title: String,
    pub introduction: String,
    pub size: [u32; 2],
    pub road: GridRect,
    pub road_caps: Vec<GridRect>,
    pub river: GridRect,
    pub farm: GridRect,
    pub camp: GridRect,
    pub tree_groups: Vec<TreeGroup>,
    pub decorations: Vec<Decoration>,
}

impl LevelDefinition {
    fn validate(&self) -> Result<(), io::Error> {
        let (width, height) = (self.size[0], self.size[1]);
        if width == 0 || height == 0 || width > 128 || height > 128 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "level size must be between 1 and 128 tiles per axis",
            ));
        }

        for (name, rect) in [
            ("road", &self.road),
            ("river", &self.river),
            ("farm", &self.farm),
            ("camp", &self.camp),
        ]
        .into_iter()
        .chain(self.road_caps.iter().map(|rect| ("road cap", rect)))
        {
            if rect.width == 0
                || rect.height == 0
                || rect.x.saturating_add(rect.width) > width
                || rect.y.saturating_add(rect.height) > height
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{name} is empty or outside the level bounds"),
                ));
            }
        }

        if self.road.height > 3
            || self.river.width != 3
            || self.farm.width < 6
            || self.farm.height < 3
            || self.camp.width > 3
            || self.camp.height > 2
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "level features exceed the supported tile-atlas dimensions",
            ));
        }

        for group in &self.tree_groups {
            if group.x.saturating_add(3) > width || group.y.saturating_add(4) > height {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "tree group is outside the level bounds",
                ));
            }
        }

        if self
            .decorations
            .iter()
            .any(|decoration| decoration.x >= width || decoration.y >= height)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "decoration is outside the level bounds",
            ));
        }

        Ok(())
    }
}

pub(super) fn parse_level(bytes: &[u8]) -> Result<LevelDefinition, io::Error> {
    let definition = ron::de::from_bytes::<LevelDefinition>(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    definition.validate()?;
    Ok(definition)
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct GridRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl GridRect {
    pub fn contains(&self, x: u32, y: u32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct TreeGroup {
    pub x: u32,
    pub y: u32,
    pub kind: TreeGroupKind,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) enum TreeGroupKind {
    FrostPines,
    Outpost,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct Decoration {
    pub x: u32,
    pub y: u32,
    pub kind: DecorationKind,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) enum DecorationKind {
    CampMarkerTop,
    CampMarkerBase,
    SupplyCache,
    SnowyShrub,
}

#[derive(Default, TypePath)]
pub(super) struct LevelDefinitionLoader;

impl AssetLoader for LevelDefinitionLoader {
    type Asset = LevelDefinition;
    type Settings = ();
    type Error = io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        parse_level(&bytes)
    }

    fn extensions(&self) -> &[&str] {
        &["ron"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_validates_the_external_intro_level() {
        let definition = parse_level(include_bytes!("../../assets/levels/intro.ron")).unwrap();
        assert_eq!(definition.title, "The Frozen Crossing");
        assert_eq!(definition.size, [36, 26]);
        assert_eq!(definition.tree_groups.len(), 11);
        assert_eq!(definition.decorations.len(), 7);
    }

    #[test]
    fn rejects_invalid_level_dimensions() {
        let ron = include_str!("../../assets/levels/intro.ron")
            .replace("size: (36, 26)", "size: (0, 26)");
        assert!(parse_level(ron.as_bytes()).is_err());
    }
}
