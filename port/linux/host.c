/**
 * The parts of the Windows port's app and HLE files that port/src's overrides call, for the Linux/Rust host.
 *
 * The settings come from the Rust side (hp2_setting); hpcos_InGameView, hpcos_WideAspectTick and Harry's update hook
 * follow port/src/hle_video.c and hle_trainer.c, whose files also carry the D3D12 renderer's overlay and the trainer.
 */
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <windows.h>

#define RECOMP_GENERATED_CODE
#include "recomp/gen/recomp_types.h"
#include "input/xinput_xbox.h"
#include "host.h"

#define ASPECT_NUM   0x0050C2B8u
#define ASPECT_DEN   0x0050C2BCu
#define FRUSTUM      0x0050C1D4u
#define PLAYER       0x00530408u

int app_CutsceneSkip(void) { return hp2_setting(HP2_SET_CUTSCENE_SKIP); }
int app_MoveMode(void) { return hp2_setting(HP2_SET_MOVE_MODE); }
int app_DrawAll(void) { return 1; }        /* the Windows port's default: objects at the edges of a wide view stay */
int app_BroomLandFlat(void) { return 0; }  /* the Windows port's default */
/* The console's path warps. The Windows port turns them off by default, but only together with hle_trainer.c's area,
 * border and lake handling, which is not linked here: off alone, every area switch on the grounds went to area 0. */
int app_GroundsWarps(void) { return 1; }

float hp2_aspect(void) { return (float)hp2_setting(HP2_SET_ASPECT_MILLI) / 1000.0f; }
int hpcos_Widescreen(void) { return hp2_aspect() > 1.5f; }
uint32_t hpcos_FovPercent(void) { return (uint32_t)hp2_setting(HP2_SET_FOV); }

/* debug capture (F8/F12 in the Windows renderer) */
volatile uint32_t hpcos_draw_seq;
void hpcos_RequestCapture(void) {}
int hpcos_HudTracing(void) { return 0; }
void hpcos_GeoOpened(const char *name) { (void)name; }

/* tools/patch_gen.py's calls into hle_trainer.c, as they answer with the path warps on */
void hpcos_CollisionHit(uint32_t q, uint32_t o, uint32_t strip) { (void)q; (void)o; (void)strip; }
int hpcos_GroundsPromptOpen(uint32_t dest) { (void)dest; return 1; }
int hpcos_GroundsWarpAllowed(uint32_t dest) { (void)dest; return 1; }
uint32_t hpcos_GroundsArea(void) { return 0xD; }
int hpcos_BroomLandHere(void) { return 0; }
int hpcos_NightGrounds(void) { return 0; }

static volatile DWORD g_harry_ms;

static int four_three(void)
{
    float num = MEMF(ASPECT_NUM), den = MEMF(ASPECT_DEN), r = den != 0.0f ? num / den : 0.0f;
    return fabsf(r - 4.0f / 3.0f) < 0.01f;
}

int hpcos_InGameView(void)
{
    if (GetTickCount() - g_harry_ms > 150) return 0;
    return !hpcos_Widescreen() || !four_three();
}

/* the inventory and the wizard cards leave the camera at 4:3; see hle_video.c's hpcos_WideAspectTick */
static void wide_aspect_tick(void)
{
    static DWORD since, last;
    DWORD now = GetTickCount();
    g_harry_ms = now;
    if (!hpcos_Widescreen()) return;
    int narrow = four_three(), resumed = last && now - last >= 150;
    if (!narrow || now - last > 100) since = now;
    last = now;
    if (!narrow || (!resumed && now - since < 500)) return;
    float wide = hp2_aspect(), side = atanf(tanf(fabsf(MEMF(FRUSTUM + 8))) * wide);
    MEMF(ASPECT_NUM) = wide;
    MEMF(ASPECT_DEN) = 1.0f;
    MEMF(FRUSTUM) = -side;
    MEMF(FRUSTUM + 4) = side;
}

/* a camera made ready (this = camera): the inventory's, the book's. The title says 4 by 3, which came out stretched;
 * the picture's own shape shows more at the sides instead. Its caller works the frustum out from it. */
extern void sub_00028060_gen(void);
void sub_00028060(void)
{
    uint32_t cam = g_ecx;
    sub_00028060_gen();
    if (!hpcos_Widescreen()) return;
    MEMF(cam + (ASPECT_NUM - FRUSTUM)) = hp2_aspect();
    MEMF(cam + (ASPECT_DEN - FRUSTUM)) = 1.0f;
}

