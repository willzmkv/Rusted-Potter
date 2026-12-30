/* Auto-generated Linux fallback forwarders for wrapped sub_X_gen functions */
#include <stdint.h>
#include <stdio.h>
#include "kernel/xbox_memory_layout.h"
extern void sub_00011100_gen(void);
void sub_00011100(void) { sub_00011100_gen(); }
extern void sub_00011106_gen(void);
void sub_00011106(void) { sub_00011106_gen(); }
extern void sub_00016100_gen(void);
void sub_00016100(void) { sub_00016100_gen(); }
extern void sub_00136520_gen(void);
extern void sub_001366A0_gen(void);
extern void sub_00018D40_gen(void);
extern void xbox_FramebufferWindowOverlay(const uint32_t *xrgb, uint32_t w, uint32_t h,
                                          int dst_x, int dst_y, int dst_w, int dst_h);
extern void xbox_FramebufferWindowOverlayOff(void);
extern ptrdiff_t g_xbox_mem_offset;

#include <stdlib.h>
#include <string.h>
#include <strings.h>

static uint8_t hp2_clamp8(int v) { return (uint8_t)(v < 0 ? 0 : v > 255 ? 255 : v); }
static uint32_t hp2_yuv_to_xrgb(int y, int u, int v) {
    int c = 298 * (y - 16), d = u - 128, e = v - 128;
    return ((uint32_t)hp2_clamp8((c + 409 * e + 128) >> 8) << 16) |
           ((uint32_t)hp2_clamp8((c - 100 * d - 208 * e + 128) >> 8) << 8) |
           (uint32_t)hp2_clamp8((c + 516 * d + 128) >> 8);
}

/* D3DDevice_UpdateOverlay: converts XMV YUY2/UYVY frames to XRGB for wgpu scanout. */
void sub_00136520(void) {
    static uint32_t *s_frame;
    static uint32_t s_cap;
    extern RECOMP_TLS uint32_t g_eax, g_esp;
    uint32_t surf = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 4);
    uint32_t src_rect = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 8);
    uint32_t dst_rect = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 12);
    if (!surf) {
        xbox_FramebufferWindowOverlayOff();
        g_eax = 0; g_esp += 24; return;
    }
    uint32_t fmt = (*(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + surf + 0xC) >> 8) & 0xFF;
    uint32_t size = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + surf + 0x10);
    uint32_t w = (size & 0xFFF) + 1;
    uint32_t h = ((size >> 12) & 0xFFF) + 1;
    uint32_t pitch = (((size >> 24) & 0xFF) + 1) * 64;
    uint32_t data = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + surf + 4);
    uint32_t base = data < 0x04000000u ? 0x80000000u + data : data;
    int sx = 0, sy = 0, sw = (int)w, sh = (int)h, dx = 0, dy = 0, dw = 640, dh = 480;
    if (src_rect) {
        sx = (int)*(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + src_rect);
        sy = (int)*(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + src_rect + 4);
        sw = (int)*(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + src_rect + 8) - sx;
        sh = (int)*(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + src_rect + 12) - sy;
    }
    if (dst_rect) {
        dx = (int)*(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + dst_rect);
        dy = (int)*(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + dst_rect + 4);
        dw = (int)*(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + dst_rect + 8) - dx;
        dh = (int)*(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + dst_rect + 12) - dy;
    }
    if ((fmt == 0x24 || fmt == 0x25) && sw > 0 && sh > 0 && sx >= 0 && sy >= 0 &&
        (uint32_t)(sx + sw) <= w && (uint32_t)(sy + sh) <= h) {
        if ((uint32_t)(sw * sh) > s_cap) {
            uint32_t *nb = (uint32_t *)realloc(s_frame, (size_t)sw * sh * 4);
            if (nb) { s_frame = nb; s_cap = (uint32_t)(sw * sh); }
        }
        if (s_frame && (uint32_t)(sw * sh) <= s_cap) {
            static int ov_logged;
            if (!ov_logged) {
                ov_logged = 1;
                fprintf(stderr, "[OVERLAY] active fmt=0x%02X %dx%d pitch=%u base=0x%08X\n", fmt, sw, sh, pitch, base);
            }
            for (int y = 0; y < sh; y++) {
                const uint8_t *row = (const uint8_t *)((uintptr_t)g_xbox_mem_offset + base + (uint32_t)(sy + y) * pitch);
                uint32_t *out = s_frame + (size_t)y * sw;
                for (int x = 0; x < sw; x++) {
                    int px = sx + x;
                    const uint8_t *m = row + (px & ~1) * 2;
                    int yy, u, v;
                    if (fmt == 0x24) { yy = m[(px & 1) * 2]; u = m[1]; v = m[3]; }
                    else             { yy = m[1 + (px & 1) * 2]; u = m[0]; v = m[2]; }
                    out[x] = hp2_yuv_to_xrgb(yy, u, v);
                }
            }
            xbox_FramebufferWindowOverlay(s_frame, (uint32_t)sw, (uint32_t)sh, dx, dy, dw, dh);
        }
    }
    g_eax = 0;
    g_esp += 24;
}

