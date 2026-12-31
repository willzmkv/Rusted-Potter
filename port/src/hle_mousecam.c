/**
 * The camera behind Harry under the mouse, for the Linux/Rust host (elsewhere the title's own runs unchanged).
 *
 * sub_00022320(cam, reset) is the camera of normal play. It was made for a stick: the eye goes 1/13 of its way to
 * where it should be each frame, the camera swings back behind Harry when he stops, and up and down only change the
 * distance. Under a mouse that is a camera on a rubber band. Here the title still follows Harry, picks the distance
 * and answers its "centre the camera" button; the direction is the mouse's alone, held until the mouse moves it, and
 * the eye stands exactly there, nearer when a wall is in between.
 *
 * sub_00024660(cam, reset) is the look through Harry's eyes. Its view leans with the stick and springs back with it,
 * and Harry stays as he stood; under the mouse the view goes where it is turned and Harry turns with it.
 *
 * While a spell is at the ready the title changes to a camera of its own (sub_00021D10), fixed behind Harry, who walks
 * without turning. Under the mouse the view stays the mouse's and Harry turns to where it looks, so the spell goes there;
 * with something in his sights the title turns him itself.
 *
 * Built into the recompile with --exclude-manual ../hpcos/src/hle_mousecam.c.
 */
#include <math.h>
#include <stdint.h>

#define RECOMP_GENERATED_CODE
#include "recomp/gen/recomp_types.h"

extern void sub_00022320_gen(void);
extern void sub_00024660_gen(void);
extern void sub_00021D10_gen(void);

#ifdef __linux__
#include "../linux/host.h"
extern void sub_0002E840(void);  /* probe(world, area mask, rays) */

enum {
    kEye = 0x00, kTarget = 0x0C, kDistance = 0x34, kWantEye = 0x200, kYaw = 0x20C, kPitch = 0x210, kCentre = 0x25C,
    kWorld = 0x5276B0, kArea = 0x527B7C, kStickYaw = 0x50C460, kSwingBack = 0x50C45C,
    kRays = 0x400,  /* bytes the title keeps for them; the first one runs from the target through kWantEye */
    kRayHit = 0x34, kRayHitAt = 0x38,
    kLeanPitch = 0x48, kHarry = 0x1E0, kHeading = 0x18, kPlayer = 0x530408, kBody = 0xAC, kFacing = 0x3C,
    kSpell = 0x5302A0, kSpellReady = 3, kSights = 0x530B0C,
    kStickX = 0x51E094, kStickY = 0x51E098,
};
#define PITCH_LOW -0.45f
#define PITCH_HIGH 1.25f
#define WALL_GAP 0.15f
#define NEAREST 0.6f
#define EYES_LOW -1.2f
#define EYES_HIGH 1.2f
#define SPELL_TURN 0.3f  /* of the way to the view, each frame */
#define STICK_TURN 0.04f  /* radians a frame, for a pad beside the mouse */

/* the mouse's camera behind Harry, which goes on from where the look through his eyes left it */
static int ours;
static float yaw, pitch, dist;

static void put(uint32_t va, uint32_t cam, float dist)
{
    MEMF(va) = MEMF(cam + kTarget) + sinf(yaw) * cosf(pitch) * dist;
    MEMF(va + 4) = MEMF(cam + kTarget + 4) + sinf(pitch) * dist;
    MEMF(va + 8) = MEMF(cam + kTarget + 8) + cosf(yaw) * cosf(pitch) * dist;
}

/* how far the eye can go toward kWantEye */
static float clear_distance(float dist)
{
    uint32_t sp = g_esp, rays = sp - kRays;
    g_esp = rays;
    MEM32(g_esp -= 4) = rays;
    MEM32(g_esp -= 4) = 1u << (MEM32(kArea) & 31);
    MEM32(g_esp -= 4) = kWorld;
    MEM32(g_esp -= 4) = 0;
    sub_0002E840();
    g_esp = sp;
    if (MEM8(rays + kRayHit) && MEMF(rays + kRayHitAt) - WALL_GAP < dist) dist = MEMF(rays + kRayHitAt) - WALL_GAP;
    return dist > NEAREST ? dist : NEAREST;
}

