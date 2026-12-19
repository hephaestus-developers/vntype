/**
 * @file test_ic_state.cpp
 * @brief Kiểm thử `VntypeIcState` với `InputContext` giả lập của Fcitx5 (không cần chạy fcitx5).
 */

#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>

#include <unistd.h>

#include <fcitx/event.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputcontextmanager.h>

#include "ic_state.h"

using namespace fcitx;

namespace {

class FakeContext final : public InputContext {
public:
    FakeContext(InputContextManager &manager, CapabilityFlags flags) : InputContext(manager, "test") {
        created();
        setCapabilityFlags(flags);
    }
    ~FakeContext() override { destroy(); }
    const char *frontend() const override { return "test"; }
    void commitStringImpl(const std::string &text) override { screen += text; }
    void deleteSurroundingTextImpl(int, unsigned int) override {}
    void forwardKeyImpl(const ForwardKeyEvent &) override {}
    void updatePreeditImpl() override {}

    std::string screen;
};

void type(VntypeIcState &state, FakeContext &ic, const std::string &keys) {
    for (const char c : keys) {
        KeyEvent event(&ic, Key(static_cast<KeySym>(c)));
        state.keyEvent(event);
        if (!event.filtered()) {
            ic.screen += c;
        }
    }
}

int failures = 0;

void expect(const char *what, const std::string &got, const std::string &want) {
    if (got != want) {
        std::cerr << what << ": \"" << got << "\", cần \"" << want << "\"\n";
        ++failures;
    }
}

} // namespace

int main() {
    const auto dir = std::filesystem::temp_directory_path() / ("vntype_ic_state_" + std::to_string(getpid()));
    std::filesystem::create_directories(dir);
    std::ofstream(dir / "config.json") << R"({"switch_key":"alt_z"})";
    std::ofstream(dir / "macros.txt") << "ko=không\n";
    setenv("VNTYPE_CONFIG", (dir / "config.json").c_str(), 1);
    unsetenv("VNTYPE_MACROS");

    {
        EventLoop loop;
        InputContextManager manager;
        const CapabilityFlags text{CapabilityFlag::Preedit};

        // Ô mật khẩu không bao giờ được gõ tiếng Việt, kể cả khi quay lại nhiều lần
        FakeContext password(manager, CapabilityFlags{CapabilityFlag::Preedit, CapabilityFlag::Password});
        VntypeIcState passwordState(loop, &password, "");
        for (int i = 0; i < 3; ++i) {
            password.screen.clear();
            passwordState.activate();
            type(passwordState, password, "vieejt ");
            expect("mật khẩu", password.screen, "vieejt ");
            FocusOutEvent out(&password);
            passwordState.deactivate(out);
        }

        FakeContext first(manager, text);
        FakeContext second(manager, text);
        VntypeIcState firstState(loop, &first, "");
        VntypeIcState secondState(loop, &second, "");
        firstState.activate();
        type(firstState, first, "ko vieejt ");
        expect("gõ tắt từ macros.txt", first.screen, "không việt ");

        // Tắt tiếng Việt ở một ô thì ô khác cũng tắt
        KeyEvent toggle(&first, Key(FcitxKey_z, KeyStates(KeyState::Alt)));
        firstState.keyEvent(toggle);
        secondState.activate();
        type(secondState, second, "vieejt ");
        expect("trạng thái dùng chung", second.screen, "vieejt ");

        // Không có phím bật lại thì không được kẹt ở trạng thái tắt
        std::ofstream(dir / "config.json") << R"({"default_vietnamese":false})";
        FakeContext third(manager, text);
        VntypeIcState thirdState(loop, &third, "");
        thirdState.activate();
        type(thirdState, third, "vieejt ");
        expect("không kẹt ở chế độ tắt", third.screen, "việt ");
    }

    std::filesystem::remove_all(dir);
    return failures == 0 ? 0 : 1;
}
