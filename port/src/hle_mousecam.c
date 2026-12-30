/**
 * The camera behind Harry under the mouse, for the Linux/Rust host (elsewhere the title's own runs unchanged).
 *
 * sub_00022320(cam, reset) is the camera of normal play. It was made for a stick: the eye goes 1/13 of its way to
 * where it should be each frame, the camera swings back behind Harry when he stops, and up and down only change the
 * distance. Under a mouse that is a camera on a rubber band. Here the title still follows Harry, picks the distance
 * and answers its "centre the camera" button; the direction is the mouse's alone, held until the mouse moves it, and
 * the eye stands exactly there, nearer when a wall is in between.
 *
 * Built into the recompile with --exclude-manual ../hpcos/src/hle_mousecam.c.
 */
#include <math.h>
#include <stdint.h>

#define RECOMP_GENERATED_CODE
#include "recomp/gen/recomp_types.h"

extern void sub_00022320_gen(void);

#ifdef __linux__
#include "../linux/host.h"
extern void sub_0002E840(void);  /* probe(world, area mask, rays) */

enum {
    kEye = 0x00, kTarget = 0x0C, kDistance = 0x34, kWantEye = 0x200, kYaw = 0x20C, kPitch = 0x210, kCentre = 0x25C,
    kWorld = 0x5276B0, kArea = 0x527B7C, kStickYaw = 0x50C460, kSwingBack = 0x50C45C,
    kRays = 0x400,  /* bytes the title keeps for them; the first one runs from the target through kWantEye */
    kRayHit = 0x34, kRayHitAt = 0x38,
};
#define PITCH_LOW -0.45f
#define PITCH_HIGH 1.25f
#define WALL_GAP 0.15f
#define NEAREST 0.6f

static void put(uint32_t va, uint32_t cam, float yaw, float pitch, float dist)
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
    static int ours;
    static float yaw, pitch, dist;
    uint32_t cam = MEM32(g_esp + 4);
    int reset = MEM8(g_esp + 8) != 0;
    float dyaw = 0, dpitch = 0;
    int mouse = hp2_mouse_look(&dyaw, &dpitch);

    sub_00022320_gen();
    if (!mouse) { ours = 0; return; }
    if (!ours || reset || (MEM8(cam + kCentre) && dyaw == 0 && dpitch == 0)) {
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
    put(cam + kWantEye, cam, yaw, pitch, MEMF(cam + kDistance));
    float room = clear_distance(MEMF(cam + kDistance));
    dist = room < dist ? room : dist + (room - dist) * 0.12f;  /* in at once, out gently */
    put(cam + kEye, cam, yaw, pitch, dist);
    MEMF(cam + kYaw) = yaw;
}
#else
void sub_00022320(void) { sub_00022320_gen(); }
#endif
