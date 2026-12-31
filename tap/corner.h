// The corner of the clock: its size, its place and which of its parts are seen. Part of tap.cpp.
//
// Everything is a RenderTransform, that changes the drawing and where the mouse finds it, and never the layout: a part that
// nobody wants has almost no size, and the ones before it slide over its place. The corner is anchored at the end of the bar.
#pragma once

#ifdef SOLEIRA_TEST
static constexpr wchar_t FRAME[] = L"Windows.UI.Xaml.Controls.UserControl"; // the stand-in has no taskbar classes
#else
static constexpr wchar_t FRAME[] = L"SystemTray.SystemTrayFrame";
#endif

struct Pose {
    double sx = 1, sy = 1, x = 0, y = 0, cx = 0, cy = 0;
    bool operator==(Pose const&) const = default;
    bool rest() const { return sx == 1 && sy == 1 && x == 0 && y == 0; }
};
// With a scale of zero the accessibility goes on telling the size it had, and who reads the bar would believe it. What is
// gone waits as a speck at the end of the corner, where it makes nothing longer.
static Pose gone(double to_end = 0, bool up = false) { return up ? Pose{0.001, 0.001, 0, to_end} : Pose{0.001, 0.001, to_end, 0}; }

// Only touched by the thread of its bar.
struct Tray {
    struct Moved {
        wx::UIElement what{nullptr};
        wf::IInspectable before{nullptr};
        wx::Media::CompositeTransform by{nullptr};
        Pose pose;
        bool seen = false;
    };
    struct Ear {
        wx::FrameworkElement what{nullptr};
        winrt::event_token token{};
        bool seen = false;
    };
    winrt::weak_ref<wx::FrameworkElement> frame;
    winrt::Windows::UI::Core::CoreDispatcher home{nullptr};
    // held while something of it is not where Windows put it, or nobody could put it back
    wx::FrameworkElement held{nullptr};
    winrt::event_token leaving{};
    std::vector<Moved> moved;
    std::vector<Ear> ears;
};
static std::vector<std::shared_ptr<Tray>> trays; // behind the gate

static void arrange(std::shared_ptr<Tray> const& c) noexcept;

static void meet(wx::FrameworkElement const& frame) {
    auto c = std::make_shared<Tray>();
    c->frame = frame;
    c->home = frame.Dispatcher();
    {
        std::lock_guard lock(gate);
        for (auto& o : trays)
            if (o->frame.get() == frame) return;
        trays.push_back(c);
    }
    if (wanted) arrange(c);
}

static void put_back(Tray::Moved const& m) {
    if (m.before == wx::DependencyProperty::UnsetValue()) m.what.ClearValue(wx::UIElement::RenderTransformProperty());
    else m.what.SetValue(wx::UIElement::RenderTransformProperty(), m.before);
}
static void put(Tray& c, wx::UIElement const& e, Pose const& p) {
    auto m = std::find_if(c.moved.begin(), c.moved.end(), [&](auto& m) { return m.what == e; });
    if (m == c.moved.end()) {
        if (p.rest()) return;
        c.moved.push_back({e, e.ReadLocalValue(wx::UIElement::RenderTransformProperty())});
        m = c.moved.end() - 1;
    } else if (p.rest()) return; // not seen: the end of the turn gives it back
    m->seen = true;
    if (m->by && m->pose == p) return;
    if (!m->by) m->by = wx::Media::CompositeTransform();
    auto& t = m->by;
    t.CenterX(p.cx), t.CenterY(p.cy);
    t.ScaleX(p.sx), t.ScaleY(p.sy);
    t.TranslateX(p.x), t.TranslateY(p.y);
    if (m->pose.rest()) e.RenderTransform(t);
    m->pose = p;
}
// When this one changes its size, everything is arranged again.
static void listen(std::shared_ptr<Tray> const& c, wx::FrameworkElement const& e) {
    for (auto& o : c->ears)
        if (o.what == e) return void(o.seen = true);
    auto token = e.SizeChanged([w = std::weak_ptr(c)](auto&&, auto&&) {
        if (auto c = w.lock()) arrange(c);
    });
    c->ears.push_back({e, token, true});
}

