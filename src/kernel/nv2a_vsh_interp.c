/**
 * NV2A vertex program interpreter. See nv2a_vsh_interp.h for why it exists.
 *
 * Encoding. An instruction is four dwords; dword 0 is unused. Fields, as
 * (dword, lowest bit, width):
 *
 *   ILU op        1 25 3      MAC op        1 21 4
 *   const index   1 13 8      input index   1  9 4   (shared by A, B, C)
 *   A negate      1  8 1      A swizzle     1  0 8   (x y z w, 2 bits each,
 *   A temp        2 28 4      A mux         2 26 2    x highest)
 *   B negate      2 25 1      B swizzle     2 17 8
 *   B temp        2 13 4      B mux         2 11 2
 *   C negate      2 10 1      C swizzle     2  2 8
 *   C temp        2 0 2 (high) : 3 30 2 (low)          C mux 3 28 2
 *   MAC temp mask 3 24 4      temp dest     3 20 4
 *   ILU temp mask 3 16 4      out mask      3 12 4
 *   out to o[]    3 11 1      out address   3  3 8   (0: to c[])
 *   out from ILU  3  2 1      a0.x relative 3  1 1   final 3 0 1
 *
 * Masks are x=8 y=4 z=2 w=1. A source mux of 1 reads a temp, 2 an input,
 * 3 a constant. Temp 12 is oPos. When an instruction carries both a MAC and
 * an ILU op, the ILU's temp write goes to R1 whatever the temp field says,
 * and both units read their sources before either writes.
 *
 * The layout is checked against real programs rather than taken on trust:
 * RECOMP_VSH_DUMP disassembles each program the title uploads, and an Xbox
 * D3D program is recognisable -- DP4s against the matrix constants, ending in
 * the runtime's screen-space epilogue (RCC of R12.w, then a MAD into oPos).
 */
#include "nv2a_vsh_interp.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    uint8_t mux, reg, neg, s0, s1, s2, s3;
} DecSrc;

typedef struct {
    uint8_t mac, ilu, mac_mask, ilu_mask;
    uint8_t tdst, omask, oaddr, out_to_o;
    uint8_t out_ilu, rel, final, cidx, iidx;
    DecSrc  src[3];
} DecIns;

static uint32_t s_program[NV2A_VSH_SLOTS][4];
static DecIns   s_decoded[NV2A_VSH_SLOTS];
static uint8_t  s_decoded_ok[NV2A_VSH_SLOTS];
static uint8_t  s_prog_dirty = 1;
static uint8_t  s_prog_has_final;
static uint8_t  s_prog_kind;
static uint32_t s_prog_end;
static uint16_t s_in_mask = 0xFFFFu;
static uint16_t s_temp_used = 0x0FFFu;
static float    s_const[NV2A_VSH_CONSTANTS][4];
static uint32_t s_load_slot, s_load_word, s_start_slot;
static uint32_t s_const_load, s_const_word;
static uint32_t s_cxt_write;

static uint32_t field(const uint32_t *ins, int dw, int lo, int width)
{
    return (ins[dw] >> lo) & ((1u << width) - 1u);
}

static void decode_slot(uint32_t slot)
{
    const uint32_t *ins = s_program[slot];
    DecIns *d = &s_decoded[slot];
    uint32_t sw0 = field(ins, 1, 0, 8), sw1 = field(ins, 2, 17, 8), sw2 = field(ins, 2, 2, 8);
    d->mac = (uint8_t)field(ins, 1, 21, 4);
    d->ilu = (uint8_t)field(ins, 1, 25, 3);
    d->cidx = (uint8_t)field(ins, 1, 13, 8);
    d->iidx = (uint8_t)field(ins, 1, 9, 4);
    d->mac_mask = (uint8_t)field(ins, 3, 24, 4);
    d->tdst = (uint8_t)field(ins, 3, 20, 4);
    d->ilu_mask = (uint8_t)field(ins, 3, 16, 4);
    d->omask = (uint8_t)field(ins, 3, 12, 4);
    d->out_to_o = (uint8_t)field(ins, 3, 11, 1);
    d->oaddr = (uint8_t)field(ins, 3, 3, 8);
    d->out_ilu = (uint8_t)field(ins, 3, 2, 1);
    d->rel = (uint8_t)field(ins, 3, 1, 1);
    d->final = (uint8_t)field(ins, 3, 0, 1);
    d->src[0].neg = (uint8_t)field(ins, 1, 8, 1);
    d->src[0].mux = (uint8_t)field(ins, 2, 26, 2);
    d->src[0].reg = (uint8_t)field(ins, 2, 28, 4);
    d->src[0].s0 = (sw0 >> 6) & 3; d->src[0].s1 = (sw0 >> 4) & 3;
    d->src[0].s2 = (sw0 >> 2) & 3; d->src[0].s3 = sw0 & 3;
    d->src[1].neg = (uint8_t)field(ins, 2, 25, 1);
    d->src[1].mux = (uint8_t)field(ins, 2, 11, 2);
    d->src[1].reg = (uint8_t)field(ins, 2, 13, 4);
    d->src[1].s0 = (sw1 >> 6) & 3; d->src[1].s1 = (sw1 >> 4) & 3;
    d->src[1].s2 = (sw1 >> 2) & 3; d->src[1].s3 = sw1 & 3;
    d->src[2].neg = (uint8_t)field(ins, 2, 10, 1);
    d->src[2].mux = (uint8_t)field(ins, 3, 28, 2);
    d->src[2].reg = (uint8_t)((field(ins, 2, 0, 2) << 2) | field(ins, 3, 30, 2));
    d->src[2].s0 = (sw2 >> 6) & 3; d->src[2].s1 = (sw2 >> 4) & 3;
    d->src[2].s2 = (sw2 >> 2) & 3; d->src[2].s3 = sw2 & 3;
    s_decoded_ok[slot] = 1;
}