/* D3DDevice_EnableOverlay */
void sub_001366A0(void) {
    extern RECOMP_TLS uint32_t g_eax, g_esp;
    uint32_t en = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 4);
    if (!en) xbox_FramebufferWindowOverlayOff();
    g_eax = 0;
    g_esp += 8;
}

/* Optional start-up logo skip (same rule as port/src/hle_video.c). */
void sub_00018D40(void) {
    extern RECOMP_TLS uint32_t g_eax, g_esp;
    uint32_t name = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 4);
    const char *n = name ? (const char *)((uintptr_t)g_xbox_mem_offset + name) : "";
    const char *skip = getenv("HP2_INTRO_SKIP");
    if (skip && *skip == '1' && (strncasecmp(n, "D:\\ea_logo_", 11) == 0 || strcasecmp(n, "D:\\warner.xmv") == 0)) {
        fprintf(stderr, "[XMV] %s skipped (HP2_INTRO_SKIP=1)\n", n);
        g_eax = 0;
        g_esp += 4;
        return;
    }
    sub_00018D40_gen();
}
extern void sub_0001A360_gen(void);
void sub_0001A360(void) { sub_0001A360_gen(); }
extern void sub_0001C9B0_gen(void);
void sub_0001C9B0(void) { sub_0001C9B0_gen(); }
extern void sub_0001F140_gen(void);
void sub_0001F140(void) { sub_0001F140_gen(); }
extern void sub_00020210_gen(void);
void sub_00020210(void) { sub_00020210_gen(); }
extern void sub_00024E00_gen(void);
void sub_00024E00(void) { sub_00024E00_gen(); }
extern void sub_000254F0_gen(void);
void sub_000254F0(void) { sub_000254F0_gen(); }
extern void sub_00025E10_gen(void);
void sub_00025E10(void) { sub_00025E10_gen(); }
extern void sub_00026830_gen(void);
void sub_00026830(void) { sub_00026830_gen(); }
extern void sub_00027090_gen(void);
void sub_00027090(void) { sub_00027090_gen(); }
extern void sub_000274D0_gen(void);
void sub_000274D0(void) { sub_000274D0_gen(); }
extern void sub_00031E20_gen(void);
void sub_00031E20(void) { sub_00031E20_gen(); }
extern void sub_00032980_gen(void);
void sub_00032980(void) { sub_00032980_gen(); }
extern void sub_00033D40_gen(void);
void sub_00033D40(void) { sub_00033D40_gen(); }
extern void sub_00034950_gen(void);
void sub_00034950(void) { sub_00034950_gen(); }
extern void sub_00039020_gen(void);
void sub_00039020(void) { sub_00039020_gen(); }
extern void sub_0003BAC0_gen(void);
void sub_0003BAC0(void) { sub_0003BAC0_gen(); }
extern void sub_0003CF20_gen(void);
void sub_0003CF20(void) { sub_0003CF20_gen(); }
extern void sub_00040A00_gen(void);
void sub_00040A00(void) { sub_00040A00_gen(); }
extern void sub_00041A40_gen(void);
void sub_00041A40(void) { sub_00041A40_gen(); }
extern void sub_00042D60_gen(void);
void sub_00042D60(void) { sub_00042D60_gen(); }
extern void sub_00048A10_gen(void);
void sub_00048A10(void) { sub_00048A10_gen(); }
extern void sub_00049440_gen(void);
void sub_00049440(void) { sub_00049440_gen(); }
extern void sub_0004E540_gen(void);
void sub_0004E540(void) { sub_0004E540_gen(); }
extern void sub_0004E9B0_gen(void);
void sub_0004E9B0(void) { sub_0004E9B0_gen(); }
extern void sub_00053710_gen(void);
void sub_00053710(void) { sub_00053710_gen(); }
extern void sub_0007C5B0_gen(void);
void sub_0007C5B0(void) { sub_0007C5B0_gen(); }
extern void sub_000818C0_gen(void);
void sub_000818C0(void) { sub_000818C0_gen(); }
extern void sub_000818E0_gen(void);
void sub_000818E0(void) { sub_000818E0_gen(); }
extern void sub_000AE1F0_gen(void);
void sub_000AE1F0(void) { sub_000AE1F0_gen(); }
extern void sub_000C7850_gen(void);
void sub_000C7850(void) { sub_000C7850_gen(); }
extern void sub_000D18B0_gen(void);
void sub_000D18B0(void) { sub_000D18B0_gen(); }
extern void sub_000D19E0_gen(void);
void sub_000D19E0(void) { sub_000D19E0_gen(); }
extern void sub_000E6A40_gen(void);
void sub_000E6A40(void) { sub_000E6A40_gen(); }
extern void sub_000FC800_gen(void);
void sub_000FC800(void) { sub_000FC800_gen(); }
extern void sub_000FC830_gen(void);
void sub_000FC830(void) { sub_000FC830_gen(); }
extern void sub_000FFE60_gen(void);
void sub_000FFE60(void) { sub_000FFE60_gen(); }
extern void sub_00130640_gen(void);
void sub_00130640(void) { sub_00130640_gen(); }
extern void sub_001306F0_gen(void);
void sub_001306F0(void) { sub_001306F0_gen(); }
extern void sub_00130720_gen(void);
void sub_00130720(void) { sub_00130720_gen(); }
extern void sub_00130750_gen(void);
void sub_00130750(void) { sub_00130750_gen(); }
extern void sub_00130A80_gen(void);
void sub_00130A80(void) { sub_00130A80_gen(); }
extern void sub_00130AC0_gen(void);
void sub_00130AC0(void) { sub_00130AC0_gen(); }
extern void sub_00130B00_gen(void);
void sub_00130B00(void) { sub_00130B00_gen(); }
extern void sub_00130B50_gen(void);
void sub_00130B50(void) { sub_00130B50_gen(); }
extern void sub_00130BC0_gen(void);
void sub_00130BC0(void) { sub_00130BC0_gen(); }
extern void sub_00130C00_gen(void);
void sub_00130C00(void) { sub_00130C00_gen(); }
extern void sub_00130C40_gen(void);
void sub_00130C40(void) { sub_00130C40_gen(); }
extern void sub_00130CA0_gen(void);
void sub_00130CA0(void) { sub_00130CA0_gen(); }
extern void sub_00130D10_gen(void);
void sub_00130D10(void) { sub_00130D10_gen(); }
extern void sub_00130D90_gen(void);
void sub_00130D90(void) { sub_00130D90_gen(); }
extern void sub_00130E10_gen(void);
void sub_00130E10(void) { sub_00130E10_gen(); }
extern void sub_00130E70_gen(void);
void sub_00130E70(void) { sub_00130E70_gen(); }
extern void sub_00130EC0_gen(void);
void sub_00130EC0(void) { sub_00130EC0_gen(); }
extern void sub_00130F20_gen(void);
void sub_00130F20(void) { sub_00130F20_gen(); }
extern void sub_00130F90_gen(void);
void sub_00130F90(void) { sub_00130F90_gen(); }
extern void sub_00130FE0_gen(void);
void sub_00130FE0(void) { sub_00130FE0_gen(); }
extern void sub_001310F0_gen(void);
void sub_001310F0(void) { sub_001310F0_gen(); }
extern void sub_00131160_gen(void);
void sub_00131160(void) { sub_00131160_gen(); }
extern void sub_001311A0_gen(void);
void sub_001311A0(void) { sub_001311A0_gen(); }
extern void sub_001311E0_gen(void);
void sub_001311E0(void) { sub_001311E0_gen(); }
extern void sub_00131BD0_gen(void);
void sub_00131BD0(void) { sub_00131BD0_gen(); }
extern void sub_00131C60_gen(void);
void sub_00131C60(void) { sub_00131C60_gen(); }
extern void sub_00131CF0_gen(void);
void sub_00131CF0(void) { sub_00131CF0_gen(); }
extern void sub_00131D60_gen(void);
void sub_00131D60(void) { sub_00131D60_gen(); }
extern void sub_00131D90_gen(void);
void sub_00131D90(void) { sub_00131D90_gen(); }
extern void sub_00131E00_gen(void);
void sub_00131E00(void) { sub_00131E00_gen(); }
extern void sub_00131E70_gen(void);
void sub_00131E70(void) { sub_00131E70_gen(); }
extern void sub_00131E90_gen(void);
void sub_00131E90(void) { sub_00131E90_gen(); }
extern void sub_00131EB0_gen(void);
void sub_00131EB0(void) { sub_00131EB0_gen(); }
extern void sub_00131F10_gen(void);
void sub_00131F10(void) { sub_00131F10_gen(); }
extern void sub_00131F50_gen(void);
void sub_00131F50(void) { sub_00131F50_gen(); }
extern void sub_00131FD0_gen(void);
void sub_00131FD0(void) { sub_00131FD0_gen(); }
extern void sub_00132020_gen(void);
void sub_00132020(void) { sub_00132020_gen(); }
extern void sub_00132570_gen(void);
void sub_00132570(void) { sub_00132570_gen(); }
extern void sub_001326B0_gen(void);
void sub_001326B0(void) { sub_001326B0_gen(); }
extern void sub_00132710_gen(void);
void sub_00132710(void) { sub_00132710_gen(); }
extern void sub_001327C0_gen(void);
void sub_001327C0(void) { sub_001327C0_gen(); }
extern void sub_001328E0_gen(void);
void sub_001328E0(void) { sub_001328E0_gen(); }
extern void sub_00132970_gen(void);
void sub_00132970(void) { sub_00132970_gen(); }
extern void sub_001329D0_gen(void);
void sub_001329D0(void) { sub_001329D0_gen(); }
extern void sub_00132A50_gen(void);
void sub_00132A50(void) { sub_00132A50_gen(); }
extern void sub_00132CA0_gen(void);
void sub_00132CA0(void) { sub_00132CA0_gen(); }
extern void sub_00132EA0_gen(void);
void sub_00132EA0(void) { sub_00132EA0_gen(); }
extern void sub_00132EC0_gen(void);
void sub_00132EC0(void) { sub_00132EC0_gen(); }
extern void sub_00132FD0_gen(void);
void sub_00132FD0(void) { sub_00132FD0_gen(); }
extern void sub_00133010_gen(void);
void sub_00133010(void) { sub_00133010_gen(); }
extern void sub_00133040_gen(void);
void sub_00133040(void) { sub_00133040_gen(); }
extern void sub_00133090_gen(void);
void sub_00133090(void) { sub_00133090_gen(); }
extern void sub_00133260_gen(void);
void sub_00133260(void) { sub_00133260_gen(); }
extern void sub_00133330_gen(void);
void sub_00133330(void) { sub_00133330_gen(); }
extern void sub_00133380_gen(void);
void sub_00133380(void) { sub_00133380_gen(); }
extern void sub_001333A0_gen(void);
void sub_001333A0(void) { sub_001333A0_gen(); }
extern void sub_001333C0_gen(void);
void sub_001333C0(void) { sub_001333C0_gen(); }
extern void sub_00133520_gen(void);
void sub_00133520(void) { sub_00133520_gen(); }
extern void sub_001336D0_gen(void);
void sub_001336D0(void) { sub_001336D0_gen(); }
extern void sub_00133760_gen(void);
void sub_00133760(void) { sub_00133760_gen(); }
extern void sub_00133790_gen(void);
void sub_00133790(void) { sub_00133790_gen(); }
extern void sub_001337D0_gen(void);
void sub_001337D0(void) { sub_001337D0_gen(); }
extern void sub_00133890_gen(void);
void sub_00133890(void) { sub_00133890_gen(); }
extern void sub_00133A30_gen(void);
void sub_00133A30(void) { sub_00133A30_gen(); }
extern void sub_00133A80_gen(void);
void sub_00133A80(void) { sub_00133A80_gen(); }
extern void sub_00133AD0_gen(void);
void sub_00133AD0(void) { sub_00133AD0_gen(); }
extern void sub_00133CD0_gen(void);
void sub_00133CD0(void) { sub_00133CD0_gen(); }
extern void sub_00134270_gen(void);
void sub_00134270(void) { sub_00134270_gen(); }
extern void sub_00134D70_gen(void);
void sub_00134D70(void) { sub_00134D70_gen(); }
extern void sub_00135050_gen(void);
void sub_00135050(void) { sub_00135050_gen(); }
extern void sub_00135760_gen(void);
void sub_00135760(void) { sub_00135760_gen(); }
extern void sub_001357D0_gen(void);
void sub_001357D0(void) { sub_001357D0_gen(); }
extern void sub_00135920_gen(void);
void sub_00135920(void) { sub_00135920_gen(); }
extern void sub_001359D0_gen(void);
void sub_001359D0(void) { sub_001359D0_gen(); }
extern void sub_00135B10_gen(void);
void sub_00135B10(void) { sub_00135B10_gen(); }
extern void sub_00135C90_gen(void);
void sub_00135C90(void) { sub_00135C90_gen(); }
extern void sub_00135CA0_gen(void);
void sub_00135CA0(void) { sub_00135CA0_gen(); }
extern void sub_00135CF0_gen(void);
void sub_00135CF0(void) { sub_00135CF0_gen(); }
extern void sub_00135D10_gen(void);
void sub_00135D10(void) { sub_00135D10_gen(); }
extern void sub_00135E60_gen(void);
void sub_00135E60(void) { sub_00135E60_gen(); }
extern void sub_00135FC0_gen(void);
void sub_00135FC0(void) { sub_00135FC0_gen(); }
extern void sub_00136100_gen(void);
void sub_00136100(void) { sub_00136100_gen(); }
extern void sub_001361A0_gen(void);
void sub_001361A0(void) { sub_001361A0_gen(); }
extern void sub_00136400_gen(void);
void sub_00136400(void) { sub_00136400_gen(); }
extern void sub_00136440_gen(void);
void sub_00136440(void) { sub_00136440_gen(); }
extern void sub_001364A0_gen(void);
void sub_001364A0(void) { sub_001364A0_gen(); }
extern void sub_001364E0_gen(void);
void sub_001364E0(void) { sub_001364E0_gen(); }

