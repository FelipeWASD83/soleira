// The only piece of Soleira that enters the Explorer, and the only one in C++.
//
// Since Windows 11 the background of the taskbar is drawn by XAML inside the Explorer, and no window of another program
// can reach it. The door is the official one for XAML tools ("XAML Diagnostics", xamlOM.h): Windows loads this DLL and
// hands it the tree. It is C++ because neither that header nor Windows.UI.Xaml has a projection for Rust any more.
//
// It does two things: finds the rectangles that paint the background and makes them transparent, and gives the parts of the
// corner of the clock another size, another place or none, all of it with transforms of the drawing (corner.h). It remembers
// what everything had. It never draws, never removes, never collapses and never asks for another layout. When the program
// that asked ends, however it ends, everything goes back to what it was. Any surprise is swallowed and counted.
#include <windows.h>
#include <ocidl.h>
#include <xamlom.h>
#undef GetCurrentTime
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.UI.Core.h>
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Controls.h>
#include <winrt/Windows.UI.Xaml.Controls.Primitives.h>
#include <winrt/Windows.UI.Xaml.Media.h>
#include <winrt/Windows.UI.Xaml.Shapes.h>
#include <atomic>
#include <memory>
#include <mutex>
#include <thread>
#include <vector>
#include "order.h"

namespace wf = winrt::Windows::Foundation;
namespace wx = winrt::Windows::UI::Xaml;
using namespace soleira;

// {6D7E2B54-0C3A-4B0E-9C41-5A1E5F0B7A21}
static constexpr CLSID ME = {0x6d7e2b54, 0x0c3a, 0x4b0e, {0x9c, 0x41, 0x5a, 0x1e, 0x5f, 0x0b, 0x7a, 0x21}};
static constexpr uint32_t VERSION = 5;

#ifdef SOLEIRA_TEST
static constexpr wchar_t PARENT[] = L"Windows.UI.Xaml.Controls.ContentControl"; // the stand-in has no taskbar classes
#else
static constexpr wchar_t PARENT[] = L"Taskbar.TaskbarBackground";
#endif

struct Paint {
    InstanceHandle handle;
    winrt::weak_ref<wx::Shapes::Rectangle> shape;
    winrt::Windows::UI::Core::CoreDispatcher home{nullptr};
    // only touched by its own thread. While it is hidden we hold it, not only its trace: XAML throws away the face of an
    // element that nobody holds, and then there would be nobody to give the old value back to
    wx::Shapes::Rectangle held{nullptr};
    wf::IInspectable before{nullptr};
    winrt::event_token leaving{};
    bool bare = false;
};

static Page* page = nullptr;
static std::mutex gate;
static std::vector<std::shared_ptr<Paint>> paints;
static std::atomic<bool> wanted{false};

static void drop(Paint const* p) {
    std::lock_guard lock(gate);
    std::erase_if(paints, [&](auto& q) { return q.get() == p; });
    if (page) page->found = (uint32_t)paints.size();
}
static void oops() {
    if (page) InterlockedIncrement(&page->failed);
}

#include "corner.h"

// On the thread of the taskbar.
static bool belongs(wx::DependencyObject const& shape) {
    auto at = shape;
    for (int i = 0; i < 6 && at; i++) {
        at = wx::Media::VisualTreeHelper::GetParent(at);
        if (at && winrt::get_class_name(at) == PARENT) return true;
    }
    return false;
}
static void dress(std::shared_ptr<Paint> const& p, bool bare) noexcept try {
    auto shape = p->held ? p->held : p->shape.get();
    if (!shape) return drop(p.get());
    if (p->bare == bare) return;
    if (bare) {
        if (!belongs(shape)) return;
        p->before = shape.ReadLocalValue(wx::UIElement::OpacityProperty());
        // a taskbar that goes away (a monitor was taken out) must not be held
        p->leaving = shape.Unloaded([w = std::weak_ptr(p)](auto&&, auto&&) {
            if (auto p = w.lock()) {
                dress(p, false);
                drop(p.get());
            }
        });
        p->held = shape;
        shape.Opacity(0.0);
        p->bare = true;
        InterlockedIncrement(&page->bare);
    } else {
        if (p->before == wx::DependencyProperty::UnsetValue()) shape.ClearValue(wx::UIElement::OpacityProperty());
        else shape.SetValue(wx::UIElement::OpacityProperty(), p->before);
        shape.Unloaded(p->leaving);
        p->before = nullptr;
        p->held = nullptr;
        p->bare = false;
        InterlockedDecrement(&page->bare);
    }
} catch (...) {
    oops();
}