/* ---- uploads ------------------------------------------------------------ */

void nv2a_vsh_set_load_slot(uint32_t slot)
{
    s_load_slot = slot;
    s_load_word = 0;
}

void nv2a_vsh_program_word(uint32_t word)
{
    if (s_load_slot < NV2A_VSH_SLOTS) {
        s_program[s_load_slot][s_load_word] = word;
        s_decoded_ok[s_load_slot] = 0;
        s_prog_dirty = 1;
    }
    if (++s_load_word == 4) {
        s_load_word = 0;
        s_load_slot++;
    }
}

void nv2a_vsh_set_start_slot(uint32_t slot) { if (s_start_slot != slot) { s_start_slot = slot; s_prog_dirty = 1; } }
void nv2a_vsh_set_cxt_write(uint32_t enable) { s_cxt_write = enable; }

void nv2a_vsh_set_constant_load(uint32_t index)
{
    s_const_load = index;
    s_const_word = 0;
}

void nv2a_vsh_constant_word(uint32_t word)
{
    if (s_const_load < NV2A_VSH_CONSTANTS)
        memcpy(&s_const[s_const_load][s_const_word], &word, 4);
    if (++s_const_word == 4) {
        s_const_word = 0;
        s_const_load++;
    }
}

void nv2a_vsh_set_constant(uint32_t index, const float v[4])
{
    if (index < NV2A_VSH_CONSTANTS)
        memcpy(s_const[index], v, sizeof s_const[index]);
}

void nv2a_vsh_set_instruction(uint32_t slot, const uint32_t words[4])
{
    if (slot < NV2A_VSH_SLOTS) {
        memcpy(s_program[slot], words, sizeof s_program[slot]);
        s_decoded_ok[slot] = 0;
        s_prog_dirty = 1;
    }
}

