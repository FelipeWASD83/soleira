// What the program and the piece inside the Explorer tell each other: one small page of shared memory and one event.
// The same layout is in crates/proof/src/bare.rs.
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
};
} // namespace soleira
