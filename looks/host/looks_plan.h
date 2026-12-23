// What a theme draws over a window (its shaders and effects), and the order a frame draws in for
// it. Shared by `ui`'s two hosts: `looks_linux.h` and `looks_mac.h` carry the steps out.
//
// The app hands over records of floats (`app/looks.blood`), and each frame says where the surfaces
// they are for ended up: `ui`'s encoder puts every one in draw bands of its own and adds its marks to
// the end of the frame's clips (`patches/ui-looks.patch`).
#pragma once
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#define LOOK_SURFACES   7u
#define LOOK_WINDOWS    2u   // the first two (the panel, Settings) are a whole window
#define LOOK_MARKS      16u
#define LOOK_EFFECTS    32u
#define LOOK_FLOATS     65536u
#define LOOK_STEPS      96u
#define LOOK_DEPTH      4u
#define LOOK_UNIFORMS   496u
#define LOOK_INST       64u
#define LOOK_KINDS      8u

// A record: what it is, how many floats follow, and those.
//   1 shader: surface, time, param count, 64 params
//   2 effect: surface, under, kind, reads what is under it, 4 bounds in points, 64 of its instance,
//     then its tables
enum { LOOK_SHADER = 1, LOOK_EFFECT = 2 };
#define LOOK_SHADER_FLOATS 67u
#define LOOK_EFFECT_HEAD   8u

// Where a surface is: its rectangle and what clips it in points, its bands from `lo` up to `hi`.
typedef struct { uint32_t surface, lo, hi; float rect[4], radius, clip[4], clip_radii[4]; } LookMark;
typedef struct { uint32_t n; LookMark at[LOOK_MARKS]; } LookMarks;

typedef struct { const float *v; uint32_t data; } LookEffect;

typedef struct {
    uint32_t effects;
    LookEffect effect[LOOK_EFFECTS];
    const float *shader[LOOK_SURFACES];
} LookRecords;

typedef enum { LOOK_BANDS, LOOK_OVERLAY, LOOK_PUSH, LOOK_DRAW, LOOK_SHADE } LookWhat;

// One thing to do. BANDS draws the base layer's bands `lo..hi` and OVERLAY the rest of the window;
// PUSH starts a clear texture of the window's size and SHADE lays it on the one before through the
// shader of `mark`'s surface; DRAW draws one effect.
typedef struct { LookWhat what; uint32_t lo, hi; const LookMark *mark; const LookEffect *effect; } LookStep;
typedef struct { uint32_t n; LookStep step[LOOK_STEPS]; } LookPlan;

// Takes the marks off the end of a frame's clips and answers how many clips are left.
static uint32_t look_marks(const ClipRect *clips, uint32_t n, LookMarks *out) {
    out->n = 0u;
    if (!clips || n < 3u) return n;
    const ClipRect *last = &clips[n - 1u];
    // No clip has a height below zero.
    if (last->rect[3] != -7777.0f) return n;
    uint32_t count = (uint32_t)last->rect[0];
    if (count > LOOK_MARKS || count * 2u + 1u > n) return n - 1u;
    const ClipRect *from = &clips[n - 1u - count * 2u];
    for (uint32_t i = 0u; i < count; i++) {
        const ClipRect *a = &from[i * 2u], *b = &from[i * 2u + 1u];
        LookMark m = { 0 };
        float surface = a->radii[0];
        if (!(surface >= 1.0f && surface <= (float)LOOK_SURFACES)) continue;
        m.surface = (uint32_t)surface - 1u;
        m.lo = (uint32_t)a->radii[1];
        m.hi = (uint32_t)a->radii[2];
        m.radius = a->radii[3];
        for (int k = 0; k < 4; k++) {
            m.rect[k] = a->rect[k];
            m.clip[k] = b->rect[k];
            m.clip_radii[k] = b->radii[k];
        }
        if (m.rect[2] > 0.0f && m.rect[3] > 0.0f) out->at[out->n++] = m;
    }
    return n - 1u - count * 2u;
}

// Finds the records in what the app sent. Nothing past a broken one is used.
static void look_read(const float *v, uint32_t n, LookRecords *out) {
    memset(out, 0, sizeof(*out));
    uint32_t i = 0u;
    while (v && i + 2u <= n) {
        uint32_t what = (uint32_t)v[i], len = (uint32_t)v[i + 1u];
        const float *body = v + i + 2u;
        i += 2u;
        if (len > n - i) return;
        i += len;
        if (!(body[0] >= 0.0f && body[0] < (float)LOOK_SURFACES)) return;
        if (what == LOOK_SHADER && len == LOOK_SHADER_FLOATS) {
            out->shader[(uint32_t)body[0]] = body;
        } else if (what == LOOK_EFFECT && len >= LOOK_EFFECT_HEAD + LOOK_INST) {
            if (!(body[2] >= 0.0f && body[2] < (float)LOOK_KINDS) || out->effects == LOOK_EFFECTS) continue;
            out->effect[out->effects++] = (LookEffect){ .v = body, .data = len - LOOK_EFFECT_HEAD - LOOK_INST };
        }
    }
}