extern void sub_001387A0_gen(void);
void sub_001387A0(void) { sub_001387A0_gen(); }
extern void sub_00144641_gen(void);
void sub_00144641(void) { sub_00144641_gen(); }
extern void sub_00144657_gen(void);
void sub_00144657(void) { sub_00144657_gen(); }
extern void sub_00144DAD_gen(void);
void sub_00144DAD(void) { sub_00144DAD_gen(); }
extern void sub_00144DF4_gen(void);
void sub_00144DF4(void) { sub_00144DF4_gen(); }
extern void sub_00144E42_gen(void);
void sub_00144E42(void) { sub_00144E42_gen(); }
extern void sub_00144EA9_gen(void);
void sub_00144EA9(void) { sub_00144EA9_gen(); }
extern void sub_00144EF6_gen(void);
void sub_00144EF6(void) { sub_00144EF6_gen(); }
extern void sub_00144F41_gen(void);
void sub_00144F41(void) { sub_00144F41_gen(); }
extern void sub_00144F92_gen(void);
void sub_00144F92(void) { sub_00144F92_gen(); }
extern void sub_00145009_gen(void);
void sub_00145009(void) { sub_00145009_gen(); }
extern void sub_0014505A_gen(void);
void sub_0014505A(void) { sub_0014505A_gen(); }
extern void sub_00145210_gen(void);
void sub_00145210(void) { sub_00145210_gen(); }
extern void sub_00145237_gen(void);
void sub_00145237(void) { sub_00145237_gen(); }
extern void sub_0014524F_gen(void);
void sub_0014524F(void) { sub_0014524F_gen(); }
extern void sub_0014526B_gen(void);
void sub_0014526B(void) { sub_0014526B_gen(); }
extern void sub_00145287_gen(void);
void sub_00145287(void) { sub_00145287_gen(); }
extern void sub_001452A3_gen(void);
void sub_001452A3(void) { sub_001452A3_gen(); }
extern void sub_001452BF_gen(void);
void sub_001452BF(void) { sub_001452BF_gen(); }
extern void sub_001452E3_gen(void);
void sub_001452E3(void) { sub_001452E3_gen(); }
extern void sub_001452FB_gen(void);
void sub_001452FB(void) { sub_001452FB_gen(); }
extern void sub_0014531B_gen(void);
void sub_0014531B(void) { sub_0014531B_gen(); }
extern void sub_00145337_gen(void);
void sub_00145337(void) { sub_00145337_gen(); }
extern void sub_00145357_gen(void);
void sub_00145357(void) { sub_00145357_gen(); }
extern void sub_00145373_gen(void);
void sub_00145373(void) { sub_00145373_gen(); }
extern void sub_00145378_gen(void);
void sub_00145378(void) { sub_00145378_gen(); }
extern void sub_00145390_gen(void);
void sub_00145390(void) { sub_00145390_gen(); }
extern void sub_0014569F_gen(void);
void sub_0014569F(void) { sub_0014569F_gen(); }
extern void sub_00145C3F_gen(void);
void sub_00145C3F(void) { sub_00145C3F_gen(); }
extern void sub_00145C5F_gen(void);
void sub_00145C5F(void) { sub_00145C5F_gen(); }
extern void sub_00145F75_gen(void);
void sub_00145F75(void) { sub_00145F75_gen(); }
extern void sub_0014613F_gen(void);
void sub_0014613F(void) { sub_0014613F_gen(); }
extern void sub_00146186_gen(void);
void sub_00146186(void) { sub_00146186_gen(); }
extern void sub_001461DD_gen(void);
void sub_001461DD(void) { sub_001461DD_gen(); }
extern void sub_0014ED3D_gen(void);
void sub_0014ED3D(void) { sub_0014ED3D_gen(); }
/* Direct XAPI controller HLE -> Rust hp2-input (gilrs + winit kbm). */
#include <pthread.h>
#include <unistd.h>
#define HP2_XPP_GAMEPAD_TYPE 0x00176294u
#define HP2_XPP_MU_TYPE      0x00176340u
#define HP2_PAD_HANDLE_BASE  0x5ADE0010u

