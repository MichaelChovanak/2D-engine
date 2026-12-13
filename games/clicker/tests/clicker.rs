//! Headless checks for the clicker. These are the pattern for every octet game: drive the real
//! game through `Headless` with scripted input, then assert on state and on pixels.

use clicker::{Balance, Clicker, State, config};
use octet::app::Headless;
use octet::gfx::golden;
use std::path::Path;

fn game() -> Headless<Clicker> {
    let cfg = config();
    let game = Clicker::new(&cfg);
    Headless::new(&cfg, game)
}

fn balance() -> Balance {
    Balance { click_upgrade_base_cost: 10, auto_upgrade_base_cost: 25, cost_growth: 150 }
}

#[test]
fn clicking_the_button_earns_bits() {
    let mut h = game();
    for _ in 0..5 {
        h.click_node("click").unwrap();
    }
    assert_eq!(h.game.state.bits, 5);
    assert_eq!(h.game.state.total_clicks, 5);
}

#[test]
fn upgrades_are_disabled_until_affordable() {
    let mut h = game();
    h.click_node("buy_click").unwrap();
    assert_eq!(h.game.state.click_level, 0, "bought with no bits");
    for _ in 0..10 {
        h.click_node("click").unwrap();
    }
    h.click_node("buy_click").unwrap();
    assert_eq!(h.game.state.click_level, 1);
    assert_eq!(h.game.state.bits, 0);
}

#[test]
fn costs_grow_and_passive_income_accrues() {
    let b = balance();
    let mut s = State { bits: 1_000, ..Default::default() };
    assert_eq!(s.auto_cost(&b), 25);
    assert!(s.buy_auto(&b));
    assert_eq!(s.auto_cost(&b), 38);
    let before = s.bits;
    for _ in 0..60 * 60 {
        s.tick();
    }
    assert_eq!(s.bits - before, 60, "1 bit per second for a minute");
}

/// Balance simulation: a greedy player who clicks 5 times a second and always buys the
/// cheapest affordable upgrade. Guards the pacing: tune balance.ron if this starts failing.
#[test]
fn greedy_player_pacing() {
    let b = balance();
    let mut s = State::default();
    for tick in 0..60 * 60 * 10 {
        if tick % 12 == 0 {
            s.click();
        }
        let (cc, ac) = (s.click_cost(&b), s.auto_cost(&b));
        if cc <= ac {
            s.buy_click(&b)
        } else {
            s.buy_auto(&b)
        };
        s.tick();
    }
    let upgrades = s.click_level + s.auto_level;
    assert!((10..=40).contains(&upgrades), "10 minutes of play bought {upgrades} upgrades: {s:?}");
}

#[test]
fn same_seed_and_input_render_identically() {
    let run = || {
        let mut h = game();
        h.click_node("click").unwrap();
        h.run_ticks(5);
        h.render().as_rgba8()
    };
    assert_eq!(run(), run());
}

#[test]
fn golden_after_three_clicks() {
    let mut h = game();
    h.run_ticks(10);
    for _ in 0..3 {
        h.click_node("click").unwrap();
    }
    h.run_ticks(4);
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/after_three_clicks.png");
    golden::check(h.render(), &golden).unwrap();
}

#[test]
fn embedded_assets_parse() {
    // Clicker::new panics on a broken embedded asset; constructing it is the check.
    let _ = game();
}
