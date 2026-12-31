// What the program and the piece inside the Explorer tell each other: one small page of shared memory and one event.
// The same layout is in crates/shell/src/tap.rs.
#pragma once
#include <cstdint>

namespace soleira {
constexpr uint32_t MAGIC = 0x4C4F5331; // "1SOL"
constexpr wchar_t PAGE[] = L"Local\\Soleira.Tap.Page";
constexpr wchar_t TURN[] = L"Local\\Soleira.Tap.Turn";
constexpr wchar_t DONE[] = L"Local\\Soleira.Tap.Done";
// the version of the piece and the process it lives in; it is there while the piece can take another program
constexpr wchar_t KNOCK[] = L"Local\\Soleira.Tap.Knock.%u.%lu";

enum Wish : uint32_t { BARE = 1, SCAN = 2 };
// what there is in the corner of the clock
enum Part : uint32_t { CLOCK = 1, DAY = 2, NETWORK = 4, SOUND = 8, BATTERY = 16, KEYBOARD = 32, ARROW = 64, ICONS = 128, NOTICES = 256, BELL = 512, DESKTOP = 1024 };

// The corner of one bar. Lengths are in units: 1 at 100% scale.
struct Corner {
    // written by the program
    uint32_t wide, tall; // the size of the bar in pixels, that says which one it is
    float scale;         // 0 is an entry that nobody filled
    float along;         // how far from the end of the bar
    float across;        // and from the middle of it, down or right
    float room;          // from the end of the bar until what it must not reach; 0 is no limit
    float space;         // more room between the parts, before the scale; less when it is negative
    // written by the piece
    volatile float placed; // the distance it has, after the limit
    volatile float length; // what is left of it, before the scale; -1 while it is not known
};
constexpr uint32_t BARS = 8;

struct Page {
    // written by the program
    uint32_t magic;
    uint32_t owner; // its process: when it ends, in any way, everything goes back
    volatile uint32_t wish;
    volatile uint32_t turn;
    // written by the piece
    volatile uint32_t alive;    // its version
    volatile uint32_t answered; // the last turn it finished
    volatile uint32_t found;    // backgrounds it knows
    volatile uint32_t bare;     // backgrounds that are hidden now
    volatile uint32_t failed;   // errors it swallowed
    // written by the program
    volatile uint32_t hidden; // parts of the corner that nobody wants to see, in every bar
    Corner corner[BARS];
};
} // namespace soleira
