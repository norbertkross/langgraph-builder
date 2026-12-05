use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        let data: &[u8] = match path {
            "icons/graph.svg" => include_bytes!("../assets/icons/graph.svg"),
            "icons/home.svg" => include_bytes!("../assets/icons/home.svg"),
            "icons/layers.svg" => include_bytes!("../assets/icons/layers.svg"),
            "icons/search.svg" => include_bytes!("../assets/icons/search.svg"),
            "icons/agent.svg" => include_bytes!("../assets/icons/agent.svg"),
            "icons/route.svg" => include_bytes!("../assets/icons/route.svg"),
            "icons/box.svg" => include_bytes!("../assets/icons/box.svg"),
            "icons/shield.svg" => include_bytes!("../assets/icons/shield.svg"),
            "icons/tool.svg" => include_bytes!("../assets/icons/tool.svg"),
            "icons/plug.svg" => include_bytes!("../assets/icons/plug.svg"),
            "icons/files.svg" => include_bytes!("../assets/icons/files.svg"),
            "icons/terminal.svg" => include_bytes!("../assets/icons/terminal.svg"),
            "icons/book.svg" => include_bytes!("../assets/icons/book.svg"),
            "icons/db.svg" => include_bytes!("../assets/icons/db.svg"),
            "icons/code.svg" => include_bytes!("../assets/icons/code.svg"),
            "icons/play.svg" => include_bytes!("../assets/icons/play.svg"),
            "icons/check.svg" => include_bytes!("../assets/icons/check.svg"),
            "icons/down.svg" => include_bytes!("../assets/icons/down.svg"),
            "icons/right.svg" => include_bytes!("../assets/icons/right.svg"),
            "icons/plus.svg" => include_bytes!("../assets/icons/plus.svg"),
            "icons/minus.svg" => include_bytes!("../assets/icons/minus.svg"),
            "icons/expand.svg" => include_bytes!("../assets/icons/expand.svg"),
            "icons/close.svg" => include_bytes!("../assets/icons/close.svg"),
            "icons/cursor.svg" => include_bytes!("../assets/icons/cursor.svg"),
            "icons/hand.svg" => include_bytes!("../assets/icons/hand.svg"),
            "icons/pulse.svg" => include_bytes!("../assets/icons/pulse.svg"),
            "icons/clock.svg" => include_bytes!("../assets/icons/clock.svg"),
            "icons/export.svg" => include_bytes!("../assets/icons/export.svg"),
            "icons/download.svg" => include_bytes!("../assets/icons/download.svg"),
            "icons/localRuntime.svg" => include_bytes!("../assets/icons/localRuntime.svg"),
            "icons/runSucceeded.svg" => include_bytes!("../assets/icons/runSucceeded.svg"),
            "icons/stop.svg" => include_bytes!("../assets/icons/stop.svg"),
            "icons/file.svg" => include_bytes!("../assets/icons/file.svg"),
            "icons/cloud-check.svg" => include_bytes!("../assets/icons/cloud-check.svg"),
            "icons/trash.svg" => include_bytes!("../assets/icons/trash.svg"),
            "icons/folder.svg" => include_bytes!("../assets/icons/folder.svg"),
            "icons/link.svg" => include_bytes!("../assets/icons/link.svg"),
            "icons/eye.svg" => include_bytes!("../assets/icons/eye.svg"),
            _ => return Ok(None),
        };
        Ok(Some(Cow::Borrowed(data)))
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
