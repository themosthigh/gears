use super::pane_widths::*;

const SWEEP: [f64; 12] = [300.0, 799.0, 800.0, 1000.0, 1319.0, 1320.0, 1400.0, 1560.0, 1600.0, 1920.0, 2560.0, 4000.0];

#[test]
fn thresholds_come_from_the_constants() {
    assert_eq!(overlay_below(), 2.0 * (SIDEBAR_WIDTH + LIST_MIN));
    assert_eq!(stack_below(), 800.0);
    assert!(stack_below() < overlay_below());
}

#[test]
fn regimes_switch_at_the_thresholds() {
    assert_eq!(widths(stack_below() - 1.0).regime, Regime::Stacked);
    assert_eq!(widths(stack_below()).regime, Regime::Two);
    assert_eq!(widths(overlay_below() - 1.0).regime, Regime::Two);
    assert_eq!(widths(overlay_below()).regime, Regime::Three);
}

#[test]
fn three_panels_give_the_thread_half_when_no_cap_binds() {
    // 1400: list = 700 - 260 = 440, inside [LIST_MIN, LIST_MAX].
    let v = widths(1400.0);
    assert_eq!((v.sidebar, v.list, v.thread), (260.0, 440.0, 700.0));
}

#[test]
fn at_the_overlay_threshold_the_list_has_its_minimum() {
    let v = widths(overlay_below());
    assert_eq!(v.list, LIST_MIN);
    assert_eq!(v.thread, overlay_below() / 2.0);
}

#[test]
fn max_widths_win_over_the_half_rule() {
    let v = widths(2560.0);
    assert_eq!((v.sidebar, v.list), (SIDEBAR_WIDTH, LIST_MAX));
    assert_eq!(v.thread, 2560.0 - SIDEBAR_WIDTH - LIST_MAX);
    assert!(v.thread > 1280.0, "the leftover goes to the thread");
}

#[test]
fn two_panels_split_evenly_up_to_the_list_cap() {
    let v = widths(1000.0);
    assert_eq!((v.list, v.thread), (500.0, 500.0));
    let v = widths(1300.0);
    assert_eq!((v.list, v.thread), (LIST_MAX, 780.0));
    assert_eq!(widths(800.0).list, LIST_MIN);
}

#[test]
fn the_list_is_never_wider_than_the_thread() {
    for w in SWEEP.iter().copied().chain((800..3000).step_by(7).map(f64::from)) {
        let v = widths(w);
        assert!(v.list <= v.thread + 1e-9, "{w}: {v:?}");
        assert!(v.list <= LIST_MAX.max(w) && v.sidebar <= SIDEBAR_WIDTH);
        if v.regime != Regime::Stacked {
            assert!(v.list >= LIST_MIN - 1e-9, "{w}: {v:?}");
            assert!((v.sidebar + v.list + v.thread - w).abs() < 1e-9, "{w}: panes fill the window");
        }
    }
}

#[test]
fn widths_grow_monotonically_within_a_regime() {
    // NOTE: not across the overlay threshold: docking the sidebar takes its
    // share back from the list and thread (thread 799 -> 660 at 1319 -> 1320).
    let mut prev = widths(800.0);
    for w in 801..4000 {
        let v = widths(f64::from(w));
        if v.regime == prev.regime {
            assert!(v.thread >= prev.thread - 1e-9 && v.list >= prev.list - 1e-9, "{w}");
        }
        prev = v;
    }
}

#[test]
fn the_fraction_reproduces_the_list_width() {
    for w in [800.0, 1000.0, 1319.0, 1320.0, 1500.0, 2560.0] {
        let v = widths(w);
        let inner = if v.regime == Regime::Three { w - v.sidebar } else { w };
        assert!((list_fraction(w) * inner - v.list).abs() < 1e-6, "{w}");
    }
    assert_eq!(list_fraction(500.0), 0.5);
}