static void analyze_program(void)
{
    uint32_t s;
    uint16_t in_mask = 0, temp_used = 0;
    s_prog_has_final = 0;
    s_prog_end = s_start_slot;
    for (s = s_start_slot; s < NV2A_VSH_SLOTS; s++) {
        const DecIns *d;
        if (!s_decoded_ok[s]) decode_slot(s);
        d = &s_decoded[s];
        if (d->mac) {
            if (d->src[0].mux == 2) in_mask |= (uint16_t)(1u << d->iidx);
            else if (d->src[0].mux == 1 && d->src[0].reg < 12) temp_used |= (uint16_t)(1u << d->src[0].reg);
            if (d->mac != 1 && d->mac != 3 && d->mac != 13) {
                if (d->src[1].mux == 2) in_mask |= (uint16_t)(1u << d->iidx);
                else if (d->src[1].mux == 1 && d->src[1].reg < 12) temp_used |= (uint16_t)(1u << d->src[1].reg);
            }
        }
        if (d->ilu || d->mac == 3 || d->mac == 4) {
            if (d->src[2].mux == 2) in_mask |= (uint16_t)(1u << d->iidx);
            else if (d->src[2].mux == 1 && d->src[2].reg < 12) temp_used |= (uint16_t)(1u << d->src[2].reg);
        }
        if (d->final) {
            s_prog_has_final = 1;
            s_prog_end = s + 1;
            break;
        }
    }
    s_in_mask = in_mask;
    s_temp_used = temp_used;
    s_prog_kind = 0;
    if (s_prog_has_final) {
        static const uint32_t k_pass[4][4] = {
            {0x00000000u,0x0020001Bu,0x0836106Cu,0x2070F800u},
            {0x00000000u,0x0020061Bu,0x0836106Cu,0x2070F818u},
            {0x00000000u,0x0020081Bu,0x0836106Cu,0x2070F848u},
            {0x00000000u,0x0020081Bu,0x0836106Cu,0x2070F851u},
        };
        static const uint32_t k_s3d[12][4] = {
            {0x00000000u,0x00EC001Bu,0x08361800u,0x28B00000u},
            {0x00000000u,0x00EC201Bu,0x08363800u,0x24B00000u},
            {0x00000000u,0x00EC401Bu,0x08365800u,0x22B00000u},
            {0x00000000u,0x00EC601Bu,0x08367800u,0x20A01800u},
            {0x00000000u,0x022D0000u,0x8C00106Eu,0xD830E804u},
            {0x00000000u,0x008D661Bu,0x38377800u,0xDF500000u},
            {0x00000000u,0x06000000u,0x080013FFu,0x10B80000u},
            {0x00000000u,0x006D801Bu,0x5400106Fu,0x30B0F818u},
            {0x00000000u,0x008DA0AAu,0xC401BD57u,0x70B08828u},
            {0x00000000u,0x0047401Au,0xC4355800u,0x20A0E800u},
            {0x00000000u,0x006FA815u,0x48001057u,0x70A0C848u},
            {0x00000000u,0x0087601Au,0xC401686Au,0xF0B0E801u},
        };
        static const uint32_t k_s3d_t1[15][4] = {
            {0x00000000u,0x00EC001Bu,0x08361800u,0x28B00000u},
            {0x00000000u,0x00EC201Bu,0x08363800u,0x24B00000u},
            {0x00000000u,0x00EC401Bu,0x08365800u,0x22B00000u},
            {0x00000000u,0x00EC601Bu,0x08367800u,0x20A01800u},
            {0x00000000u,0x022D0000u,0x8C00106Eu,0xD830E804u},
            {0x00000000u,0x008D661Bu,0x38377800u,0xDF500000u},
            {0x00000000u,0x06EF201Bu,0x08373BFFu,0x18680000u},
            {0x00000000u,0x00EF401Bu,0x08375800u,0x24600000u},
            {0x00000000u,0x006D801Bu,0x5400106Fu,0x30B0F818u},
            {0x00000000u,0x008DA0AAu,0xC401BD57u,0x70908828u},
            {0x00000000u,0x0047401Au,0xC4355800u,0x20A0E800u},
            {0x00000000u,0x00EF601Bu,0x08377800u,0x20B01850u},
            {0x00000000u,0x02000000u,0x0800105Du,0x90A0C854u},
            {0x00000000u,0x006FA815u,0x48001057u,0x70A0C848u},
            {0x00000000u,0x0087601Au,0xC400286Au,0xF0B0E801u},
        };
        uint32_t len = s_prog_end - s_start_slot;
        if (len == 4 && memcmp(&s_program[s_start_slot], k_pass, sizeof k_pass) == 0)
            s_prog_kind = 1;
        else if (len == 12 && memcmp(&s_program[s_start_slot], k_s3d, sizeof k_s3d) == 0)
            s_prog_kind = 2;
        else if (len == 15 && memcmp(&s_program[s_start_slot], k_s3d_t1, sizeof k_s3d_t1) == 0)
            s_prog_kind = 3;
    }
    s_prog_dirty = 0;
}

uint16_t nv2a_vsh_input_mask(void)
{
    if (s_prog_dirty) analyze_program();
    return s_in_mask;
}

/* ---- disassembly (RECOMP_VSH_DUMP) --------------------------------------- */

static const char *const k_mac[16] = {
    "nop", "mov", "mul", "add", "mad", "dp3", "dph", "dp4",
    "dst", "min", "max", "slt", "sge", "arl", "mac14", "mac15"
};
static const char *const k_ilu[8] = {
    "nop", "mov", "rcp", "rcc", "rsq", "exp", "log", "lit"
};

static void dis_src(char *b, size_t n, const uint32_t *ins, int which)
{
    static const char sw[] = "xyzw";
    uint32_t neg, swz, mux, reg;

    if (which == 0) {
        neg = field(ins, 1, 8, 1); swz = field(ins, 1, 0, 8);
        mux = field(ins, 2, 26, 2); reg = field(ins, 2, 28, 4);
    } else if (which == 1) {
        neg = field(ins, 2, 25, 1); swz = field(ins, 2, 17, 8);
        mux = field(ins, 2, 11, 2); reg = field(ins, 2, 13, 4);
    } else {
        neg = field(ins, 2, 10, 1); swz = field(ins, 2, 2, 8);
        mux = field(ins, 3, 28, 2);
        reg = (field(ins, 2, 0, 2) << 2) | field(ins, 3, 30, 2);
    }
    if (mux == 1)
        snprintf(b, n, "%sR%u", neg ? "-" : "", reg);
    else if (mux == 2)
        snprintf(b, n, "%sv%u", neg ? "-" : "", field(ins, 1, 9, 4));
    else
        snprintf(b, n, "%sc[%s%u]", neg ? "-" : "",
                 field(ins, 3, 1, 1) ? "a0.x+" : "", field(ins, 1, 13, 8));
    {
        size_t l = strlen(b);
        if (l + 6 < n)
            snprintf(b + l, n - l, ".%c%c%c%c", sw[(swz >> 6) & 3],
                     sw[(swz >> 4) & 3], sw[(swz >> 2) & 3], sw[swz & 3]);
    }
}

