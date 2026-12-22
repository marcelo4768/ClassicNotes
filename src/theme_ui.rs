use iced::mouse;
use iced::widget::{button, canvas, container, text_editor, text_input};
use iced::{Background, Border, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

pub const BG_GENERAL: Color = Color::from_rgb(0x1a as f32 / 255.0, 0x1e as f32 / 255.0, 0x26 as f32 / 255.0);
pub const BG_BUFFER: Color = Color::TRANSPARENT;
pub const BG_INPUT: Color = Color::TRANSPARENT;
pub const BG_BTN_HOVER: Color = Color::from_rgb(0x25 as f32 / 255.0, 0x2b as f32 / 255.0, 0x36 as f32 / 255.0);
pub const BG_BTN_PRESSED: Color = Color::from_rgb(0x14 as f32 / 255.0, 0x17 as f32 / 255.0, 0x1d as f32 / 255.0);

pub const BORDER_SUBTLE: Color = Color::from_rgb(0x2c as f32 / 255.0, 0x33 as f32 / 255.0, 0x3f as f32 / 255.0);
pub const BORDER_SELECTED: Color = Color::from_rgb(0x8a as f32 / 255.0, 0x8f as f32 / 255.0, 0x98 as f32 / 255.0);
pub const BORDER_FOCUS: Color = Color::from_rgb(0x8a as f32 / 255.0, 0x8f as f32 / 255.0, 0x98 as f32 / 255.0);

pub const TEXT_PRIMARY: Color = Color::from_rgb(0x8a as f32 / 255.0, 0x8f as f32 / 255.0, 0x98 as f32 / 255.0);
pub const TEXT_SECONDARY: Color = Color::from_rgb(0x9a as f32 / 255.0, 0xa3 as f32 / 255.0, 0xb2 as f32 / 255.0);
pub const TEXT_SUCCESS: Color = Color::from_rgb(0xb1 as f32 / 255.0, 0xb6 as f32 / 255.0, 0x95 as f32 / 255.0);
pub const TEXT_ERROR: Color = Color::from_rgb(0xe0 as f32 / 255.0, 0x6b as f32 / 255.0, 0x75 as f32 / 255.0);

pub fn root_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_GENERAL)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            radius: 20.0.into(),
            width: 1.0,
            color: BORDER_SUBTLE,
        },
        ..Default::default()
    }
}

pub fn buffer_panel(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            radius: 16.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        ..Default::default()
    }
}

pub fn search_input_style(_theme: &Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            radius: 10.0.into(),
            width: 1.0,
            color: BORDER_SUBTLE,
        },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_SECONDARY,
        value: TEXT_PRIMARY,
        selection: Color { a: 0.35, ..BORDER_SELECTED },
    }
}

pub fn title_bubble(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        text_color: Some(TEXT_PRIMARY),
        border: Border {
            radius: 20.0.into(),
            width: 1.0,
            color: BORDER_SUBTLE,
        },
        ..Default::default()
    }
}

pub fn title_input_style(_theme: &Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            radius: 6.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_SECONDARY,
        value: TEXT_PRIMARY,
        selection: Color { a: 0.35, ..BORDER_SELECTED },
    }
}

pub fn editor_style(_theme: &Theme, _status: text_editor::Status) -> text_editor::Style {
    text_editor::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            radius: 10.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        placeholder: TEXT_SECONDARY,
        value: TEXT_PRIMARY,
        selection: Color { a: 0.35, ..BORDER_SELECTED },
    }
}

pub fn sidebar_note_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            text_color: TEXT_PRIMARY,
            border: Border {
                radius: 20.0.into(),
                width: 1.0,
                color: if selected || hovered { TEXT_PRIMARY } else { BORDER_SUBTLE },
            },
            ..Default::default()
        }
    }
}

pub fn icon_button(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 12.0.into(),
            width: 1.0,
            color: if hovered { TEXT_PRIMARY } else { BORDER_SUBTLE },
        },
        ..Default::default()
    }
}

pub fn sidebar_note_container(selected: bool, lifted: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| {
        let border_color = if lifted || selected {
            TEXT_PRIMARY
        } else {
            BORDER_SUBTLE
        };
        container::Style {
            background: Some(Background::Color(if lifted {
                BG_BTN_HOVER
            } else {
                Color::TRANSPARENT
            })),
            text_color: Some(if lifted { Color::WHITE } else { TEXT_PRIMARY }),
            border: Border {
                radius: 20.0.into(),
                width: 1.0,
                color: border_color,
            },
            ..Default::default()
        }
    }
}