extern int hp2_input_get_state(uint32_t port, void *pState);
extern int hp2_input_is_connected(uint32_t port);

static struct { int used; uint32_t port; } s_pad_h[32];

static void *hp2_pad_insert_thread(void *arg) {
    (void)arg;
    /* HP2 registers its per-port connected flag only on insertion after XInitDevices. */
    usleep(250 * 1000);
    if (hp2_input_is_connected(0)) {
        uint32_t *cur = (uint32_t *)((uintptr_t)g_xbox_mem_offset + HP2_XPP_GAMEPAD_TYPE);
        cur[0] = 1u; /* Current connected: port 0 */
        cur[1] = 1u; /* Change mask: port 0 inserted */
        fprintf(stderr, "[INPUT] port 0 announced to HP2 (XPP insertion)\n");
    }
    return NULL;
}

extern void sub_00176729_gen(void);
void sub_00176729(void) { /* XInitDevices: run XDK init, then announce port 0 via XPP */
    static int started;
    fprintf(stderr, "[XAPI] XInitDevices (delegating to gen)\n");
    sub_00176729_gen();
    if (!started) {
        started = 1;
        pthread_t th;
        if (pthread_create(&th, NULL, hp2_pad_insert_thread, NULL) == 0)
            pthread_detach(th);
    }
}