static void look_step(LookPlan *p, LookStep s) {
    if (s.what == LOOK_BANDS && s.lo >= s.hi) return;
    if (p->n < LOOK_STEPS) p->step[p->n++] = s;
}

static void look_effects(LookPlan *p, const LookRecords *r, const LookMark *m, bool window_under) {
    for (uint32_t i = 0u; i < r->effects; i++) {
        const LookEffect *e = &r->effect[i];
        if ((uint32_t)e->v[0] != m->surface) continue;
        // Only a whole window has an under: anywhere else an effect lies on the surface, as in Rune.
        bool under = m->surface < LOOK_WINDOWS && e->v[1] > 0.5f;
        if (under == window_under) look_step(p, (LookStep){ .what = LOOK_DRAW, .mark = m, .effect = e });
    }
}

static bool look_dressed(const LookRecords *r, const LookMark *m) {
    if (r->shader[m->surface]) return true;
    for (uint32_t i = 0u; i < r->effects; i++) if ((uint32_t)r->effect[i].v[0] == m->surface) return true;
    return false;
}

static void look_close(LookPlan *p, const LookRecords *r, const LookMark *m) {
    look_effects(p, r, m, false);
    if (r->shader[m->surface]) look_step(p, (LookStep){ .what = LOOK_SHADE, .mark = m });
}

// The order to draw a frame in. False when nothing dresses it: it draws as it always does.
static bool look_plan(const LookRecords *r, const LookMarks *marks, LookPlan *p) {
    p->n = 0u;
    const LookMark *window = NULL, *open[LOOK_DEPTH];
    bool any = false;
    uint32_t depth = 0u, band = 0u;
    for (uint32_t i = 0u; i < marks->n; i++) {
        const LookMark *m = &marks->at[i];
        if (!look_dressed(r, m)) continue;
        any = true;
        if (m->surface < LOOK_WINDOWS && !window) window = m;
    }
    if (!any) return false;
    if (window) {
        look_effects(p, r, window, true);
        if (r->shader[window->surface]) look_step(p, (LookStep){ .what = LOOK_PUSH, .mark = window });
    }
    // Marks come in the order they open, and one inside another closes first.
    for (uint32_t i = 0u; i < marks->n; i++) {
        const LookMark *m = &marks->at[i];
        if (m->surface < LOOK_WINDOWS || !look_dressed(r, m)) continue;
        while (depth > 0u && open[depth - 1u]->hi <= m->lo) {
            const LookMark *o = open[--depth];
            look_step(p, (LookStep){ .what = LOOK_BANDS, .lo = band, .hi = o->hi });
            if (o->hi > band) band = o->hi;
            look_close(p, r, o);
        }
        if (depth == LOOK_DEPTH - 1u) continue;
        look_step(p, (LookStep){ .what = LOOK_BANDS, .lo = band, .hi = m->lo });
        if (m->lo > band) band = m->lo;
        if (r->shader[m->surface]) look_step(p, (LookStep){ .what = LOOK_PUSH, .mark = m });
        open[depth++] = m;
    }
    while (depth > 0u) {
        const LookMark *o = open[--depth];
        look_step(p, (LookStep){ .what = LOOK_BANDS, .lo = band, .hi = o->hi });
        if (o->hi > band) band = o->hi;
        look_close(p, r, o);
    }
    look_step(p, (LookStep){ .what = LOOK_BANDS, .lo = band, .hi = UINT32_MAX });
    look_step(p, (LookStep){ .what = LOOK_OVERLAY });
    if (window) look_close(p, r, window);
    // One cut short would leave a texture open.
    return p->n < LOOK_STEPS;
}

typedef struct { float x0, y0, x1, y1; } LookBox;

// `m`'s clip in whole pixels, inside the window.
static LookBox look_clip(const LookMark *m, float scale, uint32_t w, uint32_t h) {
    LookBox b = { 0.0f, 0.0f, (float)w, (float)h };
    if (m->surface < LOOK_WINDOWS) return b;
    // A clip of nothing means none.
    if (!(m->clip[2] > 0.0f && m->clip[3] > 0.0f)) return b;
    b.x0 = fmaxf(b.x0, roundf(m->clip[0] * scale));
    b.y0 = fmaxf(b.y0, roundf(m->clip[1] * scale));
    b.x1 = fminf(b.x1, roundf((m->clip[0] + m->clip[2]) * scale));
    b.y1 = fminf(b.y1, roundf((m->clip[1] + m->clip[3]) * scale));
    if (b.x1 < b.x0) b.x1 = b.x0;
    if (b.y1 < b.y0) b.y1 = b.y0;
    return b;
}

