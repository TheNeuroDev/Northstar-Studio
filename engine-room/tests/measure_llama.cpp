// What llama.cpp itself says that a model needs, in KiB, without loading it and without a graphics card. For the table in
// src/models/fit_test.rs: run it again when Northstar takes a newer llama.cpp. (Not part of Northstar.)
//
//   mkdir models && NORTHSTAR_MADE_UP=$PWD/models cargo test --bin northstar writes_the -- --ignored
//   cmake -S llama.cpp -B build -DGGML_RPC=ON && cmake --build build --target llama-common ggml-rpc-server
//   c++ -std=c++17 -Illama.cpp/{include,ggml/include,common,src} measure_llama.cpp -Lbuild/bin -lllama-common -lllama -lggml -lggml-base -Wl,-rpath,build/bin -o measure
//   build/bin/ggml-rpc-server -p 50052 &      (stands in for the card: llama.cpp puts there what it would put on one)
//   ./measure --rpc 127.0.0.1:50052 -m models/llama-8b.gguf -ngl 99 --n-cpu-moe 0 -c 32768 -ctk q8_0 -ctv q8_0 -fa on --parallel 1
#include "arg.h"
#include "common.h"
#include "llama-cpp.h"
#include "llama-ext.h"
#include <cstdio>

int main(int argc, char ** argv) {
    common_params p;
    common_init();
    if (!common_params_parse(argc, argv, p, LLAMA_EXAMPLE_SERVER)) { return 1; }
    llama_backend_init();
    p.n_outputs_max = p.n_parallel; // as llama-server does
    auto mp = common_model_params_to_llama(p);
    auto cp = common_context_params_to_llama(p);
    mp.no_alloc = true;
    mp.load_mode = LLAMA_LOAD_MODE_NONE;
    llama_model * m = llama_model_load_from_file(p.model.path.c_str(), mp);
    if (!m) { return 2; }
    llama_context * c = llama_init_from_model(m, cp);
    if (!c) { return 3; }
    size_t card[3] = {}, ram[3] = {};
    for (const auto & [t, b] : llama_get_memory_breakdown(c)) {
        // Tensors that the processor rearranges for itself lie in a buffer that isn't called "host", and still in RAM.
        auto d = ggml_backend_buft_get_device(t);
        size_t * to = ggml_backend_buft_is_host(t) || (d && ggml_backend_dev_type(d) == GGML_BACKEND_DEVICE_TYPE_CPU) ? ram : card;
        to[0] += b.model; to[1] += b.context; to[2] += b.compute;
    }
    printf("card %zu %zu %zu ram %zu %zu %zu\n", card[0] / 1024, card[1] / 1024, card[2] / 1024, ram[0] / 1024, ram[1] / 1024, ram[2] / 1024);
    return 0;
}