void sub_001771FB(void) { /* XInputOpen */
    extern RECOMP_TLS uint32_t g_eax, g_esp;
    uint32_t type = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 4);
    uint32_t port = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 8);
    g_eax = 0;
    if (type == HP2_XPP_GAMEPAD_TYPE && port < 4) {
        for (int i = 0; i < 32; i++) {
            if (!s_pad_h[i].used) {
                s_pad_h[i].used = 1;
                s_pad_h[i].port = port;
                g_eax = HP2_PAD_HANDLE_BASE + 16u * (uint32_t)i;
                break;
            }
        }
    }
    fprintf(stderr, "[XAPI] XInputOpen(type=0x%08X, port=%u) -> 0x%08X\n", type, port, g_eax);
    g_esp += 20;
}

void sub_00177251(void) { /* XInputClose */
    extern RECOMP_TLS uint32_t g_esp;
    uint32_t h = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 4);
    if (h >= HP2_PAD_HANDLE_BASE) {
        uint32_t idx = (h - HP2_PAD_HANDLE_BASE) / 16u;
        if (idx < 32) s_pad_h[idx].used = 0;
    }
    g_esp += 8;
}

void sub_0017725D(void) { /* XInputGetCapabilities */
    extern RECOMP_TLS uint32_t g_eax, g_esp;
    uint32_t h = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 4);
    uint32_t caps = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 8);
    uint32_t idx = (h >= HP2_PAD_HANDLE_BASE) ? (h - HP2_PAD_HANDLE_BASE) / 16u : 99u;
    if (idx >= 32 || !s_pad_h[idx].used) {
        g_eax = 6; /* ERROR_INVALID_HANDLE */
    } else if (!hp2_input_is_connected(s_pad_h[idx].port)) {
        g_eax = 1167; /* ERROR_DEVICE_NOT_CONNECTED */
    } else {
        uint8_t *c = (uint8_t *)((uintptr_t)g_xbox_mem_offset + caps);
        memset(c, 0, 26);
        c[0] = 1; /* XINPUT_DEVSUBTYPE_GC_GAMEPAD */
        c[4] = 0xFF;
        for (int i = 0; i < 8; i++) c[6 + i] = 0xFF;
        for (int i = 0; i < 4; i++) { c[14 + 2 * i] = 0xFF; c[15 + 2 * i] = 0xFF; }
        c[22] = c[23] = c[24] = c[25] = 0xFF;
        g_eax = 0;
    }
    g_esp += 12;
}

