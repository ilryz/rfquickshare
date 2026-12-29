use crate::i18n::Key;
use crate::panel::{Action as A, Panel, Pick};
use gpui_kit::{
    assets::IconName as L,
    component::{Icon, h_flex, tooltip::Tooltip, v_flex},
    prelude::FluentBuilder as _,
    *,
};

// Match RustyFiles' Control Centre. Its dimensions are logical pixels even with
// a scaled desktop, and the quick tile stays the same size when the clock ticks.
const PAD: f32 = 12.;
const GAP: f32 = 10.;
const RADIUS: f32 = 12.;
const TILE: f32 = 64.;

#[derive(Clone, Copy)]
struct Colors {
    bg: Hsla,
    wash: Hsla,
    scale: f32,
    card: Hsla,
    soft: Hsla,
    hover: Hsla,
    pressed: Hsla,
    line: Hsla,
    text: Hsla,
    sub: Hsla,
    accent: Hsla,
    ink: Hsla,
    bad: Hsla,
}
impl Colors {
    fn host(look: &crate::look::Look, running: bool) -> Self {
        let p = &look.colors;
        let (bg, wash) = look.layers(running, std::env::var_os("RUSTYFILES_NO_BACKDROP").is_some());
        Self {
            bg,
            wash,
            scale: look.scale(),
            card: p.card.hsla(),
            soft: p.selection.hsla(),
            hover: p.hover.hsla(),
            pressed: p.pressed.hsla(),
            line: p.divider.hsla(),
            text: p.text.hsla(),
            sub: p.text_secondary.hsla(),
            accent: look.accent.hsla(),
            ink: p.accent_text.hsla(),
            bad: p.danger.hsla(),
        }
    }

    fn new(style: &crate::dock::Style, dark: bool, glass: bool) -> Self {
        let c = |v| Hsla::from(rgba(v));
        let bad = rgb(if dark { 0xff99a4 } else { 0xc42b1c }).into();
        if let Some(live) = style.live {
            let [
                solid,
                wash,
                card,
                hover,
                pressed,
                line,
                text,
                sub,
                accent,
                ink,
            ] = live.colors.map(c);
            return Self {
                scale: 1.,
                wash: transparent_black(),
                bg: if glass { wash } else { solid },
                card,
                soft: card,
                hover,
                pressed,
                line,
                text,
                sub,
                accent,
                ink,
                bad,
            };
        }
        let bg = match (dark, glass, style.flat) {
            (true, true, _) => 0x00000047,
            (false, true, _) => 0xffffff73,
            (true, false, true) => 0x1c1c1eff,
            (false, false, true) => 0xf5f5f7ff,
            (true, false, false) => 0x1c1c1ed1,
            (false, false, false) => 0xf5f5f7db,
        };
        let card = c(if dark { 0xffffff1a } else { 0x00000012 });
        let [accent_dark, accent_light] = style.accent.unwrap_or([0x60cdff, 0x005fb8]);
        Self {
            scale: 1.,
            wash: transparent_black(),
            bg: c(bg),
            card,
            soft: card,
            hover: c(if dark { 0xffffff1a } else { 0x00000014 }),
            pressed: c(if dark { 0xffffff29 } else { 0x00000021 }),
            line: c(if dark { 0xffffff38 } else { 0x00000033 }),
            text: style
                .text
                .map(|v| rgb(v).into())
                .unwrap_or_else(|| c(if dark { 0xfffffff0 } else { 0x1a1a1aeb })),
            sub: style
                .text
                .map(|v| rgb(v).into())
                .unwrap_or_else(|| c(if dark { 0xffffffb3 } else { 0x0000009e })),
            accent: rgb(if dark { accent_dark } else { accent_light }).into(),
            ink: c(if dark { 0x000000e6 } else { 0xffffffff }),
            bad,
        }
    }

    fn card(self) -> Div {
        v_flex()
            .flex_shrink_0()
            .gap(px(8.))
            .rounded(px(RADIUS))
            .p(px(PAD))
            .bg(self.card)
    }

