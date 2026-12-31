/**
 * Spells with the mouse: a key chooses one, the left button casts it.
 *
 * On the pad a spell is given to B, X or Y in the inventory, and that button casts it. Here every spell Harry knows has
 * a number key. Choosing one puts it on a button if it is on none, and the mouse's button presses that button, so the
 * casting itself, its rules and its pictures stay the game's. The pad and the inventory work as before.
 *
 * It also tells the Rust host what is on the buttons, for the HUD drawn there.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <windows.h>

#include "input/xinput_xbox.h"

#define RECOMP_GENERATED_CODE
#include "recomp/gen/recomp_types.h"
#include "host.h"

extern void sub_00043960_gen(void);

enum {
    kSlots = 0x527EFC,      /* s16[3]: what B, Y and X do; -1 nothing */
    kBroomSlots = 0x527F02, /* the same while on the broom */
    kMode = 0x53032C, kOnBroom = 2,
    kKnown = 0x527F0C,      /* bit n: spell n is learnt */
    kPellets = 0x527E08, kBalloons = 0x527EDA,  /* u16 counts */
    kIdPellets = 0x1001, kIdBalloons = 0x1003,
    kSlotMasks = 0x1E8C10,  /* u32[3]: the pad bits of the slots' buttons */
};

/* the number keys' order, which is the inventory's: Flipendo, Lumos, Diffindo, Expelliarmus, Skurge, Avifors,
 * Incendio, Alohomora, and the two things Harry throws. Keep in step with hp2-ui's hud.rs. */
static const uint16_t k_things[HP2_THINGS] = {0, 2, 1, 0xE, 0x17, 4, 0x16, 0x14, kIdPellets, kIdBalloons};

/* HP2_ALL_SPELLS=1: everything at hand from the start, to test the keys and the HUD without playing up to it */
static void give_all(void)
{
    static int all = -1;
    if (all < 0) all = getenv("HP2_ALL_SPELLS") != NULL;
    if (!all) return;
    for (int n = 0; k_things[n] != kIdPellets; n++) MEM32(kKnown) |= 1u << k_things[n];
    if (!MEM16(kPellets)) MEM16(kPellets) = 9;
    if (!MEM16(kBalloons)) MEM16(kBalloons) = 5;
}

/* HP2_LEVEL=level,start[,day]: there as soon as Harry is anywhere, as the developers' level selector goes (0x4F269).
 * The day is the story's (6, 8 and 10 have a match with 3,0) */
static void go_to_level(void)
{
    enum { kHarry = 0x530408, kNextLevel = 0x527B94, kNextStart = 0x527DFC, kDay = 0x527B7C };
    static int waits = 60;
    const char *at = waits ? getenv("HP2_LEVEL") : NULL;
    int level, start, day = -1;
    if (!at) waits = 0;
    if (!waits || !MEM32(kHarry) || --waits) return;
    if (sscanf(at, "%i,%i,%i", &level, &start, &day) < 2) return;
    MEM16(kNextLevel) = (uint16_t)level, MEM16(kNextStart) = (uint16_t)start;
    if (day >= 0) MEM32(kDay) = (uint32_t)day;
}

static int owned(int n)
{
    uint16_t id = k_things[n];
    if (id == kIdPellets) return MEM16(kPellets) > 0;
    if (id == kIdBalloons) return MEM16(kBalloons) > 0;
    return (MEM32(kKnown) >> id) & 1;
}

static int slot_of(uint16_t id)
{
    for (int i = 0; i < 3; i++)
        if (MEM16(kSlots + 2 * i) == id) return i;
    return -1;
}

/* the button that casts `id`, given one if it has none: a free one, or else the one the last spell chosen here took,
 * never Flipendo's */
static int slot_for(uint16_t id)
{
    static int taken = 1;
    int at = slot_of(id);
    if (at >= 0) return at;
    for (at = 0; at < 3; at++)
        if (MEM16(kSlots + 2 * at) == 0xFFFF) break;
    if (at == 3) at = MEM16(kSlots + 2 * taken) == 0 ? 3 - taken : taken;
    taken = at ? at : taken;
    MEM16(kSlots + 2 * at) = id;
    return at;
}

/* analog buttons in XINPUT order: A B X Y black white L R */
static int button_of(int slot)
{
    switch (MEM32(kSlotMasks + 4 * slot)) {
        case 0x80000: return 1;
        case 0x10000: return 2;
        default: return 3;
    }
}

static int g_chosen;  /* index in k_things */

int hp2_chosen_spell(void) { return g_chosen; }

uint32_t hp2_owned_things(void)
{
    uint32_t bits = 0;
    for (int n = 0; n < HP2_THINGS; n++) bits |= (uint32_t)owned(n) << n;
    return bits;
}

void hp2_spell_keys(void *gamepad)
{
    static int held = -1;  /* the button the mouse holds down: it stays the same until the mouse lets go */
    XBOX_GAMEPAD *g = gamepad;
    int pick = 0, cast = hp2_spell_input(&pick);
    give_all();
    go_to_level();
    if (!cast) held = -1;
    if (held < 0) {
        if (pick > 0 && pick <= HP2_THINGS && owned(pick - 1)) g_chosen = pick - 1;
        for (int step = pick < 0 ? (pick == -1 ? 1 : HP2_THINGS - 1) : 0, i = 0; step && i < HP2_THINGS; i++) {
            g_chosen = (g_chosen + step) % HP2_THINGS;
            if (owned(g_chosen)) break;
        }
        if (!owned(g_chosen)) g_chosen = 0;  /* the last pellet is thrown */
        if (cast) {
            /* on the broom the game has its own three; the mouse has the first */
            int broom = MEM32(kMode) == kOnBroom;
            held = button_of(broom || !owned(g_chosen) ? 0 : slot_for(k_things[g_chosen]));
        }
    }
    if (held >= 0) g->bAnalogButtons[held] = 255;
}

/* A new movement begins (skeleton, share of the blend each frame, ...). The last pose is kept and fades out from 1. When
 * another movement began before that was over, the title turned the share round: 0.9 of the old pose became 0.1, and it
 * was gone in a frame. So after a spell, which goes by way of the ready stance to standing, Harry jumped. Here his old
 * pose goes on fading, or what he is seen doing by then is kept instead. */
void sub_00043960(void)
{
    enum { kHarry = 0x530408, kSkeleton = 0xB8, kFlags = 0x1C, kBlending = 1, kShare = 0xA0 };
    uint32_t harry = MEM32(kHarry), who = MEM32(g_esp + 0x14), skeleton = who ? MEM32(who + kSkeleton) : MEM32(g_esp + 4);
    if (harry && skeleton && skeleton == MEM32(harry + kSkeleton) && MEM32(skeleton + kFlags) & kBlending) {
        if (MEMF(skeleton + kShare) > 0.5f) {
            MEMF(skeleton + kShare) = 1.0f - MEMF(skeleton + kShare);
            if (MEMF(g_esp + 8) > 0.05f) MEMF(g_esp + 8) = 0.05f;  /* a quarter of a second, from a lunge to standing */
        }
        else MEM32(skeleton + kFlags) &= ~(uint32_t)kBlending;
    }
    sub_00043960_gen();
}
