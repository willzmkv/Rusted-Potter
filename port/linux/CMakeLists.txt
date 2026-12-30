cmake_minimum_required(VERSION 3.20)
project(hp2_gen C)
set(CMAKE_C_STANDARD 11)
set(REPO "${CMAKE_CURRENT_SOURCE_DIR}/../..")
file(GLOB GEN_SRCS "${REPO}/port/src/recomp/gen/*.c")
add_library(hp2_gen STATIC ${GEN_SRCS} "${CMAKE_CURRENT_SOURCE_DIR}/gen_fallbacks.c")
target_include_directories(hp2_gen PRIVATE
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
target_compile_definitions(hp2_gen PRIVATE RECOMP_GENERATED_CODE)