// The first one under this that is what is looked for, from the top down.
template <class F> static wx::FrameworkElement below(wx::DependencyObject const& at, F const& is, int deep = 14) {
    if (!at || !deep) return nullptr;
    int n = wx::Media::VisualTreeHelper::GetChildrenCount(at);
    for (int i = 0; i < n; i++) {
        auto o = wx::Media::VisualTreeHelper::GetChild(at, i);
        auto e = o.try_as<wx::FrameworkElement>();
        if (e && is(e)) return e;
        if (auto f = below(o, is, deep - 1)) return f;
    }
    return nullptr;
}
static wx::FrameworkElement named(wx::DependencyObject const& at, wchar_t const* name) {
    return below(at, [&](auto& e) { return e.Name() == name; });
}
static bool upright(wx::Controls::StackPanel const& p) { return p.Orientation() == wx::Controls::Orientation::Vertical; }
static double span(wx::FrameworkElement const& e, bool up) {
    auto r = wx::Controls::Primitives::LayoutInformation::GetLayoutSlot(e);
    return up ? r.Height : r.Width;
}
// The plates that light up under the mouse: made for the size of Windows, a big corner would have them cut by the ends of the bar.
static void fit(Tray& c, wx::DependencyObject const& at, double most, bool up, int deep = 14) {
    if (!at || !deep) return;
    int n = wx::Media::VisualTreeHelper::GetChildrenCount(at);
    for (int i = 0; i < n; i++) {
        auto o = wx::Media::VisualTreeHelper::GetChild(at, i);
        auto e = o.try_as<wx::FrameworkElement>();
        if (e && e.Name() == L"BackgroundBorder") {
            double w = e.ActualWidth(), h = e.ActualHeight(), has = up ? w : h;
            if (has <= most || has <= 0) continue;
            auto m = std::find_if(c.moved.begin(), c.moved.end(), [&](auto& m) { return m.seen && m.what == e; });
            Pose p = m == c.moved.end() ? Pose{} : m->pose;
            (up ? p.sx : p.sy) = most / has;
            (up ? p.cx : p.cy) = has / 2;
            put(c, e, p);
        } else fit(c, o, most, up, deep - 1);
    }
}
static Pose slid(double by, bool up) { return up ? Pose{1, 1, 0, by} : Pose{1, 1, by, 0}; }

// What one of the icons that share a button is. The names that Windows gives them change with its language, their drawings
// do not.
static uint32_t kind(wx::FrameworkElement const& item) {
    auto is = [&](wchar_t const* piece) { return !!below(item, [&](auto& e) { return wcsstr(winrt::get_class_name(e).c_str(), piece); }); };
    if (is(L"DateTimeIconContent")) return CLOCK | DAY;
    if (is(L"Battery")) return BATTERY;
    auto base = named(item, L"Base");
    auto text = base ? named(base, L"InnerTextBlock").try_as<wx::Controls::TextBlock>() : nullptr;
    auto s = text ? text.Text() : winrt::hstring();
    uint32_t g = s.empty() ? 0 : s[0];
    if ((g >= 0xE992 && g <= 0xE995) || g == 0xE74F || g == 0xE767 || g == 0xE198 || g == 0xEA85 || g == 0xEBC5) return SOUND;
    if ((g >= 0xE850 && g <= 0xE85F) || g == 0xE83E || g == 0xE83F || g == 0xE996 || (g >= 0xEBA0 && g <= 0xEBC0) || g == 0xEC02) return BATTERY;
    return NETWORK;
}
// The time over the date: with only one of them, it goes to the middle. Says how much shorter they became.
static double clock(std::shared_ptr<Tray> const& c, wx::FrameworkElement const& item, uint32_t hidden) {
    auto time = named(item, L"TimeInnerTextBlock").try_as<wx::Controls::TextBlock>(), date = named(item, L"DateInnerTextBlock").try_as<wx::Controls::TextBlock>();
    if (!time || !date) return 0;
    listen(c, time);
    listen(c, date);
    if (!(hidden & (CLOCK | DAY))) return 0;
    auto off = hidden & CLOCK ? time : date, on = hidden & CLOCK ? date : time;
    auto home = wx::Media::VisualTreeHelper::GetParent(on).try_as<wx::FrameworkElement>();
    put(*c, off, gone());
    if (!home) return 0;
    auto at = wx::Controls::Primitives::LayoutInformation::GetLayoutSlot(on);
    double less = std::max(0.0, home.ActualWidth() - on.ActualWidth());
    auto side = on.TextAlignment();
    double left = side == wx::TextAlignment::Right || side == wx::TextAlignment::End ? less : side == wx::TextAlignment::Center ? less / 2 : 0;
    put(*c, on, {1, 1, -left, (home.ActualHeight() - at.Height) / 2 - at.Y});
    return less;
}
// The button of the network and the sound, or the one of the clock and the bell. Says how much shorter it became, all of it
// when nothing is left.
static double shared(std::shared_ptr<Tray> const& c, wx::FrameworkElement const& button, uint32_t hidden, bool bell, double space) {
    auto presenter = below(button, [](auto& e) { return !!e.try_as<wx::Controls::ItemsPresenter>(); });
    auto panel = presenter ? below(presenter, [](auto& e) { return !!e.try_as<wx::Controls::StackPanel>(); }).try_as<wx::Controls::StackPanel>() : nullptr;
    if (!panel) return 0;
    listen(c, panel);
    bool up = upright(panel), any = false; // `lost` is less than nothing when what is between them is more than what is gone
    double lost = 0, long_ = up ? button.ActualHeight() : button.ActualWidth();
    for (auto child : panel.Children()) {
        auto item = child.try_as<wx::FrameworkElement>();
        if (!item) continue;
        uint32_t k = kind(item);
        if (bell && !(k & CLOCK)) k = BELL;
        if ((hidden & k) == k) {
            put(*c, item, gone());
            lost += span(item, up);
            continue;
        }
        if (any) lost -= space;
        any = true;
        put(*c, item, slid(-lost, up));
        if (k & CLOCK) {
            double less = clock(c, item, hidden);
            if (!up) lost += less;
        }
    }
    if (!any) return long_;
    // the plate that shows under the mouse
    if (auto plate = named(button, L"BackgroundBorder"); plate && lost != 0 && long_ > lost) put(*c, plate, up ? Pose{1, (long_ - lost) / long_} : Pose{(long_ - lost) / long_, 1});
    return lost;
}

