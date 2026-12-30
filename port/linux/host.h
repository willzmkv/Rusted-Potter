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
enum { HP2_PAGE_TITLE = 1, HP2_PAGE_PAUSE = 2 };
enum { HP2_TEXT_LETTERING = 1, HP2_TEXT_SMALL = 2, HP2_TEXT_CENTRED = 4 };
extern void hp2_page_begin(int kind);
extern void hp2_page_text(int style, int y, const uint16_t *text, int n);
extern void hp2_page_end(int row);
/* the loading screen was drawn, its bar this full, 0 to 1 */
extern void hp2_loading(float part);
/* the row the mouse picked on that page, once; -1 none */
extern int hp2_page_row(void);

/* the mouse's turn of the camera since the last call, in radians; 0 when the mouse does not hold the camera */
extern int hp2_mouse_look(float *yaw, float *pitch);

extern int hp2_input_get_state(uint32_t port, void *state);
extern int hp2_input_is_connected(uint32_t port);
extern void hp2_input_rumble(uint32_t left, uint32_t right);
