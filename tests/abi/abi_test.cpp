// SPDX-License-Identifier: LGPL-2.1-or-later
// P0 gate, C++ side: calls the library through the generated header and prints what it answers.
// tests/abi/kotlin prints the same lines through the Kotlin binding; scripts/gate-abi.sh compares them.
#include "icesuite_desktop.h"

#include <cstdio>
#include <memory>
#include <string>

namespace {
struct StringFree { void operator()(char *s) const { isd_string_free(s); } };
using Owned = std::unique_ptr<char, StringFree>;
struct ContextFree { void operator()(isd_context *c) const { isd_context_free(c); } };

const char *kOptions =
    R"({"app_id": "io.github.stealthx3.example", "env": {}, "flatpak_info": "/nonexistent/flatpak-info"})";
}  // namespace

int main() {
    std::printf("version %s\n", isd_version());
    std::printf("abi %u\n", isd_abi_version());
    std::unique_ptr<isd_context, ContextFree> ctx(isd_context_new(kOptions));
    if (!ctx) {
        std::printf("context error %s\n", isd_last_error());
        return 1;
    }
    Owned info(isd_context_info(ctx.get()));
    std::printf("info %s\n", info ? info.get() : "(null)");
    isd_context *bad = isd_context_new("{\"app_idd\": 1}");
    std::printf("bad options %s: %s\n", bad ? "accepted" : "refused", isd_last_error());
    isd_context_free(bad);
    Owned none(isd_context_info(nullptr));
    std::printf("null context %s: %s\n", none ? "accepted" : "refused", isd_last_error());
    return info ? 0 : 1;
}
