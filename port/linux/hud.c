/**
 * The game's words and its button cluster, handed to the Rust host, which draws them in the window's own resolution.
 *
 * Every word ends in sub_00033870, a line of text at the font's pen, and there in sub_0001A360 (port/src/hle_hud.c),
 * one sprite a letter, already where it belongs on a wide screen. The letters' sprites are measured and moved off the
 * picture; the pen, the width and the breaking of lines stay the game's. RECOMP_NATIVE_MENU=0 leaves it all as it was.
 */
#include <stdint.h>
#include <string.h>

#define RECOMP_GENERATED_CODE
#include "recomp/gen/recomp_types.h"
#include "host.h"

#define ARG(i) MEM32(g_esp + 4 + 4 * (i))

enum {
    kColour = 0x78, kReady = 0x7C, kUpper = 0x88, kTilt = 0x9C,
    kShadow = 0xB8, kShadowColour = 0xC4, kOutline = 0xC8, kOutlineColour = 0xCC,
    kLettering = 0x5471F8, kBronze = 0x53DE60,  /* the two whose letters are coloured themselves: the menus', the pages' titles */
    kPoolBytes = 0x70, kVertexBytes = 0x1C, kVertexColour = 0x10,
};

extern void sub_00033060_gen(void);
extern void sub_00033870_gen(void);
int hp2_reading_page(void);  /* frontend.c: the line is a menu page's, and was handed over */
int hp2_text_hidden(void);

typedef struct { float x0, y0, x1, y1; } Rect;
static struct { int on, n, prompt; Rect at[1024]; } g_line;

/* A box of text in the middle of the screen, as drawn on this picture: it covered Harry and half the view. It is drawn
 * smaller and further up, its words with it (a box at the foot of the screen stays there; over the spell book it keeps
 * its place so it stays clear of the page's exit prompt). */
#define BOX_SCALE 0.8f
#define BOX_TOP 36.0f
static struct { int on; float scale, from, to; } g_box;

static float boxed_x(float x) { return 320.0f + (x - 320.0f) * g_box.scale; }
static float boxed_y(float y) { return g_box.to + (y - g_box.from) * g_box.scale; }

static Rect rect_of(uint32_t sprite)
{
    Rect r = {1e9f, 1e9f, -1e9f, -1e9f};
    for (int v = 0; v < 4; v++) {
        float x = MEMF(sprite + v * kVertexBytes), y = MEMF(sprite + v * kVertexBytes + 4);
        if (x < r.x0) r.x0 = x;
        if (x > r.x1) r.x1 = x;
        if (y < r.y0) r.y0 = y;
        if (y > r.y1) r.y1 = y;
    }
    return r;
}

/* the dark ground of such a box (a sprite of sub_000AE760's); the Rust host draws it over the page's words */
void hp2_text_box(uint32_t sprite)
{
    if (!hp2_setting(HP2_SET_NATIVE_MENU)) return;
    Rect r = rect_of(sprite);
    int book = MEM32(0x52FF5Cu) == 2;  /* sub_000A1810 sets this while Lumos's spell page shows its notice */
    int foot = r.y1 > 440.0f;
    g_box.on = 1;
    g_box.scale = book ? 1.0f : BOX_SCALE;
    g_box.from = book ? r.y0 : foot ? r.y1 : r.y0;
    g_box.to = book ? r.y0 : foot ? r.y1 : BOX_TOP;
    hp2_text_box_rect(boxed_x(r.x0), boxed_y(r.y0), boxed_x(r.x1), boxed_y(r.y1), MEM32(sprite + kVertexColour) >> 24);
    for (int v = 0; v < 4; v++)
        MEMF(sprite + v * kVertexBytes) = MEMF(sprite + v * kVertexBytes + 4) = -10000.0f;
}

/* a 2D sprite was added; whether the Rust host draws it instead. what: HP2_SPRITE_* */
int hp2_sprite_taken(uint32_t sprite, int what)
{
    if (!hp2_setting(HP2_SET_NATIVE_MENU)) return 0;
    if (g_line.on) {
        g_line.prompt = what;
        if (g_line.n < (int)(sizeof(g_line.at) / sizeof(g_line.at[0]))) g_line.at[g_line.n++] = rect_of(sprite);
        return 1;
    }
    if (what != HP2_SPRITE_CLUSTER && what != HP2_SPRITE_CLUSTER_PAGE) return 0;
    hp2_cluster_seen(MEM32(sprite + kVertexColour) >> 24, what == HP2_SPRITE_CLUSTER_PAGE);
    return 1;
}

/* A letter of the font (this = font; the character): its glyph, or 0. The disc's font may be without the accents of the
 * language chosen; such a letter is as wide as the plain one, and the Rust host draws it as it is written. */
void sub_00033060(void)
{
    static const char plain[] = "AAAAAAACEEEEIIIIDNOOOOOxOUUUUYTsaaaaaaaceeeeiiiidnooooo/ouuuuyty";
    uint32_t font = g_ecx, c = ARG(0), sp = g_esp;
    sub_00033060_gen();
    if (g_eax || c < 0xC0 || c > 0xFF) return;
    c = (uint8_t)plain[c - 0xC0];
    if (MEM8(font + kUpper) && c >= 'a' && c <= 'z') c -= 0x20;
    g_esp = sp, g_ecx = font, ARG(0) = c;
    sub_00033060_gen();
}

