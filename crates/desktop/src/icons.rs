//! The pictures on buttons, from Lucide.

use std::borrow::Cow;

use gpui_kit::{
    AssetSource, Result, SharedString,
    assets::{Assets, icon_assets},
};

pub use gpui_kit::assets::IconName;

icon_assets!(
    Extra,
    [
        ArrowDown,
        ArrowUp,
        Box,
        Brush,
        Camera,
        Check,
        Copy,
        Droplets,
        Eye,
        ExternalLink,
        EyeOff,
        File,
        Focus,
        Folder,
        Hash,
        Image,
        ImageOff,
        Lasso,
        Layers,
        Pencil,
        Pipette,
        Printer,
        RefreshCw,
        RotateCcw,
        Save,
        ShoppingCart,
        SquareCheck,
        Trash,
        TriangleAlert,
        X,
        ZoomIn,
        ZoomOut,
    ]
);

/// The icons of the kit and those that only this app uses.
pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match Extra.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut all = Extra.list(path)?;
        all.extend(Assets.list(path)?);
        all.sort();
        all.dedup();
        Ok(all)
    }
}