static void dump_program(uint32_t start)
{
    uint32_t s;
    fprintf(stderr, "  [VSH] program at slot %u:\n", start);
    for (s = start; s < NV2A_VSH_SLOTS; s++) {
        const uint32_t *ins = s_program[s];
        char a[40], bb[40], c[40];
        dis_src(a, sizeof a, ins, 0);
        dis_src(bb, sizeof bb, ins, 1);
        dis_src(c, sizeof c, ins, 2);
        fprintf(stderr, "  [VSH] %3u %-4s %-4s A=%s B=%s C=%s  R%u mac%X ilu%X"
                " out%s%u m%X%s%s\n", s,
                k_mac[field(ins, 1, 21, 4)], k_ilu[field(ins, 1, 25, 3)],
                a, bb, c, field(ins, 3, 20, 4), field(ins, 3, 24, 4),
                field(ins, 3, 16, 4), field(ins, 3, 11, 1) ? "o" : "c",
                field(ins, 3, 3, 8), field(ins, 3, 12, 4),
                field(ins, 3, 2, 1) ? " ilu" : " mac",
                field(ins, 3, 0, 1) ? " FINAL" : "");
        if (field(ins, 3, 0, 1))
            break;
    }
    fflush(stderr);
}

const float *nv2a_vsh_constant(uint32_t index)
{
    return s_const[index < NV2A_VSH_CONSTANTS ? index : 0];
}

void nv2a_vsh_constant_component(uint32_t index, uint32_t comp, uint32_t word)
{
    if (index < NV2A_VSH_CONSTANTS && comp < 4)
        memcpy(&s_const[index][comp], &word, 4);
}

/* ---- execution ----------------------------------------------------------- */

typedef struct { float v[4]; } vec4;

static vec4 splat(float f)
{
    vec4 r;
    r.v[0] = r.v[1] = r.v[2] = r.v[3] = f;
    return r;
}

static vec4 run_mac(uint32_t op, vec4 a, vec4 b, vec4 c, int *a0)
{
    vec4 r = a;
    int i;

    switch (op) {
    case 1: break;                                            /* mov */
    case 2: for (i = 0; i < 4; i++) r.v[i] = a.v[i] * b.v[i]; break;
    case 3: for (i = 0; i < 4; i++) r.v[i] = a.v[i] + c.v[i]; break;
    case 4: for (i = 0; i < 4; i++) r.v[i] = a.v[i] * b.v[i] + c.v[i]; break;
    case 5: r = splat(a.v[0]*b.v[0] + a.v[1]*b.v[1] + a.v[2]*b.v[2]); break;
    case 6: r = splat(a.v[0]*b.v[0] + a.v[1]*b.v[1] + a.v[2]*b.v[2]
                      + b.v[3]); break;                        /* dph */
    case 7: r = splat(a.v[0]*b.v[0] + a.v[1]*b.v[1] + a.v[2]*b.v[2]
                      + a.v[3]*b.v[3]); break;
    case 8: r.v[0] = 1.0f; r.v[1] = a.v[1] * b.v[1];            /* dst */
            r.v[2] = a.v[2]; r.v[3] = b.v[3]; break;
    case 9: for (i = 0; i < 4; i++) r.v[i] = a.v[i] < b.v[i] ? a.v[i] : b.v[i]; break;
    case 10: for (i = 0; i < 4; i++) r.v[i] = a.v[i] >= b.v[i] ? a.v[i] : b.v[i]; break;
    case 11: for (i = 0; i < 4; i++) r.v[i] = a.v[i] < b.v[i] ? 1.0f : 0.0f; break;
    case 12: for (i = 0; i < 4; i++) r.v[i] = a.v[i] >= b.v[i] ? 1.0f : 0.0f; break;
    case 13: *a0 = (int)floorf(a.v[0] + 0.001f); break;         /* arl */
    default: break;
    }
    return r;
}

static vec4 run_ilu(uint32_t op, vec4 c)
{
    float x = c.v[0];
    vec4 r = c;

    switch (op) {
    case 1: break;                                            /* mov */
    case 2: r = splat(x == 0.0f ? INFINITY : 1.0f / x); break;  /* rcp */
    case 3: {                                                  /* rcc */
        float f = 1.0f / x;
        if (fabsf(f) < 5.42101e-20f) f = f < 0 ? -5.42101e-20f : 5.42101e-20f;
        if (fabsf(f) > 1.884467e19f) f = f < 0 ? -1.884467e19f : 1.884467e19f;
        r = splat(f);
        break;
    }
    case 4: r = splat(1.0f / sqrtf(fabsf(x))); break;           /* rsq */
    case 5: {                                                  /* exp */
        float fl = floorf(x);
        r.v[0] = exp2f(fl); r.v[1] = x - fl; r.v[2] = exp2f(x); r.v[3] = 1.0f;
        break;
    }
    case 6: {                                                  /* log */
        float ax = fabsf(x);
        if (ax == 0.0f) {
            r.v[0] = r.v[2] = -INFINITY; r.v[1] = 1.0f;
        } else {
            float e = floorf(log2f(ax));
            r.v[0] = e; r.v[1] = ax / exp2f(e); r.v[2] = log2f(ax);
        }
        r.v[3] = 1.0f;
        break;
    }
    case 7: {                                                  /* lit */
        float nl = c.v[0] > 0.0f ? c.v[0] : 0.0f;
        float nh = c.v[1] > 0.0f ? c.v[1] : 0.0f;
        float p = c.v[3] < -127.9961f ? -127.9961f
                : (c.v[3] > 127.9961f ? 127.9961f : c.v[3]);
        r.v[0] = 1.0f; r.v[1] = nl;
        r.v[2] = c.v[0] > 0.0f ? powf(nh, p) : 0.0f; r.v[3] = 1.0f;
        break;
    }
    default: break;
    }
    return r;
}