    fn small(self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(12. * self.scale))
            .line_height(px(17. * self.scale))
            .text_color(self.sub)
            .child(text.into())
    }

    fn title(self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(14. * self.scale))
            .line_height(px(20. * self.scale))
            .font_weight(FontWeight::SEMIBOLD)
            .truncate()
            .child(text.into())
    }

    fn labels(self, title: impl Into<SharedString>, sub: impl Into<SharedString>) -> Div {
        v_flex()
            .min_w_0()
            .flex_1()
            .gap(px(1.))
            .child(self.title(title))
            .child(self.small(sub).truncate())
    }

    fn disc(self, icon: L, lit: bool) -> Div {
        h_flex()
            .size(px(40.))
            .flex_shrink_0()
            .justify_center()
            .rounded_full()
            .bg(if lit { self.accent } else { self.soft })
            .child(glyph(icon, 19., if lit { self.ink } else { self.text }))
    }

    fn switch(self, on: bool) -> Div {
        h_flex()
            .flex_shrink_0()
            .w(px(40.))
            .h(px(20.))
            .px(px(3.))
            .rounded_full()
            .border_1()
            .border_color(if on { self.accent } else { self.sub })
            .bg(if on { self.accent } else { transparent_black() })
            .when(on, |s| s.justify_end())
            .child(
                div()
                    .size(px(12.))
                    .rounded_full()
                    .bg(if on { self.ink } else { self.sub }),
            )
    }

    fn pin(self, label: &'static str, pin: &str) -> Div {
        h_flex()
            .min_w_0()
            .gap(px(8.))
            .justify_between()
            .child(self.small(label).flex_1())
            .child(
                div()
                    .text_size(px(23. * self.scale))
                    .line_height(px(30. * self.scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(self.accent)
                    .child(pin.to_string()),
            )
    }
}

fn glyph(ic: L, sz: f32, color: Hsla) -> Icon {
    Icon::new(ic).size(px(sz)).flex_shrink_0().text_color(color)
}

fn bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let mut x = n as f64 / 1024.;
    for u in ["KB", "MB", "GB"] {
        if x < 1024. {
            return format!("{x:.1} {u}");
        }
        x /= 1024.;
    }
    format!("{x:.1} TB")
}

enum Surface {
    Plain,
    Card,
    Button,
    Selected,
    Primary,
}

// All interactive rows, including the two receiving modes, are keyboard stops.
// A disabled row has no callback or keyboard stop while the helper is busy.
fn control(
    id: impl Into<SharedString>,
    action: Option<A>,
    surface: Surface,
    c: Colors,
    cx: &mut Context<Panel>,
) -> Stateful<Div> {
    let (bg, hover, pressed, focus) = match surface {
        Surface::Plain => (transparent_black(), c.hover, c.pressed, c.accent),
        Surface::Card => (c.card, c.pressed, c.text.opacity(0.22), c.accent),
        Surface::Button => (c.soft, c.hover, c.pressed, c.accent),
        Surface::Selected => (c.soft, c.hover, c.pressed, c.text),
        Surface::Primary => (
            c.accent,
            c.accent.opacity(0.90),
            c.accent.opacity(0.80),
            c.ink,
        ),
    };
    let row = h_flex()
        .id(id.into())
        .flex_shrink_0()
        .min_w_0()
        .gap(px(GAP))
        .bg(bg)
        .border_1()
        .border_color(if matches!(surface, Surface::Selected) {
            c.accent
        } else {
            transparent_black()
        });
    let Some(action) = action else {
        return row.opacity(0.65);
    };
    // GPUI translates Enter and Space into a click on the focused tab stop.
    row.tab_index(0)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .focus_visible(move |s| s.border_color(focus))
        .on_click(cx.listener(move |p, _, w, cx| p.act(action.clone(), w, cx)))
}

fn circle(
    id: impl Into<SharedString>,
    icon: L,
    tip: &'static str,
    action: A,
    c: Colors,
    cx: &mut Context<Panel>,
) -> Stateful<Div> {
    control(id, Some(action), Surface::Card, c, cx)
        .size(px(28.))
        .justify_center()
        .rounded_full()
        .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
        .child(glyph(icon, 15., c.text))
}

