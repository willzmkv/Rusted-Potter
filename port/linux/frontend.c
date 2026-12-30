/**
 * The game's title and pause menus under the Rust menu.
 *
 * The addresses and the way in are port/src/hle_frontend.c's, which draws the port's extra rows with the game's font.
 * Here the Rust menu is drawn over the title instead: the title's own rows are not drawn and get no presses, and what
 * the player picks comes back as a command that puts the game's cursor on the row and presses A for one frame, so New
 * Game, Continue and Options run the game's own code. RECOMP_NATIVE_MENU=0 leaves the title as it was.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

#define RECOMP_GENERATED_CODE
#include "recomp/gen/recomp_types.h"
#include "host.h"

#define ARG(i) MEM32(g_esp + 4 + 4 * (i))

enum {
    kMsgFrame = 0x21000004, kFrontState = 0x527B9E, kScreen = 0x527B9C, kTitleMenu = 4, kRow = 0x546F7C,
    kFlags = 0x547030, kHasSave = 0x10, kIdleFrames = 0x546E80, kPads = 0x51E0AC, kPadStride = 0x38,
    kBtnA = 0x40000, kMenuKeys = 0x000003 | 0x300000 | 0x40400 | 0x80800,
    kPausePage = 0x52FF40, kPauseSub = 0x52FF44, kPauseRow = 0x52FF48, kPauseOpts = 0x527F26,
};

extern void sub_000FFE60_gen(void);
extern void sub_00033D40_gen(void);
extern void sub_0004E540_gen(void);
extern void sub_0004E9B0_gen(void);
uint32_t xbox_HeapAlloc(uint32_t size, uint32_t alignment);

extern volatile int32_t g_nv2a_hide_hud;  /* src/kernel/nv2a_pb_exec.c */

static int g_hide_text;

static uint32_t empty_text(void)
{
    static uint32_t va;
    if (!va && (va = xbox_HeapAlloc(16, 16))) MEM32(va) = 0;
    return va;
}

/* text draw (this = font; x, y, text) */
void sub_00033D40(void)
{
    if (g_hide_text && empty_text()) ARG(2) = empty_text();
    sub_00033D40_gen();
}

/* one frame of A on pad 0 as a new press, whatever the pad says; put back by the caller */
static void press_a(uint32_t *now, uint32_t *was)
{
    *now = MEM32(kPads), *was = MEM32(kPads + 4);
    MEM32(kPads) = kBtnA;
    MEM32(kPads + 4) = 0;
}

/* the front end's message handler */
void sub_000FFE60(void)
{
    if (ARG(0) != kMsgFrame || MEM16(kFrontState) != 4 || MEM16(kScreen) != kTitleMenu ||
        !hp2_setting(HP2_SET_NATIVE_MENU)) {
        sub_000FFE60_gen();
        return;
    }
    uint32_t now[4], was[4];
    hp2_screen_seen(HP2_SCREEN_TITLE | ((MEM8(kFlags) & kHasSave) ? HP2_SCREEN_TITLE_SAVE : 0));
    for (int i = 0; i < 4; i++) {
        uint32_t p = kPads + kPadStride * (uint32_t)i;
        now[i] = MEM32(p), was[i] = MEM32(p + 4);
        MEM32(p) &= ~(uint32_t)kMenuKeys;
    }
    /* The title counts down to its demo movie when nothing is pressed; it cannot see the player in the menu over it. */
    if ((int32_t)MEM32(kIdleFrames) > 0) MEM32(kIdleFrames)++;
    int cmd = hp2_menu_command(1);
    if (cmd) {
        uint32_t a, b;
        MEM32(kRow) = (uint32_t)(cmd - HP2_CMD_NEW_GAME);
        press_a(&a, &b);
        fprintf(stderr, "[MENU] title row %d chosen from the native menu\n", cmd - HP2_CMD_NEW_GAME);
    }
    g_hide_text = 1;
    sub_000FFE60_gen();
    g_hide_text = 0;
    for (int i = 0; i < 4; i++) {
        uint32_t p = kPads + kPadStride * (uint32_t)i;
        MEM32(p) = now[i], MEM32(p + 4) = was[i];
    }
}

static int pause_rows_up(void)
{
    return MEM32(kPausePage) == 0 && MEM32(kPauseSub) == 0 && hp2_setting(HP2_SET_NATIVE_MENU);
}

/* the pause menu's input step: rows Resume, Quit Game, Options. Its question and its pages stay the game's own */
void sub_0004E540(void)
{
    static int level_select = -1;
    if (level_select < 0) {
        const char *e = getenv("RECOMP_LEVEL_SELECT");  /* the developers' Level Selector row, as in hle_frontend.c */
        level_select = e && *e == '1';
    }
    if (level_select) MEM16(kPauseOpts) |= 0x200;
    int cmd = 0;
    if (pause_rows_up()) {
        hp2_screen_seen(HP2_SCREEN_PAUSE);
        cmd = hp2_menu_command(0);
    }
    if (!cmd) {
        sub_0004E540_gen();
        return;
    }
    uint32_t now, was;
    MEM32(kPauseRow) = (uint32_t)(cmd - HP2_CMD_PAUSE_RESUME);
    press_a(&now, &was);
    fprintf(stderr, "[MENU] pause row %u chosen from the native menu\n", MEM32(kPauseRow));
    sub_0004E540_gen();
    MEM32(kPads) = now, MEM32(kPads + 4) = was;
}

/* the pause menu's drawing */
void sub_0004E9B0(void)
{
    if (pause_rows_up()) {
        g_nv2a_hide_hud = 3;  /* the scene alone behind the menu */
        g_esp += 4;  /* the drawing's ret */
        return;
    }
    sub_0004E9B0_gen();
}