/* where a thing in the inventory stands on the screen (out, in, width, height of what is written there): over the
 * whole wide picture now, while what is written there is narrowed about the middle to keep its shape */
extern void sub_000A98F0_gen(void);
void sub_000A98F0(void)
{
    uint32_t out = MEM32(g_esp + 4), in = MEM32(g_esp + 8);
    float half = (float)((int32_t)MEM32(g_esp + 12) / 2);
    sub_000A98F0_gen();
    if (out && in && hpcos_Widescreen())
        MEMF(out) = 320.0f + (MEMF(out) + half - 320.0f) * hp2_aspect() * 0.75f - half;
}

/* a model put on a page of the inventory (out, x, y, z, ...). Spells, things and quests stand in the very plane of the
 * paper, and the chosen one turns about its middle: half of it went through the page. They stand clear of it now, by
 * half their width; the shades under them and the star about the chosen one stay on it. */
extern void sub_000A9630_gen(void);
void sub_000A9630(void)
{
    uint32_t from = MEM32(g_esp);
    if (from == 0x000A549Fu || from == 0x000A5618u || from == 0x000A6E3Bu) {
        /* nearer the camera, which looks at (0, 2.65) from 7.7 away, and as much nearer its axis: the same on the screen */
        const float nearer = 0.45f, k = 1.0f - nearer / 7.7f;
        MEMF(g_esp + 8) *= k;
        MEMF(g_esp + 12) = 2.65f + (MEMF(g_esp + 12) - 2.65f) * k;
        MEMF(g_esp + 16) -= nearer;
    }
    sub_000A9630_gen();
}

/* Harry's update, once a frame while the game itself runs */
extern void sub_00053710_gen(void);
void sub_00053710(void)
{
    uint32_t ent = MEM32(g_esp + 4);
    if (ent && ent == MEM32(PLAYER)) {
        wide_aspect_tick();
        if (MEM32(0x50C2E4) != 7)  /* the camera mode of a cutscene, as in hle_skip.c */
            hp2_screen_seen(HP2_SCREEN_GAME);
    }
    sub_00053710_gen();
}

/* A gnome in Harry's hands spins from a fresh press of A with Harry at a stand, and nothing says so but "hold A": held
 * since the gnome was taken, or with a movement key down, it did nothing until the gnome bit and got loose. Here holding
 * it is enough: Harry stops, and the press is made anew */
static void spin_while_held(XBOX_GAMEPAD *g)
{
    enum { kState = 0x530298, kCarried = 0x5302E4, kPickingUp = 0x39, kSpinning = 0x3A };
    uint32_t it = MEM32(kCarried), type = it ? MEM32(it + 0xC4) : 0;
    int state = MEM16(kState);
    static int asked;
    if ((type != 0x500000C5u && type != 0x500001D1u) || state == kPickingUp || g->bAnalogButtons[0] <= 30) {
        asked = 0;
        return;
    }
    g->sThumbLX = g->sThumbLY = 0;
    if (state != kSpinning && ++asked % 8 == 1) g->bAnalogButtons[0] = 0;
}

/* what the game reads from port 0, after the host's mapping: hle_input.c's fixes, and the hold that skips a cutscene */
extern void hpcos_SkipPad(const XBOX_GAMEPAD *g);
extern int hpcos_FastForward(void);
extern volatile LONG g_xbox_host_speed;
void hp2_pad_fixups(void *gamepad)
{
    XBOX_GAMEPAD *g = gamepad;
    static int casting, held_at_start;
    hp2_spell_keys(g);
    spin_while_held(g);
    hpcos_SkipPad(g);
    InterlockedExchange(&g_xbox_host_speed, hpcos_FastForward());

    /* L pressed during Alohomora's cast moved the spell's light (hle_input.c) */
    int now = MEM32(0x530354) == 0x001ECEBCu;
    if (now && !casting) held_at_start = g->bAnalogButtons[6] > 30;
    casting = now;
    if (casting && !held_at_start) g->bAnalogButtons[6] = 0;

    /* the keyboard's slow walk: a gait the game leaves only by stopping (hle_input.c, move_slow_walk) */
    uint32_t ent = MEM32(PLAYER), mv = ent ? MEM32(ent + 0xBC) : 0;
    if (mv && hp2_setting(HP2_SET_KBM_ACTIVE) && app_MoveMode() == 0 && MEM16(0x530298) == 3 && MEM8(mv + 0x14A) == 1) {
        float speed = MEMF(mv + 0x10C);
        if (speed > 0.0f && speed < 0.04f) MEM8(mv + 0x14A) = 2;
    }
}