fn button(
    id: &'static str,
    icon: L,
    label: &'static str,
    action: A,
    primary: bool,
    c: Colors,
    cx: &mut Context<Panel>,
) -> Stateful<Div> {
    let fg = if primary { c.ink } else { c.text };
    let surface = if primary {
        Surface::Primary
    } else {
        Surface::Button
    };
    control(id, Some(action), surface, c, cx)
        .justify_center()
        .h(px(34.))
        .px(px(10.))
        .gap(px(7.))
        .rounded(px(7.))
        .text_size(px(13. * c.scale))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(glyph(icon, 15., fg))
        .child(label)
}

fn qr(rows: &[String]) -> impl IntoElement {
    let rows = rows.to_vec();
    let cell = px((196. / rows.len().max(1) as f32).floor().max(1.));
    let side = cell * rows.len() as f32;
    div().bg(white()).p(cell * 4.).rounded(px(8.)).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, w, _| {
                for (y, row) in rows.iter().enumerate() {
                    for (x, v) in row.bytes().enumerate() {
                        if v == b'1' {
                            let origin = bounds.origin + point(cell * x as f32, cell * y as f32);
                            w.paint_quad(fill(Bounds::new(origin, size(cell, cell)), black()));
                        }
                    }
                }
            },
        )
        .size(side),
    )
}