void sub_00022320(void)
{
    uint32_t cam = MEM32(g_esp + 4);
    int reset = MEM8(g_esp + 8) != 0;
    float dyaw = 0, dpitch = 0;
    int mouse = hp2_mouse_look(&dyaw, &dpitch), spell = MEM32(kSpell) & kSpellReady;

    sub_00022320_gen();
    if (!mouse) { ours = 0; return; }
    if (!ours || reset || (MEM8(cam + kCentre) && !spell && dyaw == 0 && dpitch == 0)) {
        /* where the title put it; also while its button turns the camera to Harry's back */
        float x = MEMF(cam + kEye) - MEMF(cam + kTarget), y = MEMF(cam + kEye + 4) - MEMF(cam + kTarget + 4),
              z = MEMF(cam + kEye + 8) - MEMF(cam + kTarget + 8), flat = sqrtf(x * x + z * z);
        if (!(flat > 0.01f)) return;
        yaw = atan2f(x, z), pitch = atan2f(y, flat), dist = sqrtf(flat * flat + y * y);
        ours = 1;
        return;
    }
    MEM8(cam + kCentre) = 0;
    MEM8(kSwingBack) = 0;
    yaw = remainderf(yaw + dyaw + MEMF(kStickYaw), 6.2831853f);
    pitch = fminf(fmaxf(pitch - dpitch, PITCH_LOW), PITCH_HIGH);
    put(cam + kWantEye, cam, MEMF(cam + kDistance));
    float room = clear_distance(MEMF(cam + kDistance));
    dist = room < dist ? room : dist + (room - dist) * 0.12f;  /* in at once, out gently */
    put(cam + kEye, cam, dist);
    MEMF(cam + kYaw) = yaw;
    uint32_t player = MEM32(kPlayer), body = player ? MEM32(player + kBody) : 0;
    if (spell && body && !MEM32(kSights))
        MEMF(body + kFacing) += remainderf(yaw - MEMF(body + kFacing), 6.2831853f) * SPELL_TURN;
}

/* the camera of a spell at the ready */
void sub_00021D10(void)
{
    if (ours) sub_00022320();
    else sub_00021D10_gen();
}

void sub_00024660(void)
{
    static float eyes_pitch;
    uint32_t cam = MEM32(g_esp + 4), harry = MEM32(cam + kHarry), player = MEM32(kPlayer),
             body = player ? MEM32(player + kBody) : 0;
    float dyaw = 0, dpitch = 0;
    int reset = MEM8(g_esp + 8) != 0, mouse = hp2_mouse_look(&dyaw, &dpitch);
    if (!mouse || !harry || !body) { sub_00024660_gen(); return; }
    if (reset) eyes_pitch = 0;
    float turn = remainderf(MEMF(harry + kHeading) + dyaw + MEMF(kStickX) * STICK_TURN, 6.2831853f);
    eyes_pitch = fminf(fmaxf(eyes_pitch - dpitch + MEMF(kStickY) * STICK_TURN, EYES_LOW), EYES_HIGH);

    /* the title places the eye for the heading; reset: at once, without its ease */
    float x = MEMF(kStickX), y = MEMF(kStickY);
    MEMF(harry + kHeading) = turn;
    MEMF(body + kFacing) = turn;  /* the heading above is copied from it every frame */
    MEMF(kStickX) = MEMF(kStickY) = 0;
    MEM8(g_esp + 8) = 1;
    sub_00024660_gen();
    MEMF(kStickX) = x, MEMF(kStickY) = y;
    MEMF(cam + kLeanPitch) = eyes_pitch;
    MEMF(cam + kTarget) = MEMF(cam + kEye) - sinf(turn) * cosf(eyes_pitch);
    MEMF(cam + kTarget + 4) = MEMF(cam + kEye + 4) - sinf(eyes_pitch);
    MEMF(cam + kTarget + 8) = MEMF(cam + kEye + 8) - cosf(turn) * cosf(eyes_pitch);
    yaw = turn, pitch = fminf(fmaxf(eyes_pitch, 0.1f), PITCH_HIGH);
}
#else
void sub_00022320(void) { sub_00022320_gen(); }
void sub_00024660(void) { sub_00024660_gen(); }
void sub_00021D10(void) { sub_00021D10_gen(); }
#endif