static int has_glyph(uint32_t font, uint16_t c)
{
    if (MEM8(font + kUpper) && c >= 'a' && c <= 'z') c -= 0x20;
    uint32_t a = g_eax, cx = g_ecx, d = g_edx;
    g_esp -= 8, MEM32(g_esp) = 0, ARG(0) = c, g_ecx = font;
    sub_00033060();
    int has = g_eax != 0;
    g_eax = a, g_ecx = cx, g_edx = d;
    return has;
}

/* a line of text (this = font; text, characters or 0 for all) at the font's pen */
void sub_00033870(void)
{
    uint32_t font = g_ecx, va = ARG(0);
    uint32_t most = ARG(1) ? ARG(1) : 0x400;
    if (!va || !MEM8(font + kReady) || hp2_reading_page() || hp2_text_hidden() || MEMF(font + kTilt) != 0.0f ||
        !hp2_setting(HP2_SET_NATIVE_MENU)) {
        sub_00033870_gen();
        return;
    }
    static uint16_t text[0x401];
    static int line;
    /* called through sub_00033D10 (x, y, text) from the box's lines */
    int boxed = g_box.on && MEM32(g_esp) == 0x00033D37u && MEM32(g_esp + 12) == 0x000AEA54u;
    line = line % 0xFFFFFF + 1;
    uint32_t len = 0;
    for (; len < most && len < 0x400 && (text[len] = MEM16(va + 2 * len)) != 0; len++) {}
    text[len] = 0;

    uint8_t shadow = MEM8(font + kShadow), outline = MEM8(font + kOutline);
    uint32_t edge = outline ? MEM32(font + kOutlineColour) : MEM32(font + kShadowColour);
    int style = (font == kLettering ? HP2_TEXT_LETTERING : font == kBronze ? HP2_TEXT_BRONZE : 0) | (outline ? HP2_TEXT_OUTLINE : shadow ? HP2_TEXT_SHADOW : 0);
    uint32_t colour = MEM32(font + kColour);
    MEM8(font + kShadow) = MEM8(font + kOutline) = 0;  /* one sprite a letter */
    g_line.on = 1, g_line.n = g_line.prompt = 0;
    sub_00033870_gen();
    g_line.on = 0;
    MEM8(font + kShadow) = shadow, MEM8(font + kOutline) = outline;

    if (boxed)
        for (int i = 0; i < g_line.n; i++) {
            Rect *r = &g_line.at[i];
            *r = (Rect){boxed_x(r->x0), boxed_y(r->y0), boxed_x(r->x1), boxed_y(r->y1)};
        }

    /* a run of words is what stands between line breaks and pictures of buttons */
    int k = 0;
    uint32_t from = 0;
    Rect run = {0};
    int open = 0;
    for (uint32_t i = 0; i <= len; i++) {
        uint16_t c = text[i];
        int button = (c & 0xFF00) == 0x1700, drawn = c && c != '\n' && c != ' ' && has_glyph(font, c);
        if (!c || c == '\n' || button) {
            if (open)
                hp2_text_run(boxed ? 0 : line, style, g_line.prompt, colour, edge, run.x0, run.y0, run.x1, run.y1, text + from,
                             (int)(i - from));
            open = 0;
            from = i + 1;
            if (button && drawn && k < g_line.n) {
                Rect r = g_line.at[k++];
                hp2_text_button(boxed ? 0 : line, c, colour >> 24, r.x0, r.y0, r.x1, r.y1);
            }
            continue;
        }
        if (!drawn || k >= g_line.n) continue;
        Rect r = g_line.at[k++];
        if (!open) run = r, open = 1;
        if (r.x1 > run.x1) run.x1 = r.x1;
        if (r.y0 < run.y0) run.y0 = r.y0;
        if (r.y1 > run.y1) run.y1 = r.y1;
    }
}

/* D3DDevice_Swap: the game has made its picture. The words that go over it are closed here, on the game's own thread:
 * the commands are read by another, which may only come to this picture while the game writes over the next. */
extern void sub_00134D70_gen(void);
void sub_00134D70(void)
{
    g_box.on = 0;
    hp2_frame_written();
    sub_00134D70_gen();
}

/* what is on the buttons, for the HUD; called as a picture is finished */
void hp2_hud_state(Hp2Hud *out)
{
    memset(out, 0, sizeof(*out));
    int broom = MEM32(0x53032C) == 2;
    for (int i = 0; i < 3; i++) {
        int16_t id = SMEM16((broom ? 0x527F02 : 0x527EFC) + 2 * i);
        out->slots[i] = id;
    }
    out->broom = broom;
    out->match = MEM32(0x527B78) == 3;  /* on the Quidditch pitch: nothing to cast */
    out->owned = hp2_owned_things();
    out->chosen = hp2_chosen_spell();
    out->pellets = MEM16(0x527E08);
    out->balloons = MEM16(0x527EDA);
}
