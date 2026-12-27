use std::borrow::Cow;

use arboard::{Clipboard as Board, ImageData};
use bknshot_application::{Clipboard, PortError, PortResult};
use bknshot_domain::RasterImage;

use crate::store::{premultiply, unpremultiply};

pub struct SystemClipboard;

fn err(e: arboard::Error) -> PortError {
    PortError::Clipboard(e.to_string())
}

impl Clipboard for SystemClipboard {
    fn set_image(&self, image: &RasterImage) -> PortResult<()> {
        let data = ImageData {
            width: image.width as usize,
            height: image.height as usize,
            bytes: Cow::Owned(unpremultiply(image)),
        };
        Board::new().map_err(err)?.set_image(data).map_err(err)
    }

    fn set_text(&self, text: &str) -> PortResult<()> {
        Board::new().map_err(err)?.set_text(text).map_err(err)
    }

    fn image(&self) -> PortResult<RasterImage> {
        let i = Board::new().map_err(err)?.get_image().map_err(err)?;
        Ok(premultiply(i.width as u32, i.height as u32, i.bytes.into_owned()))
    }
}
