// widget-sandbox's twidget::BasicIntl on stdin, for rust/crates/intl's tests to compare with the Rust port.
//
// Records (oracle_io.h's framing): 'f' then the request's JSON text (a u32 length and the bytes), a u32 count of
// overrides and per override a key (a string; "opts.<name>" names a member of the request's `opts`) and a double's
// u64 bits set on that key after the parse: how a NaN or an infinity, which JSON cannot carry, reaches format().
// The answer is a u8 (0 the text did not parse, 1 formatted), a u32 length and BasicIntl::format's bytes.
#include "oracle_io.h"

#include "twidget/intl.h"
#include "twidget/json.h"

#include <string>
#include <vector>

using twidget::Json;

int main() {
    twidget::BasicIntl intl;
    return oracle::serve([&](int op, oracle::In& in) {
        if (op != 'f') return false;
        std::optional<Json> req = Json::parse(in.str());
        const uint32_t count = in.u32();
        std::vector<std::pair<std::string, double>> overrides;
        for (uint32_t k = 0; k < count; k++) {
            std::string key = in.str();
            overrides.emplace_back(std::move(key), in.f64());
        }
        if (!req) {
            oracle::answer(0, "");
            return true;
        }
        for (const auto& [key, value] : overrides) {
            if (key.rfind("opts.", 0) == 0) {
                Json opts = (*req)["opts"];
                opts.set(key.substr(5), value);
                req->set("opts", opts);
            } else {
                req->set(key, value);
            }
        }
        oracle::answer(1, intl.format(*req));
        return true;
    });
}
