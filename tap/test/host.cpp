// A stand-in for the taskbar: a window off the screen with XAML of its own and rectangles with the names the piece looks
// for. It answers on its output what the rectangles look like, so that the piece is proven before it meets the Explorer.
#include <windows.h>
#undef GetCurrentTime
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.UI.Xaml.Controls.h>
#include <winrt/Windows.UI.Xaml.Hosting.h>
#include <winrt/Windows.UI.Xaml.Markup.h>
#include <winrt/Windows.UI.Xaml.Shapes.h>
#include <windows.ui.xaml.hosting.desktopwindowxamlsource.h>
#include <cstdio>
using namespace winrt::Windows::UI::Xaml;

static const wchar_t* SHEET = LR"(<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
<ContentControl x:Name="Bar" HorizontalContentAlignment="Stretch"><Grid>
  <Rectangle x:Name="BackgroundFill" Fill="Red" Opacity="0.75"/>
  <Rectangle x:Name="BackgroundStroke" Fill="Blue" Height="1"/>
  <TextBlock x:Name="Clock" Text="12:00"/>
</Grid></ContentControl>
<Grid><Rectangle x:Name="BackgroundFill" Fill="Green"/></Grid>
</Grid>)";

int main() {
    winrt::init_apartment(winrt::apartment_type::single_threaded);
    auto manager = Hosting::WindowsXamlManager::InitializeForCurrentThread();
    HWND h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, L"STATIC", L"SoleiraStandIn", WS_POPUP, -32000, -32000, 600, 48, nullptr, nullptr, nullptr, nullptr);
    Hosting::DesktopWindowXamlSource source;
    auto native = source.as<IDesktopWindowXamlSourceNative>();
    winrt::check_hresult(native->AttachToWindow(h));
    HWND island;
    native->get_WindowHandle(&island);
    SetWindowPos(island, nullptr, 0, 0, 600, 48, SWP_SHOWWINDOW | SWP_NOACTIVATE);
    auto root = Markup::XamlReader::Load(SHEET).as<Controls::Grid>();
    source.Content(root);
    ShowWindow(h, SW_SHOWNOACTIVATE);
    auto bar = root.Children().GetAt(0).as<Controls::ContentControl>().Content().as<Controls::Grid>();
    auto other = root.Children().GetAt(1).as<Controls::Grid>();
    SetTimer(h, 1, 100, nullptr);
    char before[200] = "";
    MSG m;
    while (GetMessageW(&m, nullptr, 0, 0) > 0) {
        TranslateMessage(&m);
        DispatchMessageW(&m);
        if (m.message == WM_TIMER) {
            auto look = [](UIElement const& e) {
                auto local = e.ReadLocalValue(UIElement::OpacityProperty());
                return std::pair{e.Opacity(), local == DependencyProperty::UnsetValue()};
            };
            auto a = look(bar.Children().GetAt(0)), b = look(bar.Children().GetAt(1)), c = look(other.Children().GetAt(0));
            char now[200];
            sprintf_s(now, "fill %.2f%s stroke %.2f%s other %.2f%s", a.first, a.second ? " unset" : "", b.first, b.second ? " unset" : "", c.first, c.second ? " unset" : "");
            if (!strcmp(now, before)) { static int n = 0; if (++n % 5 == 0) { printf("(same at %llu)\n", GetTickCount64() % 100000); fflush(stdout); } } else {
                strcpy_s(before, now);
                puts(now);
                fflush(stdout);
            }
        }
    }
}