void sub_0017743B(void) { /* XInputGetState */
    extern RECOMP_TLS uint32_t g_eax, g_esp;
    uint32_t h = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 4);
    uint32_t st = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 8);
    uint32_t idx = (h >= HP2_PAD_HANDLE_BASE) ? (h - HP2_PAD_HANDLE_BASE) / 16u : 99u;
    if (idx >= 32 || !s_pad_h[idx].used || !st) {
        g_eax = 6;
    } else {
        uint8_t *dst = (uint8_t *)((uintptr_t)g_xbox_mem_offset + st);
        g_eax = (hp2_input_get_state(s_pad_h[idx].port, dst) == 0) ? 0 : 1167;
    }
    g_esp += 12;
}
extern void sub_00177501_gen(void);
void sub_00177501(void) { sub_00177501_gen(); }
extern void sub_00177523_gen(void);
void sub_00177523(void) { sub_00177523_gen(); }
void *recomp_lookup_manual(uint32_t va) { (void)va; return (void*)0; }
void recomp_icall_fail_log(uint32_t target, uint32_t caller) { (void)target; (void)caller; }

/* Runtime diagnostic hooks (from port/src/recomp_manual.c) */
#include <stdio.h>
void recomp_icall_not_code_log(uint32_t va) {
    static unsigned seen;
    if (seen < 20) {
        fprintf(stderr, "[ICALL] non-code target 0x%08X\n", va);
        seen++;
    }
}
void recomp_unimpl(const char *text, uint32_t va) {
    static unsigned seen;
    if (seen < 20) {
        fprintf(stderr, "[UNIMPL] 0x%08X: %s\n", va, text ? text : "");
        seen++;
    }
}

