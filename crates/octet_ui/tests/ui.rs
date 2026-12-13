use octet_core::{IVec2, Input, Palette, PaletteDef, Pointer, Rect};
use octet_gfx::{BitmapFont, BitmapFontDef, Canvas};
use octet_ui::{Theme, ThemeDef, Ui, UiDef, UiEvent};

fn assets() -> (BitmapFont, Theme) {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/engine/");
    let read = |f: &str| std::fs::read_to_string(format!("{root}{f}")).unwrap();
    let font: BitmapFontDef = ron::from_str(&read("font_5x7.ron")).unwrap();
    let pal: PaletteDef = ron::from_str(&read("palette_default.ron")).unwrap();
    let theme: ThemeDef = ron::from_str(&read("theme_default.ron")).unwrap();
    let pal = Palette::from_def(&pal).unwrap();
    (BitmapFont::from_def(&font).unwrap(), Theme::new(&theme, &pal))
}

const SCREEN: &str = r#"
UiDef(root: (kind: Group, children: [
    (id: Some("go"), kind: Button(text: "GO"), anchor: Center),
    (kind: Column(gap: 2), anchor: TopLeft, offset: (4, 4), children: [
        (id: Some("a"), kind: Label(text: "A")),
        (id: Some("b"), kind: Label(text: "BBBB")),
    ]),
]))
"#;

fn pointer(x: i32, y: i32, pressed: bool, released: bool) -> Input {
    Input { pointer: Pointer { pos: Some(IVec2::new(x, y)), down: pressed, pressed, released }, ..Default::default() }
}

#[test]
fn layout_centers_and_stacks() {
    let (font, theme) = assets();
    let def: UiDef = ron::from_str(SCREEN).unwrap();
    let mut ui = Ui::new(&def);
    ui.layout(Rect::new(0, 0, 100, 60), &font, &theme);
    let go = ui.rect("go").unwrap();
    assert!((go.center().x - 50).abs() <= 1);
    assert!((go.center().y - 30).abs() <= 1);
    let a = ui.rect("a").unwrap();
    let b = ui.rect("b").unwrap();
    assert_eq!(b.y, a.bottom() + 2, "a={a:?} b={b:?}");
}

#[test]
fn click_needs_press_and_release_on_same_button() {
    let (font, theme) = assets();
    let def: UiDef = ron::from_str(SCREEN).unwrap();
    let mut ui = Ui::new(&def);
    ui.layout(Rect::new(0, 0, 100, 60), &font, &theme);
    let c = ui.rect("go").unwrap().center();

    assert!(ui.update(&pointer(c.x, c.y, true, false), &theme).is_empty());
    let ev = ui.update(&pointer(c.x, c.y, false, true), &theme);
    assert!(matches!(&ev[..], [UiEvent::Clicked { id, .. }] if id == "go"));

    // Press on the button, release elsewhere: no click.
    ui.update(&pointer(c.x, c.y, true, false), &theme);
    assert!(ui.update(&pointer(1, 59, false, true), &theme).is_empty());
}

#[test]
fn set_text_relayouts_and_reload_keeps_text() {
    let (font, theme) = assets();
    let def: UiDef = ron::from_str(SCREEN).unwrap();
    let mut ui = Ui::new(&def);
    ui.layout(Rect::new(0, 0, 100, 60), &font, &theme);
    let before = ui.rect("go").unwrap().w;
    ui.set_text("go", "GO GO GO");
    ui.layout(Rect::new(0, 0, 100, 60), &font, &theme);
    assert!(ui.rect("go").unwrap().w > before);

    ui.reload(&def);
    ui.layout(Rect::new(0, 0, 100, 60), &font, &theme);
    assert!(ui.rect("go").unwrap().w > before);

    let mut canvas = Canvas::new(100, 60);
    ui.draw(&mut canvas, &font, &theme);
}

#[test]
fn held_button_sinks_and_release_pops() {
    let (font, theme) = assets();
    let def: UiDef = ron::from_str(SCREEN).unwrap();
    let mut ui = Ui::new(&def);
    ui.layout(Rect::new(0, 0, 100, 60), &font, &theme);
    let c = ui.rect("go").unwrap().center();
    let held =
        Input { pointer: Pointer { pos: Some(c), down: true, pressed: false, released: false }, ..Default::default() };

    let render = |ui: &Ui| {
        let mut canvas = Canvas::new(100, 60);
        ui.draw(&mut canvas, &font, &theme);
        canvas.as_rgba8()
    };
    let resting = render(&ui);
    ui.update(&pointer(c.x, c.y, true, false), &theme);
    for _ in 0..theme.button_depth {
        ui.update(&held, &theme);
    }
    let pressed = render(&ui);
    assert_ne!(resting, pressed, "holding the button changes how it looks");

    ui.update(&pointer(c.x, c.y, false, true), &theme);
    let popping = render(&ui);
    // Let the release animation finish with the pointer away.
    for _ in 0..theme.pop_ticks as i32 + theme.button_depth + 2 {
        ui.update(&pointer(1, 59, false, false), &theme);
    }
    assert_ne!(popping, render(&ui), "the pop animation ends");
    assert_eq!(resting, render(&ui), "the button returns to rest");
}