pub fn drop_line<'a, Message: 'a>() -> Element<'a, Message> {
    struct LineProg;
    impl<M> canvas::Program<M> for LineProg {
        type State = ();
        fn draw(&self, _: &(), r: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
            let mut f = canvas::Frame::new(r, b.size());
            let y = b.height * 0.5;
            let st = canvas::Stroke::default().with_color(Color::WHITE).with_width(2.0);
            f.stroke(&canvas::Path::line(Point::new(6.0, y), Point::new(b.width - 6.0, y)), st);
            f.fill(&canvas::Path::circle(Point::new(6.0, y), 3.0), Color::WHITE);
            f.fill(&canvas::Path::circle(Point::new(b.width - 6.0, y), 3.0), Color::WHITE);
            vec![f.into_geometry()]
        }
    }
    canvas::Canvas::new(LineProg).width(Length::Fill).height(Length::Fixed(8.0)).into()
}

pub fn elevated_note_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        text_color: Some(Color::WHITE),
        border: Border {
            radius: 14.0.into(),
            width: 1.0,
            color: TEXT_PRIMARY,
        },
        ..Default::default()
    }
}

pub fn round_floating_button(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 28.0.into(),
            width: 1.0,
            color: if hovered { Color::WHITE } else { BORDER_SUBTLE },
        },
        ..Default::default()
    }
}

pub fn context_menu_item_button(_theme: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        text_color: if hovered { Color::WHITE } else { TEXT_PRIMARY },
        border: Border {
            radius: 0.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        ..Default::default()
    }
}

pub fn close_button(_theme: &Theme, status: button::Status) -> button::Style {
    icon_button(_theme, status)
}

#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Minimize,
    Maximize,
    Close,
    Cut,
    Copy,
    Paste,
    Plus,
    Minus,
    TrashEmpty,
    TrashFull,
    Pin,
    Check,
    Search,
    Back,
    ArrowRight,
    Logout,
}

#[derive(Debug, Clone, Copy)]
pub struct IconCanvas {
    icon: Icon,
    color: Color,
}

