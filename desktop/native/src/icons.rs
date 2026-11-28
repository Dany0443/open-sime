use eframe::egui::{self, Color32, Pos2, Rect, pos2, vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    Home,
    Grades,
    Timetable,
    Attendance,
    Homework,
    Person,
    Settings,
    Light,
    Dark,
    Logout,
    ChevronLeft,
    ChevronRight,
    Room,
}

impl Icon {
    pub fn paint(self, painter: &egui::Painter, center: Pos2, color: Color32) {
        self.paint_sized(painter, center, 24.0, color);
    }

    pub fn paint_sized(self, painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
        // White alpha masks of the Material paths in web/public/app.js, in enum order.
        let ctx = painter.ctx();
        let key = egui::Id::new("material-icons");
        let cached = ctx.data_mut(|data| data.get_temp::<egui::TextureHandle>(key));
        let atlas = cached.unwrap_or_else(|| {
            let png = eframe::icon_data::from_png_bytes(include_bytes!("material-icons.png"))
                .expect("embedded Material icon atlas");
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [png.width as usize, png.height as usize],
                &png.rgba,
            );
            let atlas = ctx.load_texture("material-icons", image, egui::TextureOptions::LINEAR);
            ctx.data_mut(|data| data.insert_temp(key, atlas.clone()));
            atlas
        });
        let slots = atlas.aspect_ratio();
        let index = f32::from(self as u8);
        let uv = Rect::from_min_max(pos2(index / slots, 0.0), pos2((index + 1.0) / slots, 1.0));
        painter.image(
            atlas.id(),
            Rect::from_center_size(center, vec2(size, size)),
            uv,
            color,
        );
    }
}