/* Excluded HP2 override entry points (initial Linux stubs before full HLE port) */
void sub_000387F0(void) {}
extern void xbox_GuestSetEvent(uint32_t handle);
void sub_001774A7(void) { /* XInputSetState */
    extern RECOMP_TLS uint32_t g_eax, g_esp;
    uint32_t fb = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + g_esp + 8);
    if (fb) {
        uint32_t ev = *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + fb + 4);
        *(volatile uint32_t *)((uintptr_t)g_xbox_mem_offset + fb) = 0; /* ERROR_SUCCESS */
        if (ev) xbox_GuestSetEvent(ev);
    }
    g_eax = 997; /* ERROR_IO_PENDING */
    g_esp += 12;
}

/* Optional HP2 gameplay patch hooks (default = original Xbox behavior) */
int hpcos_AllRooms(void) { return 0; }
int hpcos_GroundsWarps(void) { return 0; }
void hpcos_CollisionHit(uint32_t q, uint32_t o, uint32_t strip) { (void)q; (void)o; (void)strip; }
int hpcos_GroundsPromptOpen(uint32_t dest) { (void)dest; return 0; }
int hpcos_GroundsWarpAllowed(uint32_t dest) { (void)dest; return 1; }
uint32_t hpcos_GroundsArea(void) { return 0; }
int hpcos_BroomLandHere(void) { return 0; }
int hpcos_NightGrounds(void) { return 0; }

/* Initialize thread-local guest stack pointer (must run on the guest thread). */
#include "kernel/xbox_memory_layout.h"
extern RECOMP_TLS uint32_t g_esp;
void hp2_init_guest_stack(void) {
    g_esp = XBOX_STACK_TOP;
}