static Corner* order_of(wx::FrameworkElement const& frame) {
    auto root = frame.XamlRoot();
    if (!root) return nullptr;
    auto size = root.Size();
    double k = root.RasterizationScale();
    // two bars with the same size are told the same thing
    for (auto& o : page->corner)
        if (o.scale > 0 && std::abs(size.Width * k - o.wide) < 3 && std::abs(size.Height * k - o.tall) < 3) return &o;
    return nullptr;
}

static void arrange(std::shared_ptr<Tray> const& c) noexcept try {
    auto frame = c->held ? c->held : c->frame.get();
    if (!frame) return;
    for (auto& m : c->moved) m.seen = false;
    for (auto& e : c->ears) e.seen = false;
    auto order = wanted ? order_of(frame) : nullptr;
    uint32_t hidden = order ? page->hidden : 0;
    auto grid = order ? named(frame, L"SystemTrayFrameGrid").try_as<wx::Controls::StackPanel>() : nullptr;
    if (grid && (hidden || order->scale != 1 || order->along != 0 || order->across != 0 || order->space != 0)) {
        if (!c->held) {
            c->held = frame;
            c->leaving = frame.Unloaded([w = std::weak_ptr(c)](auto&&, auto&&) {
                if (auto c = w.lock()) {
                    for (auto& m : c->moved) put_back(m);
                    for (auto& e : c->ears) e.what.SizeChanged(e.token);
                    c->moved.clear(), c->ears.clear();
                    if (c->held) c->held.Unloaded(c->leaving);
                    c->held = nullptr;
                }
            });
        }
        listen(c, grid);
        bool up = upright(grid), any = false;
        auto kids = grid.Children();
        double lost = 0, past = 0, whole = up ? grid.ActualHeight() : grid.ActualWidth(), strip = 0;
        for (int i = (int)kids.Size() - 1; i >= 0; i--) {
            auto e = kids.GetAt(i).try_as<wx::FrameworkElement>();
            if (!e) continue;
            listen(c, e);
            auto name = e.Name();
            double w = up ? e.ActualHeight() : e.ActualWidth(), own = 0;
            if (name == L"ShowDesktopStack") {
                // the room of this strip is what keeps the rest from the end of the bar
                strip = w;
                past = w;
                if (hidden & DESKTOP) put(*c, e, gone(w, up));
                continue;
            }
            if (name == L"ControlCenterButton" || name == L"NotificationCenterButton") own = shared(c, e, hidden, name == L"NotificationCenterButton", order->space);
            else {
                uint32_t k = name == L"NotifyIconStack" ? ARROW : name == L"NotificationAreaIcons" ? ICONS : name == L"MainStack" ? NOTICES : name == L"NonActivatableStack" ? KEYBOARD : name == L"SecondaryClockStack" ? CLOCK : 0;
                if (k & hidden) own = w;
            }
            if (w > 0 && own < w) {
                if (any) lost -= order->space;
                any = true;
            }
            lost += own;
            past += w;
            put(*c, e, w > 0 && own >= w ? gone(past, up) : slid(lost, up));
            if (order->scale > 1 && own < w) fit(*c, e, ((up ? grid.ActualWidth() : grid.ActualHeight()) - 6) / order->scale, up);
        }
        double length = std::max(0.0, whole - lost);
        if (length <= strip + 0.5) length = 0;
        double k = order->scale, along = order->along;
        if (order->room > 0) along = std::min(along, order->room - length * k);
        along = std::max(0.0, along);
        double h = up ? grid.ActualWidth() : grid.ActualHeight();
        Pose all{k, k, up ? order->across : -along, up ? -along : order->across, up ? h / 2 : whole, up ? whole : h / 2};
        put(*c, grid, all);
        order->placed = (float)along;
        order->length = (float)length;
    } else if (order) {
        order->placed = 0;
        order->length = -1;
    }
    std::erase_if(c->moved, [](auto& m) {
        if (!m.seen) put_back(m);
        return !m.seen;
    });
    std::erase_if(c->ears, [](auto& e) {
        if (!e.seen) e.what.SizeChanged(e.token);
        return !e.seen;
    });
    if (c->held && c->moved.empty() && c->ears.empty()) {
        c->held.Unloaded(c->leaving);
        c->held = nullptr;
    }
} catch (...) {
    oops();
}