static inline void load_src(const DecIns *d, const DecSrc *ds,
                            const float in[NV2A_VSH_INPUTS][4],
                            const vec4 *temp, const vec4 *opos, int a0, float r[4])
{
    const float *s;
    if (ds->mux == 2) {
        s = in[d->iidx];
    } else if (ds->mux == 1) {
        s = (ds->reg == 12) ? opos->v : (ds->reg < 12 ? temp[ds->reg].v : temp[0].v);
    } else {
        int ci = (int)d->cidx + (d->rel ? a0 : 0);
        s = s_const[(unsigned)ci < NV2A_VSH_CONSTANTS ? (unsigned)ci : 0u];
    }
    if (ds->neg) {
        r[0] = -s[ds->s0]; r[1] = -s[ds->s1];
        r[2] = -s[ds->s2]; r[3] = -s[ds->s3];
    } else {
        r[0] = s[ds->s0]; r[1] = s[ds->s1];
        r[2] = s[ds->s2]; r[3] = s[ds->s3];
    }
}

static inline void store_masked(float *dst, const float src[4], uint32_t mask)
{
    if (mask == 0xFu) {
        dst[0] = src[0]; dst[1] = src[1]; dst[2] = src[2]; dst[3] = src[3];
    } else {
        if (mask & 8) dst[0] = src[0];
        if (mask & 4) dst[1] = src[1];
        if (mask & 2) dst[2] = src[2];
        if (mask & 1) dst[3] = src[3];
    }
}

