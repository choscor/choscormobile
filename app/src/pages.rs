use choscormobile_ui::{Canvas, Picture};

use crate::{App, AppError, Request};

const PAGE: &str = "web page";

impl Request {
    #[must_use]
    pub fn is_about_pages(&self) -> bool {
        self.kind.starts_with("page ")
    }
}

impl App {
    #[must_use]
    pub const fn scale(&self) -> f32 {
        self.screen.scale()
    }

    pub fn show_page(&mut self, canvas: &Canvas) -> Result<(), AppError> {
        self.screen.change_picture(PAGE, Picture::live(canvas));
        self.run("know", PAGE.as_bytes())
    }
}