impl<Message> canvas::Program<Message> for IconCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let unit = bounds.width.min(bounds.height) / 24.0;
        frame.scale(unit);

        let stroke = canvas::Stroke::default()
            .with_color(self.color)
            .with_width(2.0)
            .with_line_cap(canvas::LineCap::Round)
            .with_line_join(canvas::LineJoin::Round);

        match self.icon {
            Icon::Minimize => {
                let path = canvas::Path::line(Point::new(5.0, 12.0), Point::new(19.0, 12.0));
                frame.stroke(&path, stroke);
            }
            Icon::Maximize => {
                let path = canvas::Path::rounded_rectangle(
                    Point::new(5.0, 5.0),
                    Size::new(14.0, 14.0),
                    2.0_f32.into(),
                );
                frame.stroke(&path, stroke);
            }
            Icon::Close => {
                let first = canvas::Path::line(Point::new(6.0, 6.0), Point::new(18.0, 18.0));
                let second = canvas::Path::line(Point::new(18.0, 6.0), Point::new(6.0, 18.0));
                frame.stroke(&first, stroke);
                frame.stroke(&second, stroke);
            }
            Icon::Cut => {
                for center in [Point::new(6.0, 6.0), Point::new(6.0, 18.0)] {
                    let circle = canvas::Path::circle(center, 3.0);
                    frame.stroke(&circle, stroke);
                }
                let first = canvas::Path::line(Point::new(20.0, 4.0), Point::new(8.12, 15.88));
                let second = canvas::Path::line(Point::new(14.47, 14.48), Point::new(20.0, 20.0));
                let third = canvas::Path::line(Point::new(8.12, 8.12), Point::new(12.0, 12.0));
                frame.stroke(&first, stroke);
                frame.stroke(&second, stroke);
                frame.stroke(&third, stroke);
            }
            Icon::Copy => {
                let front = canvas::Path::rounded_rectangle(
                    Point::new(9.0, 9.0),
                    Size::new(13.0, 13.0),
                    2.0_f32.into(),
                );
                frame.stroke(&front, stroke);

                let back = canvas::Path::new(|p| {
                    p.move_to(Point::new(5.0, 15.0));
                    p.line_to(Point::new(4.0, 15.0));
                    p.arc_to(Point::new(2.0, 15.0), Point::new(2.0, 13.0), 2.0);
                    p.line_to(Point::new(2.0, 4.0));
                    p.arc_to(Point::new(2.0, 2.0), Point::new(4.0, 2.0), 2.0);
                    p.line_to(Point::new(13.0, 2.0));
                    p.arc_to(Point::new(15.0, 2.0), Point::new(15.0, 4.0), 2.0);
                    p.line_to(Point::new(15.0, 5.0));
                });
                frame.stroke(&back, stroke);
            }
            Icon::Paste => {
                let body = canvas::Path::new(|p| {
                    p.move_to(Point::new(16.0, 4.0));
                    p.line_to(Point::new(18.0, 4.0));
                    p.arc_to(Point::new(20.0, 4.0), Point::new(20.0, 6.0), 2.0);
                    p.line_to(Point::new(20.0, 20.0));
                    p.arc_to(Point::new(20.0, 22.0), Point::new(18.0, 22.0), 2.0);
                    p.line_to(Point::new(6.0, 22.0));
                    p.arc_to(Point::new(4.0, 22.0), Point::new(4.0, 20.0), 2.0);
                    p.line_to(Point::new(4.0, 6.0));
                    p.arc_to(Point::new(4.0, 4.0), Point::new(6.0, 4.0), 2.0);
                    p.line_to(Point::new(8.0, 4.0));
                });
                frame.stroke(&body, stroke);

                let clip = canvas::Path::rounded_rectangle(
                    Point::new(8.0, 2.0),
                    Size::new(8.0, 4.0),
                    1.0_f32.into(),
                );
                frame.stroke(&clip, stroke);
            }
            Icon::Plus => {
                let thick = stroke.with_width(2.2);
                let vertical = canvas::Path::line(Point::new(12.0, 5.0), Point::new(12.0, 19.0));
                let horizontal = canvas::Path::line(Point::new(5.0, 12.0), Point::new(19.0, 12.0));
                frame.stroke(&vertical, thick);
                frame.stroke(&horizontal, thick);
            }
            Icon::Minus => {
                let thick = stroke.with_width(2.2);
                let horizontal = canvas::Path::line(Point::new(5.0, 12.0), Point::new(19.0, 12.0));
                frame.stroke(&horizontal, thick);
            }
            Icon::TrashEmpty | Icon::TrashFull => {
                let bin_stroke = stroke.with_width(2.4);
                let bin = canvas::Path::new(|p| {
                    p.move_to(Point::new(5.5, 6.0));
                    p.line_to(Point::new(7.5, 19.0));
                    p.line_to(Point::new(16.5, 19.0));
                    p.line_to(Point::new(18.5, 6.0));
                });
                frame.stroke(&bin, bin_stroke);

                if matches!(self.icon, Icon::TrashFull) {
                    frame.fill(&canvas::Path::rectangle(Point::new(8.2, 6.0), Size::new(2.6, 2.8)), self.color);
                    frame.fill(&canvas::Path::rectangle(Point::new(12.2, 6.0), Size::new(4.4, 3.4)), self.color);
                    frame.fill(&canvas::Path::rectangle(Point::new(9.5, 11.2), Size::new(5.2, 3.6)), self.color);
                }
            }
            Icon::Pin => {
                let pin = canvas::Path::new(|p| {
                    p.move_to(Point::new(9.0, 10.76));
                    p.quadratic_curve_to(Point::new(8.9, 11.75), Point::new(7.89, 12.55));
                    p.line_to(Point::new(6.11, 13.45));
                    p.quadratic_curve_to(Point::new(5.1, 13.95), Point::new(5.0, 15.24));
                    p.line_to(Point::new(5.0, 16.0));
                    p.arc_to(Point::new(5.0, 17.0), Point::new(6.0, 17.0), 1.0);
                    p.line_to(Point::new(18.0, 17.0));
                    p.arc_to(Point::new(19.0, 17.0), Point::new(19.0, 16.0), 1.0);
                    p.line_to(Point::new(19.0, 15.24));
                    p.quadratic_curve_to(Point::new(18.9, 13.95), Point::new(17.89, 13.45));
                    p.line_to(Point::new(16.11, 12.55));
                    p.quadratic_curve_to(Point::new(15.1, 11.75), Point::new(15.0, 10.76));
                    p.line_to(Point::new(15.0, 7.0));
                    p.bezier_curve_to(
                        Point::new(15.0, 6.45),
                        Point::new(15.45, 6.0),
                        Point::new(16.0, 6.0),
                    );
                    p.bezier_curve_to(
                        Point::new(17.1, 6.0),
                        Point::new(18.0, 5.1),
                        Point::new(18.0, 4.0),
                    );
                    p.bezier_curve_to(
                        Point::new(18.0, 2.9),
                        Point::new(17.1, 2.0),
                        Point::new(16.0, 2.0),
                    );
                    p.line_to(Point::new(8.0, 2.0));
                    p.bezier_curve_to(
                        Point::new(6.9, 2.0),
                        Point::new(6.0, 2.9),
                        Point::new(6.0, 4.0),
                    );
                    p.bezier_curve_to(
                        Point::new(6.0, 5.1),
                        Point::new(6.9, 6.0),
                        Point::new(8.0, 6.0),
                    );
                    p.bezier_curve_to(
                        Point::new(8.55, 6.0),
                        Point::new(9.0, 6.45),
                        Point::new(9.0, 7.0),
                    );
                    p.line_to(Point::new(9.0, 10.76));
                    p.close();
                });
                frame.stroke(&pin, stroke);

                let needle = canvas::Path::line(Point::new(12.0, 17.0), Point::new(12.0, 22.0));
                frame.stroke(&needle, stroke);
            }
            Icon::Check => {
                let check_stroke = stroke.with_color(TEXT_PRIMARY).with_width(2.2);
                let first = canvas::Path::line(Point::new(4.5, 12.5), Point::new(9.5, 17.5));
                let second = canvas::Path::line(Point::new(9.5, 17.5), Point::new(19.5, 6.5));
                frame.stroke(&first, check_stroke);
                frame.stroke(&second, check_stroke);
            }
            Icon::Search => {
                let lens = canvas::Path::circle(Point::new(11.0, 11.0), 6.0);
                let handle = canvas::Path::line(Point::new(15.5, 15.5), Point::new(20.0, 20.0));
                frame.stroke(&lens, stroke);
                frame.stroke(&handle, stroke);
            }
            Icon::Back => {
                let shaft = canvas::Path::line(Point::new(19.0, 12.0), Point::new(5.0, 12.0));
                let head = canvas::Path::new(|p| {
                    p.move_to(Point::new(11.0, 6.0));
                    p.line_to(Point::new(5.0, 12.0));
                    p.line_to(Point::new(11.0, 18.0));
                });
                frame.stroke(&shaft, stroke);
                frame.stroke(&head, stroke);
            }
            Icon::ArrowRight => {
                let shaft = canvas::Path::line(Point::new(5.0, 12.0), Point::new(19.0, 12.0));
                let head = canvas::Path::new(|p| {
                    p.move_to(Point::new(13.0, 6.0));
                    p.line_to(Point::new(19.0, 12.0));
                    p.line_to(Point::new(13.0, 18.0));
                });
                frame.stroke(&shaft, stroke);
                frame.stroke(&head, stroke);
            }
            Icon::Logout => {
                let door = canvas::Path::new(|p| {
                    p.move_to(Point::new(11.0, 4.0));
                    p.line_to(Point::new(6.0, 4.0));
                    p.arc_to(Point::new(4.0, 4.0), Point::new(4.0, 6.0), 2.0);
                    p.line_to(Point::new(4.0, 18.0));
                    p.arc_to(Point::new(4.0, 20.0), Point::new(6.0, 20.0), 2.0);
                    p.line_to(Point::new(11.0, 20.0));
                });
                let shaft = canvas::Path::line(Point::new(10.0, 12.0), Point::new(20.0, 12.0));
                let head = canvas::Path::new(|p| {
                    p.move_to(Point::new(16.0, 8.0));
                    p.line_to(Point::new(20.0, 12.0));
                    p.line_to(Point::new(16.0, 16.0));
                });
                frame.stroke(&door, stroke);
                frame.stroke(&shaft, stroke);
                frame.stroke(&head, stroke);
            }
        }

        vec![frame.into_geometry()]
    }
}

pub fn make_icon<'a, Message: 'a>(
    icon: Icon,
    color: Color,
    size: f32,
) -> Element<'a, Message> {
    canvas::Canvas::new(IconCanvas { icon, color })
        .width(size)
        .height(size)
        .into()
}
