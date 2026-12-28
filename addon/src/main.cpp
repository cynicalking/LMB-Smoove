// The settings of LARP More Better and of the RenoDX mod for Grand Theft Auto VI, in two tabs of
// ReShade's window. The rows, their texts and what they hold come from larp.exe (larp_panel.h), which also
// makes and saves the changes, as its F10 menu does.

#define ImTextureID ImU64
#include <imgui.h>
#include <reshade.hpp>

#include <Windows.h>

#include <algorithm>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

#include "larp_panel.h"

extern "C" __declspec(dllexport) const char* NAME = "LARP More Better";
extern "C" __declspec(dllexport) const char* DESCRIPTION =
    "The game's settings and the RenoDX HDR mod's, in tabs of this window.";

namespace {

const LarpPanelApi* api = nullptr;
std::vector<LarpHeld> held;
uint32_t revision = 0;

// What was asked for and has not come back yet.
struct Edit {
  int value = -1;
  uint32_t at_revision = 0;
  double until = 0.0;
};
std::vector<Edit> edits;

const ImVec4 AMBER = {1.00f, 0.75f, 0.30f, 1.00f};
const ImVec4 RED = {1.00f, 0.45f, 0.40f, 1.00f};

const LarpPanelApi* Connect() {
  if (api == nullptr) {
    const auto ask = reinterpret_cast<LarpPanelFn>(GetProcAddress(GetModuleHandleW(nullptr), "larp_panel"));
    if (ask != nullptr) api = ask(LARP_PANEL_VERSION);
    if (api != nullptr) {
      held.resize(api->row_count);
      edits.resize(api->row_count);
    }
  }
  return api;
}

// Takes what the settings hold; false while there is nothing to show, which it then says.
bool Refresh() {
  if (Connect() == nullptr) {
    ImGui::TextWrapped("This game's program does not offer its settings to add-ons. It needs the LARP More Better build this add-on came with.");
    return false;
  }
  revision = api->read(held.data(), static_cast<uint32_t>(held.size()));
  if (revision == 0) ImGui::TextUnformatted("Waiting for the game...");
  return revision != 0;
}

std::string Text(uint32_t which) {
  char text[256] = "";
  api->text(which, text, sizeof(text));
  return text;
}

int Shown(uint32_t i) {
  Edit& edit = edits[i];
  if (edit.value >= 0 && (edit.at_revision != revision || ImGui::GetTime() > edit.until)) edit.value = -1;
  return edit.value >= 0 ? edit.value : held[i].value == LARP_CUSTOM ? -1 : held[i].value;
}

void Change(uint32_t i, int value, bool save) {
  edits[i] = {value, revision, ImGui::GetTime() + 1.0};
  api->write(i, static_cast<uint32_t>(value), save ? 1u : 0u);
}

bool HasOwn(const LarpRow& row) {
  return row.option_count > 1 && row.options[0][0] == '\0';
}

// An option as the menu words it.
std::string OptionText(const LarpRow& row, int value) {
  if (value < 0 || value >= row.option_count) return "Custom";
  if ((row.flags & LARP_ROW_PRESET) != 0 && static_cast<uint32_t>(value) >= api->first_saved_preset) {
    const std::string name = Text(LARP_TEXT_SAVED_PRESET + value - api->first_saved_preset);
    return name.empty() ? row.options[value] : name;
  }
  if (row.options[value][0] != '\0') return row.options[value];
  return row.own[0] != '\0' ? "Default (" + std::string(row.own) + ")" : "Default";
}

// The option that stands where the mod's own value does, so that the slider starts from there.
int OwnPosition(const LarpRow& row) {
  const double own = std::strtod(row.own, nullptr);
  int best = 1;
  for (int k = 1; k < row.option_count; ++k) {
    if (std::abs(std::strtod(row.options[k], nullptr) - own) < std::abs(std::strtod(row.options[best], nullptr) - own)) best = k;
  }
  return best;
}

std::string Escaped(const std::string& text) {
  std::string out;
  for (const char c : text) out.append(c == '%' ? 2 : 1, c);
  return out;
}

void DrawSlider(uint32_t i, const LarpRow& row, int value) {
  // A slider whose first option is the mod's own value runs over the others and shows that one in place.
  const bool in_place = HasOwn(row) && row.own[0] >= '0' && row.own[0] <= '9';
  const int first = in_place ? 1 : 0;
  int at = in_place && value == 0 ? OwnPosition(row) : std::max(value, first);
  const std::string text = value < 0 ? held[i].custom : in_place && value == 0 ? std::string(row.own) + " (default)" : OptionText(row, value);
  const bool live = held[i].when == LARP_WHEN_NOW;
  if (ImGui::SliderInt("##value", &at, first, row.option_count - 1, Escaped(text).c_str(), ImGuiSliderFlags_NoInput | ImGuiSliderFlags_AlwaysClamp)) {
    if (live) {
      Change(i, at, false);
    } else {
      edits[i] = {at, revision, ImGui::GetTime() + 3600.0};
    }
  }
  if (!live && ImGui::IsItemActive() && edits[i].value >= 0) edits[i].at_revision = revision;
  if (ImGui::IsItemDeactivatedAfterEdit()) Change(i, edits[i].value >= 0 ? edits[i].value : at, true);
}

void DrawChoice(uint32_t i, const LarpRow& row, int value) {
  const std::string preview = value < 0 ? held[i].custom : OptionText(row, value);
  if (!ImGui::BeginCombo("##value", preview.c_str())) return;
  for (int k = 0; k < row.option_count; ++k) {
    if ((row.flags & LARP_ROW_PRESET) != 0 && static_cast<uint32_t>(k) >= api->first_saved_preset
        && Text(LARP_TEXT_SAVED_PRESET + k - api->first_saved_preset).empty()) {
      continue;
    }
    ImGui::PushID(k);
    if (ImGui::Selectable(OptionText(row, k).c_str(), k == value) && k != value) Change(i, k, true);
    if (k == value) ImGui::SetItemDefaultFocus();
    ImGui::PopID();
  }
  ImGui::EndCombo();
}

void DrawAbout(const LarpRow& row, const LarpHeld& now) {
  if (!ImGui::BeginItemTooltip()) return;
  ImGui::PushTextWrapPos(ImGui::GetFontSize() * 32.0f);
  ImGui::TextUnformatted(row.label);
  ImGui::Separator();
  ImGui::TextUnformatted(row.about);
  ImGui::Spacing();
  ImGui::TextUnformatted(now.when == LARP_WHEN_NOW     ? "Takes effect at once."
                         : now.when == LARP_WHEN_RESET ? "Takes effect at once, with a short reset of the picture."
                                                       : "Takes effect after a restart.");
  if ((now.flags & LARP_HELD_CLAMPED) != 0) ImGui::TextUnformatted("The engine holds it below the choice for now, to keep the game stable.");
  if (now.reason[0] != '\0') ImGui::TextUnformatted(now.reason);
  ImGui::PopTextWrapPos();
  ImGui::EndTooltip();
}

// In the RenoDX tab "HDR" goes without saying.
const char* Label(const LarpRow& row) {
  return (row.flags & LARP_ROW_RENODX) != 0 && std::strncmp(row.label, "HDR ", 4) == 0 ? row.label + 4 : row.label;
}

void DrawRow(uint32_t i) {
  const LarpRow& row = api->rows[i];
  const LarpHeld& now = held[i];
  const bool fixed = (now.flags & (LARP_HELD_LOCKED | LARP_HELD_IDLE)) != 0;
  const int value = Shown(i);
  ImGui::PushID(static_cast<int>(i));
  ImGui::TableNextRow();

  ImGui::TableNextColumn();
  ImGui::AlignTextToFramePadding();
  if (fixed) {
    ImGui::TextDisabled("%s", Label(row));
  } else {
    ImGui::TextUnformatted(Label(row));
  }
  DrawAbout(row, now);

  ImGui::TableNextColumn();
  ImGui::BeginDisabled(fixed);
  ImGui::SetNextItemWidth(-FLT_MIN);
  if (row.control == LARP_CONTROL_SWITCH && row.option_count == 2 && value >= 0) {
    bool on = value == 1;
    if (ImGui::Checkbox("##value", &on)) Change(i, on ? 1 : 0, true);
  } else if (row.control == LARP_CONTROL_SLIDER) {
    DrawSlider(i, row, value);
  } else {
    DrawChoice(i, row, value);
  }
  ImGui::EndDisabled();
  if (fixed && now.reason[0] != '\0') ImGui::SetItemTooltip("%s", now.reason);

  ImGui::TableNextColumn();
  if (!fixed && value != row.default_value) {
    if (ImGui::SmallButton("Reset")) Change(i, row.default_value, true);
    ImGui::SetItemTooltip("Back to %s", OptionText(row, row.default_value).c_str());
    ImGui::SameLine();
  }
  if ((now.flags & LARP_HELD_PENDING) != 0) {
    ImGui::TextColored(AMBER, "restart");
    ImGui::SetItemTooltip("Saved. Used from the next start on.");
  } else if (now.when == LARP_WHEN_START) {
    ImGui::TextDisabled("restart");
    ImGui::SetItemTooltip("A change here is used from the next start on.");
  }
  ImGui::PopID();
}

// The rows `wanted` picks, under their headings; the rows of a heading need not follow each other.
template <typename F>
void DrawRows(const char* id, F&& wanted) {
  std::vector<const char*> sections;
  for (uint32_t i = 0; i < api->row_count; ++i) {
    const char* section = api->rows[i].section;
    const auto same = [&](const char* s) { return std::strcmp(s, section) == 0; };
    if (wanted(api->rows[i]) && std::none_of(sections.begin(), sections.end(), same)) sections.push_back(section);
  }
  if (sections.empty()) ImGui::TextDisabled("Nothing here.");
  for (const char* section : sections) {
    if (section[0] != '\0') ImGui::SeparatorText(section);
    if (!ImGui::BeginTable(id, 3, ImGuiTableFlags_SizingStretchProp)) continue;
    const ImGuiStyle& style = ImGui::GetStyle();
    const float state = ImGui::CalcTextSize("Reset").x + 2.0f * style.FramePadding.x + style.ItemSpacing.x + ImGui::CalcTextSize("restart").x;
    ImGui::TableSetupColumn("name", ImGuiTableColumnFlags_WidthStretch, 0.5f);
    ImGui::TableSetupColumn("value", ImGuiTableColumnFlags_WidthStretch, 0.5f);
    ImGui::TableSetupColumn("state", ImGuiTableColumnFlags_WidthFixed, state);
    for (uint32_t i = 0; i < api->row_count; ++i) {
      if (std::strcmp(api->rows[i].section, section) == 0 && wanted(api->rows[i])) DrawRow(i);
    }
    ImGui::EndTable();
  }
}

bool Contains(const char* text, const char* wanted) {
  const size_t n = std::strlen(wanted);
  for (; *text != '\0'; ++text) {
    if (_strnicmp(text, wanted, n) == 0) return true;
  }
  return n == 0;
}

// The line under the rows: what went wrong last, or what waits for a restart. It always has its place, so
// that the rows stay where they are when it comes up.
void DrawFooter(bool renodx) {
  ImGui::Separator();
  const std::string notice = Text(LARP_TEXT_NOTICE);
  if (!notice.empty()) {
    ImGui::TextColored(RED, "%s", notice.c_str());
    return;
  }
  std::string waiting;
  for (uint32_t i = 0; i < api->row_count; ++i) {
    if ((held[i].flags & LARP_HELD_PENDING) == 0 || ((api->rows[i].flags & LARP_ROW_RENODX) != 0) != renodx) continue;
    if (!waiting.empty()) waiting += ", ";
    waiting += Label(api->rows[i]);
  }
  if (waiting.empty()) {
    ImGui::TextDisabled("Changes are saved as you make them.");
  } else {
    ImGui::TextColored(AMBER, "Restart the game for: %s", waiting.c_str());
    ImGui::SetItemTooltip("%s", waiting.c_str());
  }
}

// The rows' part of the window, all but the footer.
bool BeginBody(const char* id) {
  return ImGui::BeginChild(id, ImVec2(0.0f, -ImGui::GetFrameHeightWithSpacing()));
}

void DrawGameSettings(reshade::api::effect_runtime*) {
  if (!Refresh()) return;
  static char search[64] = "";
  static bool advanced = false;
  ImGui::SetNextItemWidth(ImGui::GetFontSize() * 16.0f);
  ImGui::InputTextWithHint("##search", "Search", search, sizeof(search));
  ImGui::SameLine();
  ImGui::Checkbox("Advanced", &advanced);
  ImGui::SetItemTooltip("Lists the rarely needed settings as well.");

  // LMB Smoove always lists the raw engine rows and has no switch for them.
  bool raw = std::none_of(api->rows, api->rows + api->row_count, [](const LarpRow& row) { return (row.flags & LARP_ROW_RAW_SWITCH) != 0; });
  for (uint32_t i = 0; i < api->row_count; ++i) {
    if ((api->rows[i].flags & LARP_ROW_RAW_SWITCH) != 0) raw = Shown(i) == 1;
  }
  if (search[0] != '\0') {
    if (BeginBody("found")) {
      DrawRows("found", [&](const LarpRow& row) {
        return (row.flags & LARP_ROW_RENODX) == 0 && (raw || (row.flags & LARP_ROW_RAW) == 0) && (Contains(row.label, search) || Contains(row.about, search));
      });
    }
    ImGui::EndChild();
    DrawFooter(false);
    return;
  }
  if (!ImGui::BeginTabBar("tabs", ImGuiTabBarFlags_FittingPolicyScroll)) return;
  for (uint32_t t = 0; t <= api->tab_count; ++t) {
    const bool raw_tab = t == api->tab_count;
    const auto listed = [&](const LarpRow& row) {
      if ((row.flags & LARP_ROW_RENODX) != 0) return false;
      if (raw_tab || (row.flags & LARP_ROW_RAW) != 0) return raw_tab && raw && (row.flags & LARP_ROW_RAW) != 0;
      return row.tab == t && (advanced || (row.flags & LARP_ROW_ADVANCED) == 0);
    };
    if (std::none_of(api->rows, api->rows + api->row_count, listed)) continue;
    if (!ImGui::BeginTabItem(raw_tab ? "Raw engine" : api->tabs[t])) continue;
    if (BeginBody("rows")) {
      if (raw_tab) ImGui::TextWrapped("Every field of the game's own settings block. Unsupported values can break the picture.");
      DrawRows("rows", listed);
      const bool has_renodx = !raw_tab && std::any_of(api->rows, api->rows + api->row_count, [&](const LarpRow& row) { return row.tab == t && (row.flags & LARP_ROW_RENODX) != 0; });
      if (has_renodx) {
        ImGui::Spacing();
        ImGui::TextDisabled("HDR tone mapping is in the RenoDX tab.");
      }
    }
    ImGui::EndChild();
    DrawFooter(false);
    ImGui::EndTabItem();
  }
  ImGui::EndTabBar();
}

void DrawRenoDx(reshade::api::effect_runtime*) {
  if (!Refresh()) return;
  ImGui::TextWrapped("%s", Text(LARP_TEXT_RENODX).c_str());
  if (ImGui::Button("Reset all")) {
    for (uint32_t i = 0; i < api->row_count; ++i) {
      const LarpRow& row = api->rows[i];
      const bool left = (row.flags & LARP_ROW_KEEP) != 0 || (held[i].flags & LARP_HELD_LOCKED) != 0;
      if ((row.flags & LARP_ROW_RENODX) != 0 && !left && Shown(i) != row.default_value) Change(i, row.default_value, true);
    }
  }
  ImGui::SetItemTooltip("Puts every setting of the mod back to its default, except the peak brightness.");
  if (BeginBody("rows")) {
    DrawRows("rows", [](const LarpRow& row) { return (row.flags & LARP_ROW_RENODX) != 0; });
    ImGui::Spacing();
    ImGui::TextDisabled("RenoDX for Grand Theft Auto VI by Musa Haji. RenoDX by ShortFuse.");
  }
  ImGui::EndChild();
  DrawFooter(true);
}

// While ReShade's window is open the game lets the mouse go and gets no input.
bool OnOpen(reshade::api::effect_runtime*, bool open, reshade::api::input_source) {
  if (Connect() != nullptr) api->opened(open ? 1 : 0);
  return false;
}

void OnDestroy(reshade::api::effect_runtime*) {
  if (api != nullptr) api->opened(0);
}

}  // namespace

BOOL APIENTRY DllMain(HMODULE module, DWORD reason, LPVOID) {
  switch (reason) {
    case DLL_PROCESS_ATTACH:
      if (!reshade::register_addon(module)) return FALSE;
      reshade::register_overlay("Game Settings", DrawGameSettings);
      reshade::register_overlay("RenoDX", DrawRenoDx);
      reshade::register_event<reshade::addon_event::reshade_open_overlay>(OnOpen);
      reshade::register_event<reshade::addon_event::destroy_effect_runtime>(OnDestroy);
      break;
    case DLL_PROCESS_DETACH:
      reshade::unregister_addon(module);
      break;
  }
  return TRUE;
}
