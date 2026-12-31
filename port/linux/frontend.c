/**
 * The game's title and pause menus under the Rust menu.
 *
 * The addresses and the way in are port/src/hle_frontend.c's, which draws the port's extra rows with the game's font.
 * Here the Rust menu is drawn over the title instead: the title's own rows are not drawn and get no presses, and what
 * the player picks comes back as a command that puts the game's cursor on the row and presses A for one frame, so New
 * Game, Continue and Options run the game's own code. The pages those lead to (saves, options, questions) run as they
 * are too, and hand the text they draw to the Rust menu, which shows it in their place. RECOMP_NATIVE_MENU=0 leaves the title as it was.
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
    kLanguages = 0xA, kLangRows = 0x546F38, kLangCount = 0x546F80, kLangTable = 0x20F348,  /* the screen of the flags */
    kLettering = 0x5471F8,  /* the font of the titles; the rows' is 0x540128 */
    /* the green bar: started, all there is to load, the width it goes to, its width and its width when done */
    kLoadStarted = 0x52FF1C, kLoadTotal = 0x52FF20, kLoadTarget = 0x52FF24, kLoadBar = 0x52FF28,
    kLoadBarFull = 0x1851FC, kLoadEase = 0x17E418,
};

extern void sub_000FFE60_gen(void);
extern void sub_00033D40_gen(void);
extern void sub_0004E540_gen(void);
extern void sub_0004E9B0_gen(void);
extern void sub_0004EC10_gen(void);
extern void sub_0004EFA0_gen(void);
extern void sub_0004B090_gen(void);
extern void sub_0004B290_gen(void);
extern void sub_0004DCA0_gen(void);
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

static int g_reading;  /* a page of the game's is drawing itself for the Rust menu */

int hp2_text_hidden(void) { return g_hide_text; }

/* a line of text at the font's pen, given to the page being read (hud.c) */
int hp2_reading_page(void)
{
    if (!g_reading) return 0;
    uint32_t font = g_ecx, n = ARG(1);
    hp2_page_text((font == kLettering ? HP2_TEXT_LETTERING : 0) | (MEMF(font + 0x98) < 0.75f ? HP2_TEXT_SMALL : 0) |
                      (n ? HP2_TEXT_CENTRED : 0),
                  (int)MEMF(font + 0xA4), (const uint16_t *)XBOX_PTR(ARG(0)), (int)n);
    return 1;
}

/* one frame of A on pad 0 as a new press, whatever the pad says; put back by the caller */
static void press_a(uint32_t *now, uint32_t *was)
{
    *now = MEM32(kPads), *was = MEM32(kPads + 4);
    MEM32(kPads) = kBtnA;
    MEM32(kPads + 4) = 0;
}

static void read_flags(void);

/* the front end's message handler */
void sub_000FFE60(void)
{
    if (ARG(0) != kMsgFrame || MEM16(kFrontState) != 4 || MEM16(kScreen) != kTitleMenu ||
        !hp2_setting(HP2_SET_NATIVE_MENU)) {
        int page = ARG(0) == kMsgFrame && MEM16(kFrontState) == 4 && (int16_t)MEM16(kScreen) > kTitleMenu &&
                   hp2_setting(HP2_SET_NATIVE_MENU);
        int row = page ? hp2_page_row() : -1;
        if (row >= 0) MEM32(kRow) = (uint32_t)row;
        if (page) hp2_page_begin(HP2_PAGE_TITLE);
        g_reading = page;
        sub_000FFE60_gen();
        g_reading = 0;
        if (page) read_flags(), hp2_page_end((int)MEM32(kRow));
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

/* the languages the flags on the screen stand for, in their order */
static void read_flags(void)
{
    uint32_t languages[6], n = MEM32(kLangCount);
    if (MEM16(kScreen) != kLanguages || !n || n > 6) return;
    for (uint32_t i = 0; i < n; i++) languages[i] = MEM32(kLangTable + 12 * MEM32(kLangRows + 4 * i));
    hp2_page_flags(languages, (int)n);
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
    static int quitting;
    int cmd = 0;
    if (quitting && MEM32(kPausePage) == 0 && MEM32(kPauseSub) == 1) {  /* "Are you sure?": the Rust menu asked it */
        uint32_t now, was;
        quitting = 0;
        press_a(&now, &was);
        sub_0004E540_gen();
        MEM32(kPads) = now, MEM32(kPads + 4) = was;
        return;
    }
    if (pause_rows_up()) {
        hp2_screen_seen(HP2_SCREEN_PAUSE);
        cmd = hp2_menu_command(0);
    }
    if (!cmd) {
        sub_0004E540_gen();
        return;
    }
    uint32_t now, was;
    quitting = cmd == HP2_CMD_PAUSE_QUIT;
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

static void pause_page(void (*draw)(void))
{
    if (!hp2_setting(HP2_SET_NATIVE_MENU)) {
        draw();
        return;
    }
    int row = hp2_page_row();
    if (row >= 0) MEM32(kPauseRow) = (uint32_t)row;
    g_nv2a_hide_hud = 3;
    hp2_page_begin(HP2_PAGE_PAUSE);
    g_reading = 1;
    draw();
    g_reading = 0;
    hp2_page_end((int)MEM32(kPauseRow));
}

/* the pause menu's options, and the developers' level selector */
void sub_0004EC10(void) { pause_page(sub_0004EC10_gen); }
void sub_0004EFA0(void) { pause_page(sub_0004EFA0_gen); }

/* The loading screen's drawing (cdecl; what is left to load). The game's own picture is never drawn under the Rust one,
 * where it would show for the frames between the two: only its bar is worked out, as the game does it. */
void sub_0004B090(void)
{
    if (!hp2_setting(HP2_SET_NATIVE_MENU)) {
        sub_0004B090_gen();
        return;
    }
    float left = (float)(int32_t)ARG(0);
    if (!MEM32(kLoadStarted)) {
        MEM32(kLoadStarted) = 1;
        MEMF(kLoadTotal) = left;
    }
    float total = MEMF(kLoadTotal), full = MEMF(kLoadBarFull);
    float width = total > 0.0f ? (total - left) * full / total : full;
    MEMF(kLoadTarget) = width;
    MEMF(kLoadBar) += (width - MEMF(kLoadBar)) * MEMF(kLoadEase);
    hp2_loading(MEMF(kLoadBar) / full);
    g_esp += 4;
}

/* the messages about saving between the levels ("Would you like to save?"), which the game writes on black */
void sub_0004DCA0(void)
{
    if (!hp2_setting(HP2_SET_NATIVE_MENU)) {
        sub_0004DCA0_gen();
        return;
    }
    hp2_page_begin(HP2_PAGE_NOTICE);
    g_reading = 1;
    sub_0004DCA0_gen();
    g_reading = 0;
    hp2_page_end(0);
}

/* One frame of the level's life (this = the level; its step at +0x20): 2 loads, 4 and 5 run the game, and the steps
 * between them show nothing at all. The Rust loading screen stays over those. */
void sub_0004B290(void)
{
    static int loading;
    uint32_t step = MEM32(g_ecx + 0x20);
    if (step == 2) loading = 60;  /* frames: a step that waits for more than its turn is not the loading any more */
    else if (step == 4 || step == 5) loading = 0;
    else if (loading > 0 && --loading && hp2_setting(HP2_SET_NATIVE_MENU)) hp2_loading(1.0f);
    sub_0004B290_gen();
}