// The surface's own pixels, inside its clip.
static LookBox look_box(const LookMark *m, float scale, uint32_t w, uint32_t h) {
    LookBox b = look_clip(m, scale, w, h);
    b.x0 = fmaxf(b.x0, floorf(m->rect[0] * scale));
    b.y0 = fmaxf(b.y0, floorf(m->rect[1] * scale));
    b.x1 = fminf(b.x1, ceilf((m->rect[0] + m->rect[2]) * scale));
    b.y1 = fminf(b.y1, ceilf((m->rect[1] + m->rect[3]) * scale));
    if (b.x1 < b.x0) b.x1 = b.x0;
    if (b.y1 < b.y0) b.y1 = b.y0;
    return b;
}

// RuneShaderUniforms (`libs/wgsl/prelude.blood`). The texture it reads is the whole window's.
static void look_uniforms(const LookMark *m, const float *rec, float scale, uint32_t w, uint32_t h, void *out) {
    float f[LOOK_UNIFORMS / 4u] = { 0.0f };
    f[0] = m->rect[2]; f[1] = m->rect[3];
    f[2] = m->rect[2] * scale; f[3] = m->rect[3] * scale;
    f[4] = -m->rect[0] * scale; f[5] = -m->rect[1] * scale;
    f[6] = (float)w; f[7] = (float)h;
    f[8] = scale; f[9] = rec[1];
    uint32_t count = (uint32_t)rec[2], one = 1u;
    memcpy(&f[10], &count, 4u);
    memcpy(&f[11], &one, 4u);
    memcpy(&f[12], rec + 3u, 64u * sizeof(float));
    memcpy(out, f, sizeof(f));
}

static uint32_t look_radii(const float r[4], float scale) {
    uint32_t w = 0u;
    if (!(r[0] > 0.01f || r[1] > 0.01f || r[2] > 0.01f || r[3] > 0.01f)) return 0u;
    // rune-fx's packed word: seven bits a corner, in half pixels, or in twos when they are large.
    float most = fmaxf(fmaxf(r[0], r[1]), fmaxf(r[2], r[3])) * scale;
    bool large = most > 63.0f;
    for (int i = 0; i < 4; i++) {
        float v = roundf(r[i] * scale * (large ? 0.5f : 2.0f));
        w |= (uint32_t)fminf(fmaxf(v, 0.0f), 127.0f) << (7 * i);
    }
    return w | 0x60000000u | (large ? 0x10000000u : 0u);
}

// The effect's instance for this frame. It was laid out for where its surface was a frame ago, so
// one that has moved since takes it along.
static void look_instance(const LookStep *s, float scale, uint32_t w, uint32_t h, float out[LOOK_INST]) {
    const float *v = s->effect->v;
    memcpy(out, v + LOOK_EFFECT_HEAD, LOOK_INST * sizeof(float));
    float dx = s->mark->rect[0] - out[0], dy = s->mark->rect[1] - out[1];
    LookBox clip = look_clip(s->mark, scale, w, h);
    const float *radii = s->mark->clip_radii, own[4] = { s->mark->radius, s->mark->radius, s->mark->radius, s->mark->radius };
    const float none[4] = { 0.0f };
    if (s->mark->surface < LOOK_WINDOWS) {
        // Light under a window's panel spills past it. What lies on the panel keeps to its corners.
        bool under = v[1] > 0.5f;
        radii = under ? none : own;
        if (!under) {
            const float *r = s->mark->rect;
            clip = (LookBox){ r[0] * scale, r[1] * scale, (r[0] + r[2]) * scale, (r[1] + r[3]) * scale };
        }
    }
    out[0] += dx; out[1] += dy;
    out[5] = scale;
    out[8] = fmaxf(clip.x0, floorf((v[4] + dx) * scale));
    out[9] = fmaxf(clip.y0, floorf((v[5] + dy) * scale));
    out[10] = fmaxf(out[8], fminf(clip.x1, ceilf((v[6] + dx) * scale)));
    out[11] = fmaxf(out[9], fminf(clip.y1, ceilf((v[7] + dy) * scale)));
    out[56] = clip.x0; out[57] = clip.y0; out[58] = clip.x1; out[59] = clip.y1;
    uint32_t fade[4] = { 0u, 0u, 0u, look_radii(radii, scale) };
    memcpy(&out[60], fade, sizeof(fade));
}

// How `copy.wgsl` lays one texture on another: the rounded clip (pixels), and whether what it reads
// and writes are in linear light or already sRGB.
enum { LOOK_AS_IS = 0, LOOK_ENCODE = 1, LOOK_DECODE = 2 };
static void look_copy(float mode, const LookMark *m, float scale, uint32_t w, uint32_t h, float out[12]) {
    memset(out, 0, 12u * sizeof(float));
    out[0] = mode;
    LookBox b = { 0.0f, 0.0f, (float)w, (float)h };
    if (m) b = look_clip(m, scale, w, h);
    out[4] = b.x0; out[5] = b.y0; out[6] = b.x1; out[7] = b.y1;
    if (m && m->surface >= LOOK_WINDOWS) for (int i = 0; i < 4; i++) out[8 + i] = m->clip_radii[i] * scale;
}
