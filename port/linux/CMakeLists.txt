cmake_minimum_required(VERSION 3.20)
project(hp2_gen C)
set(CMAKE_C_STANDARD 11)
set(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../..")
file(GLOB GEN_SRCS "${REPO}/port/src/recomp/gen/*.c")
# The port's hand-written overrides that need no D3D12 renderer or DirectSound HLE; host.c answers for the rest.
set(HLE_SRCS)
foreach(h crc gringotts fade switch rain shots skip debug hud mousecam)
    list(APPEND HLE_SRCS "${REPO}/port/src/hle_${h}.c")
endforeach()
add_library(hp2_gen STATIC ${GEN_SRCS} ${HLE_SRCS} gen_fallbacks.c host.c frontend.c spells.c hud.c)
target_include_directories(hp2_gen PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/compat"
    "${REPO}/src/platform"
    "${REPO}/port/src"
    "${REPO}/port/src/recomp"
    "${REPO}/port/src/recomp/gen"
    "${REPO}/include"
    "${REPO}/src"
)
# -O2 mandatory: avoids GCC 16 TLS hoisting bug documented in port/DEVELOPING.md
target_compile_options(hp2_gen PRIVATE
    -O2 -fno-strict-aliasing
    -Wno-unused-label -Wno-unused-variable -Wno-unused-but-set-variable
    -Wno-parentheses -Wno-sign-compare -Wno-dangling-else -Wno-implicit-fallthrough
)
target_compile_definitions(hp2_gen PRIVATE RECOMP_GENERATED_CODE __stdcall=)
