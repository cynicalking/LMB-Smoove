// What larp.exe gives another module of its process to show the settings with.
// The other side is crates/larp-hle/src/settings/panel.rs, whose tests read this file.
#pragma once

#include <cstddef>
#include <cstdint>

enum : uint32_t { LARP_PANEL_VERSION = 1 };

// LarpRow::flags
enum : uint32_t {
  LARP_ROW_ADVANCED = 1,
  LARP_ROW_RAW = 2,         // a field of the engine's settings block
  LARP_ROW_RENODX = 4,      // one of the RenoDX mod's
  LARP_ROW_RAW_SWITCH = 8,  // the switch that lists the raw fields
  LARP_ROW_PRESET = 16,     // the graphics preset, with the saved ones as its last choices
  LARP_ROW_KEEP = 32,       // the display's peak, which "Reset all" leaves alone, as the mod's own does
};

// LarpHeld::flags
enum : uint8_t {
  LARP_HELD_LOCKED = 1,   // fixed for this run
  LARP_HELD_CLAMPED = 2,  // held below the saved choice by a guard of the engine
  LARP_HELD_PENDING = 4,  // saved, and used from the next start on
  LARP_HELD_IDLE = 8,     // without effect as the other settings are
};

// LarpHeld::value of a choice that is none of the options
enum : uint16_t { LARP_CUSTOM = 0xFFFF };

enum : uint8_t { LARP_CONTROL_SWITCH = 0, LARP_CONTROL_CHOICE = 1, LARP_CONTROL_SLIDER = 2 };
enum : uint8_t { LARP_WHEN_NOW = 0, LARP_WHEN_RESET = 1, LARP_WHEN_START = 2 };

// The texts of LarpPanelApi::text
enum : uint32_t { LARP_TEXT_NOTICE = 0, LARP_TEXT_RENODX = 1, LARP_TEXT_SAVED_PRESET = 16 };

struct LarpRow {
  const char* label;
  const char* about;
  const char* section;         // the heading over it, for the RenoDX rows
  const char* const* options;  // an empty one is the game's or the mod's own
  const char* own;             // what an empty option comes to, where that is known
  uint32_t flags;
  uint16_t option_count;
  uint16_t default_value;
  uint8_t control;
  uint8_t tab;
  uint8_t reserved[6];
};
static_assert(sizeof(LarpRow) == 56);

struct LarpHeld {
  uint16_t value;
  uint8_t when;
  uint8_t flags;
  char custom[32];
  char reason[40];
};
static_assert(sizeof(LarpHeld) == 76);

struct LarpPanelApi {
  uint32_t version;
  uint32_t row_count;
  const LarpRow* rows;
  const char* const* tabs;
  uint32_t tab_count;
  uint32_t first_saved_preset;
  uint32_t (*read)(LarpHeld* out, uint32_t count);
  void (*write)(uint32_t row, uint32_t value, uint32_t save);
  void (*opened)(uint32_t open);
  uint32_t (*text)(uint32_t which, char* out, uint32_t size);
};
static_assert(sizeof(LarpPanelApi) == 64);

using LarpPanelFn = const LarpPanelApi* (*)(uint32_t version);