int nv2a_vsh_run(const float in[NV2A_VSH_INPUTS][4], Nv2aVshOutput *out)
{
    static int dump = -1;
    static uint32_t dumped[16];
    static int ndumped;
    vec4 temp[12], opos;
    int a0 = 0;
    uint32_t s;

    if (s_prog_dirty) analyze_program();
    if (dump < 0)
        dump = getenv("RECOMP_VSH_DUMP") != NULL;
    if (dump && ndumped < 16) {
        uint32_t h = 2166136261u, t;
        int i, seen = 0;
        for (t = s_start_slot; t < s_prog_end; t++) {
            for (i = 0; i < 4; i++)
                h = (h ^ s_program[t][i]) * 16777619u;
        }
        for (i = 0; i < ndumped; i++)
            if (dumped[i] == h) seen = 1;
        if (!seen) {
            dumped[ndumped++] = h;
            dump_program(s_start_slot);
        }
    }
    if (!s_prog_has_final) return 0;

    if (s_prog_kind) {
        if (s_prog_kind == 1) {
            memcpy(out->pos, in[0], 16);
            memcpy(out->d0, in[3], 16);
            out->d1[0] = out->d1[1] = out->d1[2] = 0.0f; out->d1[3] = 1.0f;
            out->fog[0] = out->fog[1] = out->fog[2] = out->fog[3] = 0.0f;
            memcpy(out->tex[0], in[4], 16);
            memcpy(out->tex[1], in[4], 16);
            out->tex[2][0] = out->tex[2][1] = out->tex[2][2] = 0.0f; out->tex[2][3] = 1.0f;
            out->tex[3][0] = out->tex[3][1] = out->tex[3][2] = 0.0f; out->tex[3][3] = 1.0f;
            return 1;
        }
        const float *v0 = in[0], *v3 = in[3], *v4 = in[4];
        const float *m0 = s_const[96], *m1 = s_const[97], *m2 = s_const[98], *m3 = s_const[99];
        const float *sc = s_const[58], *of = s_const[59];
        const float *c104 = s_const[104], *c107 = s_const[107], *c108 = s_const[108], *c109 = s_const[109], *c125 = s_const[125];
        float px = v0[0]*m0[0] + v0[1]*m0[1] + v0[2]*m0[2] + v0[3]*m0[3];
        float py = v0[0]*m1[0] + v0[1]*m1[1] + v0[2]*m1[2] + v0[3]*m1[3];
        float pz = v0[0]*m2[0] + v0[1]*m2[1] + v0[2]*m2[2] + v0[3]*m2[3];
        float pw = v0[0]*m3[0] + v0[1]*m3[1] + v0[2]*m3[2] + v0[3]*m3[3];
        float rw = 1.0f / pw;
        if (fabsf(rw) < 5.42101e-20f) rw = rw < 0 ? -5.42101e-20f : 5.42101e-20f;
        if (fabsf(rw) > 1.884467e19f) rw = rw < 0 ? -1.884467e19f : 1.884467e19f;
        out->pos[0] = (px * sc[0]) * rw + of[0];
        out->pos[1] = (py * sc[1]) * rw + of[1];
        out->pos[2] = (pz * sc[2]) * rw + of[2];
        out->pos[3] = pw;
        out->d0[0] = v3[0]*c107[0] + c104[0] + c108[0];
        out->d0[1] = v3[1]*c107[1] + c104[0] + c108[1];
        out->d0[2] = v3[2]*c107[2] + c104[0] + c108[2];
        out->d0[3] = v3[3]*c107[3] + c104[0] + c108[3];
        out->d1[0] = out->d1[1] = out->d1[2] = 0.0f; out->d1[3] = 1.0f;
        out->fog[0] = pz * c109[0] - c109[1];
        out->fog[1] = out->fog[2] = out->fog[3] = 0.0f;
        out->tex[0][0] = v4[0] + c125[0];
        out->tex[0][1] = v4[1] + c125[1];
        out->tex[0][2] = 0.0f; out->tex[0][3] = 1.0f;
        if (s_prog_kind == 3) {
            const float *t1x = s_const[121], *t1y = s_const[122], *t1w = s_const[123];
            out->tex[1][0] = v0[0]*t1x[0] + v0[1]*t1x[1] + v0[2]*t1x[2] + v0[3]*t1x[3];
            out->tex[1][1] = v0[0]*t1y[0] + v0[1]*t1y[1] + v0[2]*t1y[2] + v0[3]*t1y[3];
            out->tex[1][2] = 0.0f;
            out->tex[1][3] = v0[0]*t1w[0] + v0[1]*t1w[1] + v0[2]*t1w[2] + v0[3]*t1w[3];
        } else {
            out->tex[1][0] = out->tex[1][1] = out->tex[1][2] = 0.0f; out->tex[1][3] = 1.0f;
        }
        out->tex[2][0] = out->tex[2][1] = out->tex[2][2] = 0.0f; out->tex[2][3] = 1.0f;
        out->tex[3][0] = out->tex[3][1] = out->tex[3][2] = 0.0f; out->tex[3][3] = 1.0f;
        return 1;
    }

    if (s_temp_used) {
        for (uint32_t m = s_temp_used; m; m &= m - 1) {
            uint32_t ti = (uint32_t)__builtin_ctz(m);
            temp[ti].v[0] = temp[ti].v[1] = temp[ti].v[2] = temp[ti].v[3] = 0.0f;
        }
    }
    opos.v[0] = opos.v[1] = opos.v[2] = opos.v[3] = 0.0f;
    out->d0[0] = out->d0[1] = out->d0[2] = 0.0f; out->d0[3] = 1.0f;
    out->d1[0] = out->d1[1] = out->d1[2] = 0.0f; out->d1[3] = 1.0f;
    out->fog[0] = out->fog[1] = out->fog[2] = out->fog[3] = 0.0f;
    for (int t = 0; t < 4; t++) {
        out->tex[t][0] = out->tex[t][1] = out->tex[t][2] = 0.0f;
        out->tex[t][3] = 1.0f;
    }

    for (s = s_start_slot; s < s_prog_end; s++) {
        const DecIns *d = &s_decoded[s];
        float a[4] = {0}, b[4] = {0}, c[4] = {0}, mres[4] = {0}, ires[4] = {0};

        if (d->mac) {
            load_src(d, &d->src[0], in, temp, &opos, a0, a);
            if (d->mac != 1 && d->mac != 3 && d->mac != 13)
                load_src(d, &d->src[1], in, temp, &opos, a0, b);
        }
        if (d->ilu || d->mac == 3 || d->mac == 4)
            load_src(d, &d->src[2], in, temp, &opos, a0, c);

        switch (d->mac) {
        case 0: break;
        case 1: mres[0] = a[0]; mres[1] = a[1]; mres[2] = a[2]; mres[3] = a[3]; break;
        case 2: mres[0] = a[0]*b[0]; mres[1] = a[1]*b[1]; mres[2] = a[2]*b[2]; mres[3] = a[3]*b[3]; break;
        case 3: mres[0] = a[0]+c[0]; mres[1] = a[1]+c[1]; mres[2] = a[2]+c[2]; mres[3] = a[3]+c[3]; break;
        case 4: mres[0] = a[0]*b[0]+c[0]; mres[1] = a[1]*b[1]+c[1]; mres[2] = a[2]*b[2]+c[2]; mres[3] = a[3]*b[3]+c[3]; break;
        case 5: { float v = a[0]*b[0]+a[1]*b[1]+a[2]*b[2]; mres[0]=mres[1]=mres[2]=mres[3]=v; break; }
        case 6: { float v = a[0]*b[0]+a[1]*b[1]+a[2]*b[2]+b[3]; mres[0]=mres[1]=mres[2]=mres[3]=v; break; }
        case 7: { float v = a[0]*b[0]+a[1]*b[1]+a[2]*b[2]+a[3]*b[3]; mres[0]=mres[1]=mres[2]=mres[3]=v; break; }
        case 13: a0 = (int)floorf(a[0] + 0.001f); break;
        default: {
            vec4 va = {{a[0],a[1],a[2],a[3]}}, vb = {{b[0],b[1],b[2],b[3]}}, vc = {{c[0],c[1],c[2],c[3]}};
            vec4 vr = run_mac(d->mac, va, vb, vc, &a0);
            mres[0]=vr.v[0]; mres[1]=vr.v[1]; mres[2]=vr.v[2]; mres[3]=vr.v[3];
            break;
        }
        }
        if (d->ilu) {
            if (d->ilu == 1) {
                ires[0]=c[0]; ires[1]=c[1]; ires[2]=c[2]; ires[3]=c[3];
            } else if (d->ilu == 3) {
                float f = 1.0f / c[0];
                if (fabsf(f) < 5.42101e-20f) f = f < 0 ? -5.42101e-20f : 5.42101e-20f;
                if (fabsf(f) > 1.884467e19f) f = f < 0 ? -1.884467e19f : 1.884467e19f;
                ires[0]=ires[1]=ires[2]=ires[3]=f;
            } else {
                vec4 vc = {{c[0],c[1],c[2],c[3]}};
                vec4 vr = run_ilu(d->ilu, vc);
                ires[0]=vr.v[0]; ires[1]=vr.v[1]; ires[2]=vr.v[2]; ires[3]=vr.v[3];
            }
        }

        if (d->mac && d->mac != 13 && d->mac_mask) {
            float *dst = d->tdst == 12 ? opos.v : (d->tdst < 12 ? temp[d->tdst].v : NULL);
            if (dst) store_masked(dst, mres, d->mac_mask);
        }
        if (d->ilu && d->ilu_mask) {
            uint32_t it = d->mac ? 1u : d->tdst;
            float *dst = it == 12 ? opos.v : (it < 12 ? temp[it].v : NULL);
            if (dst) store_masked(dst, ires, d->ilu_mask);
        }
        if (d->omask) {
            const float *src = d->out_ilu ? ires : mres;
            if (!d->out_to_o) {
                if (s_cxt_write && d->oaddr < NV2A_VSH_CONSTANTS)
                    store_masked(s_const[d->oaddr], src, d->omask);
            } else {
                switch (d->oaddr) {
                case 0:  store_masked(opos.v, src, d->omask); break;
                case 3:  store_masked(out->d0, src, d->omask); break;
                case 4:  store_masked(out->d1, src, d->omask); break;
                case 5:  store_masked(out->fog, src, d->omask); break;
                case 9:  store_masked(out->tex[0], src, d->omask); break;
                case 10: store_masked(out->tex[1], src, d->omask); break;
                case 11: store_masked(out->tex[2], src, d->omask); break;
                case 12: store_masked(out->tex[3], src, d->omask); break;
                default: break;
                }
            }
        }
    }
    out->pos[0]=opos.v[0]; out->pos[1]=opos.v[1]; out->pos[2]=opos.v[2]; out->pos[3]=opos.v[3];
    return 1;
}