impl Panel {
    fn header(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let offer = !self.offers.is_empty();
        let sending = self.sending();
        let back = !offer && (self.settings || (self.has_payload() && !sending));
        let title = if offer {
            self.t(Key::Incoming)
        } else if self.settings {
            self.t(Key::Settings)
        } else if self.show_qr && !self.qr.is_empty() && !self.retry && !sending {
            self.t(Key::QrCode)
        } else if self.has_payload() {
            self.t(Key::Send)
        } else {
            "Quick Share"
        };
        let hide = self.receiving.is_some() || !self.transfers.is_empty() || offer;
        h_flex()
            .flex_shrink_0()
            .h(px(32.))
            .gap(px(8.))
            .when(back, |d| {
                d.child(circle(
                    "back",
                    L::ArrowLeft,
                    self.t(Key::Back),
                    A::Back,
                    c,
                    cx,
                ))
            })
            .when(!back, |d| {
                d.child(
                    div().pl(px(4.)).child(
                        svg()
                            .data(include_bytes!("../assets/quick-share.svg"))
                            .size(px(19.))
                            .text_color(c.text),
                    ),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_size(px(14. * c.scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .when(!offer && !self.settings, |d| {
                d.child(circle(
                    "settings",
                    L::Settings,
                    self.t(Key::Settings),
                    A::Settings,
                    c,
                    cx,
                ))
            })
            .child(circle(
                "close",
                L::X,
                if hide {
                    self.t(Key::Hide)
                } else {
                    self.t(Key::Close)
                },
                A::Close,
                c,
                cx,
            ))
    }

    fn duration_label(&self, always: bool) -> &'static str {
        if always {
            self.t(Key::Always)
        } else {
            self.t(Key::TenMinutes)
        }
    }

    fn status(&self) -> String {
        if self.switching {
            return self.t(Key::Updating).to_owned();
        }
        if let Some(sec) = self.remaining_secs() {
            return format!("{} {:02}:{:02}", self.t(Key::Remaining), sec / 60, sec % 60);
        }
        if self.receiving.is_some() {
            self.t(Key::UntilOff).to_owned()
        } else {
            self.duration_label(self.always).to_owned()
        }
    }

    fn reception(&self, c: Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.receiving.is_some();
        let tip = if on {
            self.t(Key::StopReceiving)
        } else if self.always {
            self.t(Key::StartAlways)
        } else {
            self.t(Key::StartTimed)
        };
        let title = if on {
            self.t(Key::ReceivingOn)
        } else {
            self.t(Key::ReceivingOff)
        };
        control(
            "receive",
            (!self.switching).then_some(A::Receive),
            Surface::Card,
            c,
            cx,
        )
        .h(px(TILE))
        .px(px(11.))
        .rounded(px(RADIUS))
        .tooltip(move |w, cx| Tooltip::new(tip).build(w, cx))
        .child(c.disc(L::Radio, on))
        .child(c.labels(title, self.status()))
        .child(c.switch(on))
    }

    fn modes(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut options = h_flex().gap(px(6.));
        for (always, id, icon) in [(false, "timer", L::Timer), (true, "always", L::Infinity)] {
            let selected = self.always == always;
            let color = if selected { c.accent } else { c.sub };
            let surface = if selected {
                Surface::Selected
            } else {
                Surface::Button
            };
            let segment = control(
                id,
                (!self.switching).then_some(A::SetAlways(always)),
                surface,
                c,
                cx,
            )
            .flex_1()
            .justify_center()
            .rounded(px(7.))
            .h(px(34.))
            .gap(px(6.))
            .child(glyph(icon, 16., color))
            .child(self.duration_label(always));
            options = options.child(segment);
        }
        let hint = if self.always {
            self.t(Key::AlwaysHint)
        } else {
            self.t(Key::TimerHint)
        };
        c.card()
            .min_h(px(116.))
            .justify_between()
            .child(
                h_flex()
                    .gap(px(6.))
                    .child(c.title(self.t(Key::ReceiveMode)).flex_1())
                    .when(self.receiving.is_some() || self.switching, |d| {
                        d.child(c.small(self.status()))
                    }),
            )
            .child(options)
            .child(c.small(hint))
    }

    fn destination(&self, c: Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let path = self.folder.display().to_string();
        let disabled = self.settings && (self.receiving.is_some() || self.switching);
        let title = if self.settings {
            self.t(Key::SaveTo)
        } else {
            self.t(Key::ReceivedFiles)
        };
        // Keep the destination itself visible when the parent path is long.
        let label = if path.chars().count() > 30 {
            self.folder
                .file_name()
                .map(|name| format!("…\\{}", name.to_string_lossy()))
                .unwrap_or_else(|| path.clone())
        } else {
            path.clone()
        };
        let action = if self.settings {
            A::Pick(Pick::Destination)
        } else {
            A::Open(path.clone())
        };
        let tip = if disabled {
            self.t(Key::StopToChange).to_owned()
        } else {
            path
        };
        control(
            if self.settings { "destination" } else { "open" },
            (!disabled).then_some(action),
            if self.settings {
                Surface::Card
            } else {
                Surface::Plain
            },
            c,
            cx,
        )
        .h(px(if self.settings { TILE } else { 57. }))
        .px(px(13.))
        .gap(px(12.))
        .rounded(px(RADIUS))
        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
        .child(glyph(L::FolderOpen, 18., c.text))
        .child(c.labels(title, label))
        .when(self.settings && !disabled, |d| {
            d.child(div().text_color(c.accent).child(self.t(Key::Change)))
        })
        .when(!self.settings || disabled, |d| {
            d.child(glyph(
                if disabled { L::Lock } else { L::ChevronRight },
                14.,
                c.sub,
            ))
        })
    }

    fn home_view(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let active = self.receiving.is_some();
        let mut body = v_flex().flex_shrink_0().gap(px(GAP));
        if self.settings {
            body = body.child(self.modes(c, cx)).child(self.destination(c, cx));
        } else {
            let clipboard = control("clipboard", Some(A::Clipboard), Surface::Plain, c, cx)
                .h(px(57.))
                .rounded(px(RADIUS))
                .px(px(13.))
                .gap(px(12.))
                .child(glyph(L::Clipboard, 18., c.text))
                .child(c.labels(self.t(Key::SendClipboard), self.t(Key::TextOrLink)))
                .child(c.small("Ctrl+V"));
            let actions = v_flex()
                .flex_shrink_0()
                .rounded(px(RADIUS))
                .bg(c.card)
                .child(clipboard)
                .child(div().h(px(1.)).ml(px(44.)).mr(px(14.)).bg(c.line))
                .child(self.destination(c, cx));
            body = body.child(self.reception(c, cx)).child(actions);
        }
        let (icon, note) = if self.settings && active {
            (L::Lock, self.t(Key::StopToChange))
        } else if active {
            (L::Radio, self.t(Key::Background))
        } else {
            (L::ShieldCheck, self.t(Key::ConfirmEach))
        };
        body.child(
            h_flex()
                .min_h(px(22.))
                .gap(px(7.))
                .px(px(4.))
                .child(glyph(
                    icon,
                    14.,
                    if active && !self.settings {
                        c.accent
                    } else {
                        c.sub
                    },
                ))
                .child(c.small(note)),
        )
    }

    fn send_view(&self, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut v = v_flex().flex_shrink_0().gap(px(GAP));
        if self.show_qr && !self.qr.is_empty() && !self.retry && !self.sending() {
            return v
                .items_center()
                .pt(px(12.))
                .child(qr(&self.qr))
                .child(c.title(self.t(Key::ScanCode)))
                .child(c.small(self.t(Key::ChooseDevice)));
        }
        if let Some(text) = &self.payload.text {
            v = v.child(
                c.card().child(
                    h_flex()
                        .gap(px(GAP))
                        .child(glyph(L::Clipboard, 18., c.sub))
                        .child(c.labels(
                            self.t(Key::TextOrLink),
                            text.chars().take(250).collect::<String>(),
                        )),
                ),
            );
        } else if self.packing.is_some() {
            return v.child(
                c.card().child(
                    h_flex()
                        .gap(px(GAP))
                        .child(glyph(L::FileArchive, 18., c.accent))
                        .child(c.labels(self.t(Key::Preparing), bytes(self.packed)))
                        .child(circle(
                            "stop-pack",
                            L::X,
                            self.t(Key::Cancel),
                            A::StopPack,
                            c,
                            cx,
                        )),
                ),
            );
        } else if let Some(p) = &self.prepared {
            // Four rows and the first recipient fit without stretching the Dock flyout.
            let mut list = v_flex().id("files-list").max_h(px(76. * c.scale)).overflow_y_scroll();
            for path in &p.paths {
                let icon = if path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("zip"))
                {
                    L::FileArchive
                } else {
                    L::File
                };
                list = list.child(
                    h_flex()
                        .h(px(19. * c.scale))
                        .flex_shrink_0()
                        .gap(px(8.))
                        .child(glyph(icon, 14., c.sub))
                        .child(
                            div().min_w_0().truncate().child(
                                path.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string(),
                            ),
                        ),
                );
            }
            v = v.child(
                c.card().py(px(7.)).gap(px(4.))
                    .child(
                        h_flex()
                            .justify_between()
                            .child(c.title(format!(
                                "{} · {}",
                                self.t(Key::Selected),
                                p.paths.len()
                            )))
                            .child(c.small(bytes(p.bytes))),
                    )
                    .child(list),
            );
        }
        if self.retry || self.sending() {
            return v;
        }
        v = v.child(
            h_flex()
                .gap(px(8.))
                .pl(px(4.))
                .child(c.title(self.t(Key::Nearby)).flex_1())
                .when(!self.qr.is_empty(), |d| {
                    d.child(circle("qr", L::QrCode, self.t(Key::ShowQr), A::Qr, c, cx))
                })
                .child(circle(
                    "scan",
                    L::RefreshCw,
                    self.t(Key::SearchAgain),
                    A::Rescan,
                    c,
                    cx,
                )),
        );
        if self.peers.is_empty() {
            let hint = v_flex()
                .min_w_0()
                .flex_1()
                .gap(px(2.))
                .child(c.title(self.t(Key::Searching)))
                .child(c.small(self.t(Key::SearchHint)));
            let search = h_flex()
                .gap(px(GAP))
                .child(c.disc(L::Radio, true))
                .child(hint);
            v = v.child(c.card().py(px(7.)).child(search));
        } else {
            for (id, name) in &self.peers {
                v = v.child(
                    control(
                        format!("peer-{id}"),
                        Some(A::Peer(id.clone())),
                        Surface::Card,
                        c,
                        cx,
                    )
                    .h(px(60.))
                    .rounded(px(RADIUS))
                    .px(px(11.))
                    .child(c.disc(L::Smartphone, false))
                    .child(c.title(name.clone()).flex_1().min_w_0())
                    .child(glyph(L::Send, 17., c.accent)),
                );
            }
        }
        v
    }

    fn inbox(&self, o: &crate::backend::Offer, c: Colors, cx: &mut Context<Self>) -> Div {
        let note = match &o.description {
            Some(s) if !s.is_empty() => s.clone(),
            _ => bytes(o.total),
        };
        let mut card = c
            .card()
            .child(
                h_flex()
                    .gap(px(10.))
                    .child(c.disc(L::Smartphone, true))
                    .child(c.labels(o.name.clone().unwrap_or_else(|| "Android".into()), note)),
            )
            .when_some(o.pin.as_ref(), |d, pin| {
                d.child(c.pin(self.t(Key::CompareCode), pin))
            });
        if let Some(files) = &o.files {
            let mut list = v_flex()
                .id("incoming-files")
                .max_h(px(72.))
                .overflow_y_scroll();
            for file in files {
                list = list.child(
                    h_flex()
                        .h(px(24. * c.scale))
                        .gap(px(8.))
                        .flex_shrink_0()
                        .child(glyph(L::File, 14., c.sub))
                        .child(div().min_w_0().truncate().child(file.clone())),
                );
            }
            card = card.child(list);
        }
        v_flex()
            .flex_shrink_0()
            .gap(px(GAP))
            .child(
                card.child(
                    h_flex()
                        .gap(px(8.))
                        .child(glyph(L::FolderOpen, 14., c.sub))
                        .child(c.small(o.folder.display().to_string()).min_w_0().truncate()),
                ),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(
                        button(
                            "reject",
                            L::X,
                            self.t(Key::Decline),
                            A::Answer(false),
                            false,
                            c,
                            cx,
                        )
                        .flex_1(),
                    )
                    .child(
                        button(
                            "accept",
                            L::Check,
                            self.t(Key::Accept),
                            A::Answer(true),
                            true,
                            c,
                            cx,
                        )
                        .flex_1(),
                    ),
            )
    }

    fn transfer(
        &self,
        id: &str,
        t: &crate::panel::Transfer,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let pct = if t.total > 0 {
            ((t.done as f64 / t.total as f64) * 100.).min(100.)
        } else {
            0.
        };
        let direction = if t.outgoing {
            self.t(Key::Sending)
        } else {
            self.t(Key::Receiving)
        };
        c.card()
            .child(
                h_flex()
                    .gap(px(10.))
                    .child(c.disc(if t.outgoing { L::Upload } else { L::Download }, true))
                    .child(c.labels(t.name.clone(), direction))
                    .child(circle(
                        format!("cancel-{id}"),
                        L::X,
                        self.t(Key::CancelTransfer),
                        A::Cancel(id.to_owned()),
                        c,
                        cx,
                    )),
            )
            .when_some(t.pin.as_ref().filter(|_| t.done == 0), |d, pin| {
                d.child(c.pin(self.t(Key::CompareCode), pin))
            })
            .when(t.total > 0, |d| {
                d.child(
                    div().h(px(4.)).rounded_full().bg(c.soft).child(
                        div()
                            .rounded_full()
                            .h_full()
                            .bg(c.accent)
                            .w(relative(pct as f32 / 100.)),
                    ),
                )
                .child(
                    h_flex()
                        .justify_between()
                        .child(c.small(format!("{} / {}", bytes(t.done), bytes(t.total))))
                        .child(c.small(format!("{pct:.0}%"))),
                )
            })
    }

    fn notice(&self, key: Key, detail: Option<&str>, c: Colors, cx: &mut Context<Self>) -> Div {
        let mut note = c.card().child(
            h_flex()
                .gap(px(8.))
                .child(if self.failed {
                    glyph(L::CircleAlert, 18., c.bad)
                } else {
                    glyph(L::CircleCheck, 18., c.accent)
                })
                .child(
                    v_flex()
                        .min_w_0()
                        .flex_1()
                        .child(self.t(key))
                        .when_some(detail, |d, s| d.child(c.small(s.to_owned()))),
                )
                .when(!self.retry, |d| {
                    d.child(circle(
                        "dismiss",
                        L::X,
                        self.t(Key::Dismiss),
                        A::Dismiss,
                        c,
                        cx,
                    ))
                }),
        );
        if self.retry {
            note = note.child(
                button(
                    "retry",
                    L::RotateCw,
                    self.t(Key::Retry),
                    A::Retry,
                    true,
                    c,
                    cx,
                )
                .w_full(),
            );
        }
        if let Some(text) = &self.received {
            note = note
                .child(
                    div()
                        .truncate()
                        .child(text.chars().take(300).collect::<String>()),
                )
                .child(button("copy", L::Copy, self.t(Key::Copy), A::Copy, false, c, cx).w_full());
            if let Some(url) = crate::native::received_url(text) {
                note = note.child(
                    button(
                        "link",
                        L::ExternalLink,
                        self.t(Key::OpenLink),
                        A::Open(url),
                        false,
                        c,
                        cx,
                    )
                    .w_full(),
                );
            }
        }
        if let Some(folder) = &self.arrived {
            note = note.child(
                button(
                    "arrived",
                    L::FolderOpen,
                    self.t(Key::OpenFolder),
                    A::Open(folder.display().to_string()),
                    false,
                    c,
                    cx,
                )
                .w_full(),
            );
        }
        note
    }
}

impl Render for Panel {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (running, opacity) = self.glass.frame(w);
        let c = match self.look.as_deref() {
            Some(look) => Colors::host(look, running),
            None => Colors::new(&self.style, self.style.dark(&self.theme, w), running),
        };
        let mut content = v_flex()
            .id("scroll")
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .gap(px(GAP));
        if let Some(o) = self.offers.front() {
            content = content.child(self.inbox(o, c, cx));
        } else {
            for (id, t) in &self.transfers {
                content = content.child(self.transfer(id, t, c, cx));
            }
            if let Some((key, detail)) = &self.message {
                content = content.child(self.notice(*key, detail.as_ref().map(|detail| self.notice_detail(detail)), c, cx));
            }
            content = content.child(if self.has_payload() && !self.settings {
                self.send_view(c, cx)
            } else {
                self.home_view(c, cx)
            });
        }
        let font = self.look.as_ref().map(|l| l.font.trim()).filter(|s| !s.is_empty());
        v_flex()
            .size_full()
            .when_some(font, |d, family| d.font_family(family.to_owned()))
            .text_size(px(13. * c.scale))
            .line_height(px(18. * c.scale))
            .bg(c.bg)
            .text_color(c.text)
            .track_focus(&self.focus)
            .child(
                v_flex()
                    .size_full()
                    .bg(c.wash)
                    .p(px(PAD))
                    .gap(px(GAP))
                    .opacity(opacity)
                    .mt(px(6. * (1. - opacity)))
                    .child(self.header(c, cx))
                    .child(content),
            )
            .on_drop(cx.listener(|p, paths: &ExternalPaths, w, cx| {
                p.select(paths.paths().to_vec());
                p.resize(w, cx);
                cx.notify();
            }))
            .on_key_down(cx.listener(
                |p, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                    "escape" => p.act(A::Close, w, cx),
                    "tab" => {
                        cx.stop_propagation();
                        if e.keystroke.modifiers.shift {
                            w.focus_prev(cx)
                        } else {
                            w.focus_next(cx)
                        }
                    }
                    "v" if e.keystroke.modifiers.control && !p.settings && p.offers.is_empty() => {
                        p.act(A::Clipboard, w, cx)
                    }
                    _ => {}
                },
            ))
    }
}
