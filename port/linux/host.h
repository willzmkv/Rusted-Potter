/* What the guest-side glue in port/linux asks of the Rust host (rust/crates/hp2-bin/src/bridge.rs). */
#pragma once
#include <stdint.h>

/* hp2_setting: keep in step with `Setting` in bridge.rs */
enum { HP2_SET_INTRO_SKIP, HP2_SET_CUTSCENE_SKIP, HP2_SET_MOVE_MODE, HP2_SET_FOV, HP2_SET_ASPECT_MILLI,
       HP2_SET_NATIVE_MENU, HP2_SET_KBM_ACTIVE };
extern int hp2_setting(int id);

/* which screen the guest showed; keep in step with bridge.rs */
enum { HP2_SCREEN_GAME = 1, HP2_SCREEN_TITLE = 2, HP2_SCREEN_TITLE_SAVE = 4, HP2_SCREEN_PAUSE = 8 };
extern void hp2_screen_seen(int bits);

/* a command the Rust menu left for the guest's own menus, taken once; 0 none */
enum { HP2_CMD_NEW_GAME = 1, HP2_CMD_CONTINUE, HP2_CMD_OPTIONS,
       HP2_CMD_PAUSE_RESUME, HP2_CMD_PAUSE_QUIT, HP2_CMD_PAUSE_OPTIONS };
extern int hp2_menu_command(int title);

/* one of the game's own menu pages, as it draws it: its lines of text (utf-16, up to n characters, 0 for all), then the
 * row its cursor is on. The Rust menu draws the page in the game's place. */
enum { HP2_PAGE_TITLE = 1, HP2_PAGE_PAUSE = 2, HP2_PAGE_NOTICE = 3 };
enum { HP2_TEXT_LETTERING = 1, HP2_TEXT_SMALL = 2, HP2_TEXT_CENTRED = 4, HP2_TEXT_SHADOW = 8, HP2_TEXT_OUTLINE = 16, HP2_TEXT_BRONZE = 32 };
extern void hp2_page_begin(int kind);
extern void hp2_page_text(int style, int y, const uint16_t *text, int n);
extern void hp2_page_end(int row);
/* that page is the flags of the languages: which, by the game's numbers for them; in place of its text */
extern void hp2_page_flags(const uint32_t *languages, int n);
/* the loading screen was drawn, its bar this full, 0 to 1 */
extern void hp2_loading(float part);
/* the row the mouse picked on that page, once; -1 none */
extern int hp2_page_row(void);

/* the mouse's turn of the camera since the last call, in radians; 0 when the mouse does not hold the camera */
extern int hp2_mouse_look(float *yaw, float *pitch);

/* the mouse's and the number keys' part in casting: whether the cast button is held; pick: 1 to HP2_THINGS a key,
 * -1 / -2 the wheel's next and last, 0 none, given once */
enum { HP2_THINGS = 10 };
extern int hp2_spell_input(int *pick);
void hp2_spell_keys(void *gamepad);  /* spells.c, once for each reading of the pad */
int hp2_chosen_spell(void);
uint32_t hp2_owned_things(void);

/* hud.c. A sprite of the 2D layer, by what the game draws with it: the prompts beside the buttons A and X, the button
 * cluster over the game and over the inventory. */
enum { HP2_SPRITE_ANY, HP2_SPRITE_PROMPT_A, HP2_SPRITE_PROMPT_X, HP2_SPRITE_CLUSTER, HP2_SPRITE_CLUSTER_PAGE };
int hp2_sprite_taken(uint32_t sprite, int what);
void hp2_text_box(uint32_t sprite);
extern void hp2_text_box_rect(float x0, float y0, float x1, float y1, uint32_t alpha);
/* words and buttons in them, where the game puts them on its 640 x 480; colours are ARGB. line: the line of text they
 * are parts of, 0 when they already have the size they are to be shown in */
extern void hp2_text_run(int line, int style, int prompt, uint32_t colour, uint32_t edge, float x0, float y0, float x1,
                         float y1, const uint16_t *text, int n);
extern void hp2_text_button(int line, int code, uint32_t alpha, float x0, float y0, float x1, float y1);
extern void hp2_frame_written(void);  /* the picture being made is finished, and the words over it */
void hp2_cluster_seen(uint32_t alpha, int page);
typedef struct { int32_t slots[3]; int32_t broom; uint32_t owned; int32_t chosen, pellets, balloons, match; } Hp2Hud;
void hp2_hud_state(Hp2Hud *out);

extern int hp2_input_get_state(uint32_t port, void *state);
extern int hp2_input_is_connected(uint32_t port);
extern void hp2_input_rumble(uint32_t left, uint32_t right);