/* ---- execution, eight vertices at a time --------------------------------- */

/* The vectors below only pass between functions of this file. */
#pragma GCC diagnostic ignored "-Wpsabi"
typedef float lanes __attribute__((vector_size(4 * NV2A_VSH_LANES)));
typedef int   lanes_i __attribute__((vector_size(4 * NV2A_VSH_LANES)));

static inline __attribute__((always_inline)) lanes lanes_of(float f) { return f - (lanes){0}; }
static inline __attribute__((always_inline)) lanes pick(lanes_i which, lanes a, lanes b)
{
    return (lanes)((which & (lanes_i)a) | (~which & (lanes_i)b));
}

static inline __attribute__((always_inline)) void load_many(const DecIns *d, const DecSrc *ds, const lanes in[NV2A_VSH_INPUTS][4],
                             lanes temp[13][4], const int a0[NV2A_VSH_LANES], lanes r[4])
{
    const uint8_t sw[4] = { ds->s0, ds->s1, ds->s2, ds->s3 };
    int i, l;

    if (ds->mux == 1 || ds->mux == 2) {
        const lanes *s = ds->mux == 2 ? in[d->iidx] : temp[ds->reg <= 12 ? ds->reg : 0];
        for (i = 0; i < 4; i++) r[i] = s[sw[i]];
    } else if (d->rel) {
        for (l = 0; l < NV2A_VSH_LANES; l++) {
            unsigned ci = (unsigned)((int)d->cidx + a0[l]);
            const float *s = s_const[ci < NV2A_VSH_CONSTANTS ? ci : 0u];
            for (i = 0; i < 4; i++) r[i][l] = s[sw[i]];
        }
    } else {
        const float *s = s_const[d->cidx < NV2A_VSH_CONSTANTS ? d->cidx : 0u];
        for (i = 0; i < 4; i++) r[i] = lanes_of(s[sw[i]]);
    }
    if (ds->neg)
        for (i = 0; i < 4; i++) r[i] = -r[i];
}

static inline __attribute__((always_inline)) void store_many(lanes *dst, const lanes src[4], uint32_t mask)
{
    for (int i = 0; i < 4; i++)
        if (mask & (8u >> i)) dst[i] = src[i];
}

