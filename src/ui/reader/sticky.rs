//! The sticky message header. GTK has no `position: sticky`, so while an open
//! message scrolls, a twin of its header is drawn in a `gtk::Overlay` above
//! the scroller, placed from the real cards' bounds on every scroll (the maths
//! is in `sticky_math`). The twin takes over from the real header at the very
//! same place and is pushed away by the next card's header.
//!
//! NOTE: the twin is a plain copy that forwards clicks and the wheel; it is
//! hidden from assistive technology and not focusable, because the real
//! header (focusable, with its state) is always still in the tree.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::mail::ThreadMessage;

#[path = "sticky_math.rs"]
mod sticky_math;
use sticky_math::Span;
// NOTE: the reveal-on-open logic, split out for size; it shares this module's state.
#[path = "sticky_reveal.rs"]
mod reveal;
// NOTE: how the twin is built, split out for size.
#[path = "sticky_twin.rs"]
mod twin;

/// What the sticky header needs from one card.
pub struct Pin {
    pub root: gtk::Box,
    pub msg: Rc<ThreadMessage>,
    /// Folds or unfolds the card.
    pub toggle: Rc<dyn Fn()>,
}

/// Where the twin goes, in overlay coordinates: the card's own column.
#[derive(Clone, Copy, Default)]
struct Place {
    x: i32,
    width: i32,
    offset: i32,
}

struct View {
    overlay: gtk::Overlay,
    scroller: gtk::ScrolledWindow,
    /// What the scroller scrolls (inside its viewport).
    content: gtk::Widget,
    twin: gtk::Box,
}

#[derive(Default)]
struct Inner {
    cards: RefCell<Vec<Pin>>,
    view: RefCell<Option<View>>,
    /// The card the twin is currently a copy of.
    shown: Cell<Option<usize>>,
    place: Cell<Place>,
    /// The latest header should be brought into view as soon as layout allows.
    reveal: Cell<bool>,
    /// Tells a stale reveal timeout from the current one.
    epoch: Cell<u32>,
}

/// Shared handle: the model owns one, the signal handlers hold it weakly.
#[derive(Clone, Default)]
pub struct Pins(Rc<Inner>);

/// Height of the real header of a card, with its margins.
/// NOTE: from the bounds, because `height()` leaves out the CSS padding.
fn head_height(pin: &Pin) -> f64 {
    let Some(row) = pin.root.first_child() else { return 0.0 };
    row.compute_bounds(&pin.root).map_or(0.0, |b| f64::from(b.height()) + f64::from(row.margin_top() + row.margin_bottom()))
}

/// Top and bottom of a card in content coordinates, which do not move with the scroll.
/// WARN: not `compute_bounds(scroller)`: inside a scroll signal that still reports the
/// layout of the previous position, so everything would be off by the step just taken.
fn span_of(content: &gtk::Widget, root: &gtk::Box) -> Option<(f64, f64)> {
    let b = root.compute_bounds(content)?;
    let top = f64::from(b.y() + content.margin_top() as f32);
    Some((top, top + f64::from(b.height())))
}

impl Pins {
    pub fn clear(&self) {
        self.0.cards.borrow_mut().clear();
        self.hide();
    }

    pub fn add(&self, pin: Pin) {
        self.0.cards.borrow_mut().push(pin);
    }

    /// Connects the twin to the scroller; `overlay` holds `scroller` as its child.
    pub fn attach(&self, overlay: &gtk::Overlay, scroller: &gtk::ScrolledWindow) {
        let twin = gtk::Box::new(gtk::Orientation::Vertical, 0);
        twin.add_css_class("thread-pinned");
        twin.set_visible(false);
        overlay.add_overlay(&twin);
        // WARN: without this the twin, pushed up past the top, would paint over the header bar.
        overlay.set_overflow(gtk::Overflow::Hidden);

        let inner = Rc::downgrade(&self.0);
        overlay.connect_get_child_position(move |_, w| {
            let inner = inner.upgrade()?;
            let (p, w) = (inner.place.get(), w.downcast_ref::<gtk::Box>()?);
            let h = w.measure(gtk::Orientation::Vertical, p.width).1;
            Some(gtk::gdk::Rectangle::new(p.x, p.offset, p.width, h))
        });

        // The wheel over the twin scrolls the thread, as it does over the card under it.
        let adj = scroller.vadjustment();
        let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let a = adj.clone();
        wheel.connect_scroll(move |_, _, dy| {
            a.set_value(a.value() + dy * a.page_size().powf(2.0 / 3.0));
            gtk::glib::Propagation::Stop
        });
        twin.add_controller(wheel);

        // Whatever the reader does by hand ends a pending reveal: never fight their scrolling.
        let this = Rc::downgrade(&self.0);
        let hand = gtk::EventControllerLegacy::new();
        hand.set_propagation_phase(gtk::PropagationPhase::Capture);
        hand.connect_event(move |_, e| {
            use gtk::gdk::EventType::{ButtonPress, KeyPress, Scroll, TouchBegin};
            if let (Some(i), true) = (this.upgrade(), matches!(e.event_type(), Scroll | ButtonPress | KeyPress | TouchBegin)) {
                i.reveal.set(false);
            }
            gtk::glib::Propagation::Proceed
        });
        scroller.add_controller(hand);

        let content = scroller.child().and_downcast::<gtk::Viewport>().and_then(|v| v.child()).or_else(|| scroller.child());
        let Some(content) = content else { return };
        *self.0.view.borrow_mut() = Some(View { overlay: overlay.clone(), scroller: scroller.clone(), content, twin });

        let w = Rc::downgrade(&self.0);
        adj.connect_value_changed(move |_| Self::with(&w, |p| p.refresh()));
        let w = Rc::downgrade(&self.0);
        adj.connect_changed(move |_| Self::with(&w, |p| {
            p.refresh();
            p.try_reveal(false);
        }));
    }

    fn with(w: &Weak<Inner>, f: impl FnOnce(&Pins)) {
        if let Some(i) = w.upgrade() {
            f(&Pins(i));
        }
    }

    fn hide(&self) {
        self.0.shown.set(None);
        if let Some(v) = self.0.view.borrow().as_ref() {
            v.twin.set_visible(false);
        }
    }

    /// Places (or hides) the twin for the scroller's current position.
    fn refresh(&self) {
        let (view, cards) = (self.0.view.borrow(), self.0.cards.borrow());
        let Some(v) = view.as_ref().filter(|_| !cards.is_empty()) else { return self.hide() };
        let scroll = v.scroller.vadjustment().value();

        let spans: Option<Vec<Span>> = cards
            .iter()
            .map(|c| {
                let (top, bottom) = span_of(&v.content, &c.root)?;
                Some(Span { top, bottom, open: !c.root.has_css_class("collapsed") })
            })
            .collect();
        let Some(pinned) = spans.and_then(|s| sticky_math::pinned(&s, scroll, head_height(&cards[0]))) else { return self.hide() };
        let Some(bounds) = cards[pinned.index].root.compute_bounds(&v.overlay) else { return self.hide() };

        if self.0.shown.get() != Some(pinned.index) {
            self.copy_header(v, &cards[pinned.index]);
            self.0.shown.set(Some(pinned.index));
        }

        let place = Place { x: bounds.x() as i32, width: bounds.width() as i32, offset: pinned.offset.round() as i32 };
        if !v.twin.is_visible() || self.0.place.get().offset != place.offset || self.0.place.get().width != place.width {
            self.0.place.set(place);
            v.twin.set_visible(true);
            v.overlay.queue_allocate();
        }
    }
}