struct Watcher : winrt::implements<Watcher, IVisualTreeServiceCallback2, winrt::non_agile> {
    winrt::com_ptr<IXamlDiagnostics> tools;
    explicit Watcher(winrt::com_ptr<IXamlDiagnostics> t) : tools(std::move(t)) {}

    HRESULT STDMETHODCALLTYPE OnVisualTreeChange(ParentChildRelation, VisualElement element, VisualMutationType kind) noexcept override try {
        if (kind == Remove) {
            std::lock_guard lock(gate);
            std::erase_if(paints, [&](auto& p) { return p->handle == element.Handle && !p->bare; });
            page->found = (uint32_t)paints.size();
            return S_OK;
        }
        if (element.Type && wcscmp(element.Type, FRAME) == 0) {
            wf::IInspectable thing;
            winrt::check_hresult(tools->GetIInspectableFromHandle(element.Handle, reinterpret_cast<::IInspectable**>(winrt::put_abi(thing))));
            if (auto frame = thing.try_as<wx::FrameworkElement>()) meet(frame);
            return S_OK;
        }
        // hundreds of these go by: the name decides, and almost none has it
        if (!element.Name || wcsncmp(element.Name, L"Background", 10) != 0) return S_OK;
        if (wcscmp(element.Name, L"BackgroundFill") != 0 && wcscmp(element.Name, L"BackgroundStroke") != 0) return S_OK;
        wf::IInspectable thing;
        winrt::check_hresult(tools->GetIInspectableFromHandle(element.Handle, reinterpret_cast<::IInspectable**>(winrt::put_abi(thing))));
        auto shape = thing.try_as<wx::Shapes::Rectangle>();
        if (!shape) return S_OK;
        auto p = std::make_shared<Paint>();
        p->handle = element.Handle;
        p->shape = shape;
        p->home = shape.Dispatcher();
        {
            std::lock_guard lock(gate);
            for (auto& q : paints)
                if (q->shape.get() == shape) return S_OK;
            paints.push_back(p);
            page->found = (uint32_t)paints.size();
        }
        if (wanted) dress(p, true);
        return S_OK;
    } catch (...) {
        oops();
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE OnElementStateChanged(InstanceHandle, VisualElementState, LPCWSTR) noexcept override { return S_OK; }
};

// Does something on the thread of a bar, and waits a little for it.
template <class F> static void there(winrt::Windows::UI::Core::CoreDispatcher const& home, F what) try {
    auto done = std::make_shared<winrt::handle>(CreateEventW(nullptr, true, false, nullptr));
    home.RunAsync(winrt::Windows::UI::Core::CoreDispatcherPriority::High, [what, done] {
        what();
        SetEvent(done->get());
    });
    WaitForSingleObject(done->get(), 1000);
} catch (...) {
    oops();
}
// Every known rectangle and every corner, each on its own thread.
static void all(bool bare) {
    std::vector<std::shared_ptr<Paint>> list;
    {
        std::lock_guard lock(gate);
        list = paints;
    }
    for (auto& p : list) there(p->home, [p, bare] { dress(p, bare); });
    std::vector<std::shared_ptr<Tray>> corners;
    {
        std::lock_guard lock(gate);
        corners = trays;
    }
    for (auto& c : corners) there(c->home, [c] { arrange(c); });
}

// A bar that was cut down to its tray gets its whole shape back. Only when the program died: alive, it does this itself.
// The note says what the bar had before; the same names are in crates/shell/src/cut.rs.
static void whole() {
    EnumWindows([](HWND h, LPARAM) -> BOOL {
        DWORD pid = 0;
        wchar_t name[32] = {};
        GetWindowThreadProcessId(h, &pid);
        if (pid != GetCurrentProcessId() || !GetClassNameW(h, name, 32)) return TRUE;
        if (wcscmp(name, L"Shell_TrayWnd") != 0 && wcscmp(name, L"Shell_SecondaryTrayWnd") != 0) return TRUE;
        auto note = (INT_PTR)GetPropW(h, L"Soleira.Region");
        if (!note) return TRUE;
        RECT r{};
        GetWindowRect(h, &r);
        HRGN all = note == 2 ? CreateRectRgn(0, 0, r.right - r.left, r.bottom - r.top) : nullptr;
        if (!SetWindowRgn(h, all, true) && all) DeleteObject(all);
        RemovePropW(h, L"Soleira.Region");
        return TRUE;
    }, 0);
}

// The page of the program that is there now. The one of the program before stays mapped: another thread may still be
// writing on it, and it is only one page.
static Page* open() {
    winrt::handle map{OpenFileMappingW(FILE_MAP_READ | FILE_MAP_WRITE, false, PAGE)};
    auto view = map ? (Page*)MapViewOfFile(map.get(), FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, sizeof(Page)) : nullptr;
    return view && view->magic == MAGIC ? view : nullptr;
}

// One program, from when it asks until it ends.
static void serve(winrt::com_ptr<IXamlDiagnostics> const& tools) noexcept try {
    winrt::handle turn{OpenEventW(SYNCHRONIZE, false, TURN)}, done{OpenEventW(EVENT_MODIFY_STATE, false, DONE)};
    winrt::handle owner{OpenProcess(SYNCHRONIZE, false, page->owner)};
    if (!turn || !done || !owner) return;
    auto tree = tools.as<IVisualTreeService>();
    auto watcher = winrt::make_self<Watcher>(tools);
    // The tree is only followed while looking for the rectangles: while somebody follows it, Windows keeps track of
    // every element that the taskbar ever creates.
    auto look = [&] {
        {
            std::lock_guard lock(gate);
            std::erase_if(paints, [](auto& p) { return !p->bare; });
            std::erase_if(trays, [](auto& c) { return !c->held; });
        }
        if (FAILED(tree->AdviseVisualTreeChange(watcher.get()))) return oops();
        tree->UnadviseVisualTreeChange(watcher.get());
    };
    page->alive = VERSION;
    HANDLE both[] = {turn.get(), owner.get()};
    for (;;) {
        uint32_t now = page->turn, wish = page->wish;
        wanted = wish & BARE;
        if (wish & SCAN) look();
        all(wanted);
        page->answered = now;
        SetEvent(done.get());
        if (WaitForMultipleObjects(2, both, false, INFINITE) != WAIT_OBJECT_0) break;
    }
    wanted = false;
    all(false);
    whole();
    page->alive = 0;
    SetEvent(done.get());
} catch (...) {
    oops();
}

static std::atomic<bool> taken{false};

// The piece enters an Explorer once and stays, asleep between one program and the next. Entering again is what must not
// happen: with a window of its own left broken (the program of a window that was in the hand of the mouse ended), the
// Explorer falls when somebody enters a second time, and only then.
static void live(winrt::com_ptr<IXamlDiagnostics> tools) noexcept try {
    if (taken.exchange(true)) return;
    winrt::init_apartment(winrt::apartment_type::multi_threaded);
    wchar_t name[64];
    swprintf_s(name, KNOCK, VERSION, GetCurrentProcessId());
    winrt::handle knock{CreateEventW(nullptr, false, false, name)};
    do {
        if (auto mine = open()) {
            page = mine;
            serve(tools);
        }
    } while (knock && WaitForSingleObject(knock.get(), INFINITE) == WAIT_OBJECT_0);
    taken = false;
} catch (...) {
    taken = false;
    oops();
}

struct Tap : winrt::implements<Tap, IObjectWithSite, winrt::non_agile> {
    winrt::com_ptr<IUnknown> site;
    HRESULT STDMETHODCALLTYPE SetSite(IUnknown* s) noexcept override try {
        site.copy_from(s);
        if (!s) return S_OK;
        auto tools = site.as<IXamlDiagnostics>();
        std::thread(live, tools).detach();
        return S_OK;
    } catch (...) {
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetSite(REFIID id, void** out) noexcept override {
        *out = nullptr;
        return site ? site->QueryInterface(id, out) : E_FAIL;
    }
};
struct Factory : winrt::implements<Factory, IClassFactory> {
    HRESULT STDMETHODCALLTYPE CreateInstance(IUnknown* outer, REFIID id, void** out) noexcept override try {
        *out = nullptr;
        if (outer) return CLASS_E_NOAGGREGATION;
        return winrt::make<Tap>().as(id, out);
    } catch (...) {
        return winrt::to_hresult();
    }
    HRESULT STDMETHODCALLTYPE LockServer(BOOL) noexcept override { return S_OK; }
};

_Use_decl_annotations_ STDAPI DllGetClassObject(REFCLSID id, REFIID want, void** out) try {
    *out = nullptr;
    if (id != ME) return CLASS_E_CLASSNOTAVAILABLE;
    return winrt::make<Factory>().as(want, out);
} catch (...) {
    return winrt::to_hresult();
}
// Threads of the Explorer may still be inside: it stays loaded, asleep, until the Explorer ends.
_Use_decl_annotations_ STDAPI DllCanUnloadNow() { return S_FALSE; }

BOOL WINAPI DllMain(HINSTANCE me, DWORD why, void*) {
    if (why == DLL_PROCESS_ATTACH) DisableThreadLibraryCalls(me);
    return TRUE;
}