#if defined(__linux__) && defined(__x86_64__)
__attribute__((target_clones("avx2", "default")))   /* all eight in one register, where the processor has them */
#endif
int nv2a_vsh_run_many(const float in[][NV2A_VSH_INPUTS][4], Nv2aVshOutput *out, uint32_t n)
{
    static int dump = -1;
    lanes v[NV2A_VSH_INPUTS][4], temp[13][4] = {{{0}}}, o[13][4];
    const lanes one = lanes_of(1.0f), zero = {0};
    int a0[NV2A_VSH_LANES] = {0};
    uint32_t s, l, m;
    int i;

    if (dump < 0) dump = getenv("RECOMP_VSH_DUMP") != NULL;
    if (s_prog_dirty) analyze_program();
    /* The two fixed programs have code of their own, and a program that writes constants needs its vertices in turn */
    if (dump || !s_prog_has_final || s_prog_kind || s_cxt_write || n < 3) {
        for (l = 0; l < n; l++)
            if (!nv2a_vsh_run(in[l], &out[l])) return 0;
        return 1;
    }
    for (m = s_in_mask; m; m &= m - 1) {
        int r = __builtin_ctz(m);
        for (i = 0; i < 4; i++)
            for (l = 0; l < NV2A_VSH_LANES; l++) v[r][i][l] = in[l < n ? l : 0][r][i];
    }
    for (int r = 0; r < 13; r++)
        for (i = 0; i < 4; i++) o[r][i] = i == 3 && r != 5 ? one : zero;   /* fog alone starts at 0,0,0,0 */

    for (s = s_start_slot; s < s_prog_end; s++) {
        const DecIns *d = &s_decoded[s];
        lanes a[4] = {{0}}, b[4] = {{0}}, c[4] = {{0}}, mres[4] = {{0}}, ires[4] = {{0}};

        if (d->mac) {
            load_many(d, &d->src[0], v, temp, a0, a);
            if (d->mac != 1 && d->mac != 3 && d->mac != 13) load_many(d, &d->src[1], v, temp, a0, b);
        }
        if (d->ilu || d->mac == 3 || d->mac == 4) load_many(d, &d->src[2], v, temp, a0, c);

        switch (d->mac) {
        case 0: break;
        case 2: for (i = 0; i < 4; i++) mres[i] = a[i] * b[i]; break;
        case 3: for (i = 0; i < 4; i++) mres[i] = a[i] + c[i]; break;
        case 4: for (i = 0; i < 4; i++) mres[i] = a[i] * b[i] + c[i]; break;
        case 5: mres[0] = mres[1] = mres[2] = mres[3] = a[0]*b[0] + a[1]*b[1] + a[2]*b[2]; break;
        case 6: mres[0] = mres[1] = mres[2] = mres[3] = a[0]*b[0] + a[1]*b[1] + a[2]*b[2] + b[3]; break;
        case 7: mres[0] = mres[1] = mres[2] = mres[3] = a[0]*b[0] + a[1]*b[1] + a[2]*b[2] + a[3]*b[3]; break;
        case 8: mres[0] = one; mres[1] = a[1] * b[1]; mres[2] = a[2]; mres[3] = b[3]; break;
        case 9: for (i = 0; i < 4; i++) mres[i] = pick(a[i] < b[i], a[i], b[i]); break;
        case 10: for (i = 0; i < 4; i++) mres[i] = pick(a[i] >= b[i], a[i], b[i]); break;
        case 11: for (i = 0; i < 4; i++) mres[i] = pick(a[i] < b[i], one, zero); break;
        case 12: for (i = 0; i < 4; i++) mres[i] = pick(a[i] >= b[i], one, zero); break;
        case 13: for (l = 0; l < NV2A_VSH_LANES; l++) a0[l] = (int)floorf(a[0][l] + 0.001f); break;
        default: for (i = 0; i < 4; i++) mres[i] = a[i]; break;
        }
        if (d->ilu == 1) {
            for (i = 0; i < 4; i++) ires[i] = c[i];
        } else if (d->ilu) {
            for (l = 0; l < NV2A_VSH_LANES; l++) {
                vec4 r = run_ilu(d->ilu, (vec4){{ c[0][l], c[1][l], c[2][l], c[3][l] }});
                for (i = 0; i < 4; i++) ires[i][l] = r.v[i];
            }
        }

        if (d->mac && d->mac != 13 && d->tdst <= 12) store_many(temp[d->tdst], mres, d->mac_mask);
        if (d->ilu && (d->mac || d->tdst <= 12)) store_many(temp[d->mac ? 1 : d->tdst], ires, d->ilu_mask);
        if (d->omask && d->out_to_o) {
            const lanes *src = d->out_ilu ? ires : mres;
            if (d->oaddr == 0) store_many(temp[12], src, d->omask);
            else if (d->oaddr < 13) store_many(o[d->oaddr], src, d->omask);
        }
    }
    for (l = 0; l < n; l++)
        for (i = 0; i < 4; i++) {
            out[l].pos[i] = temp[12][i][l];
            out[l].d0[i] = o[3][i][l];
            out[l].d1[i] = o[4][i][l];
            out[l].fog[i] = o[5][i][l];
            for (int t = 0; t < 4; t++) out[l].tex[t][i] = o[9 + t][i][l];
        }
    return 1;
}
