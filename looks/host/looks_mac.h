// Draws a theme's shaders and effects on macOS, following `looks_plan.h`, step for step as
// `looks_linux.h` does. Included by `metal_mac.m`, whose renderer and helpers it uses.
#pragma once
#include "looks_msl.h"

// ui draws in linear light into BGRA8Unorm_sRGB; `bytes` is the same memory without the conversion.
@interface BloodTypeLookTarget : NSObject {
@public
    id<MTLTexture> bytes, linear;
}
@end
@implementation BloodTypeLookTarget
@end

@interface BloodTypeLooks : NSObject {
@public
    float        *v;
    uint32_t      v_cap;
    LookRecords   records;
    LookMarks     marks;
    char          error[512];
    // [0] onto targets drawn through their sRGB view, [1] through their bytes.
    id<MTLRenderPipelineState> copy[2], effect[2][LOOK_KINDS], shader[LOOK_SURFACES];
    bool          refused[2][LOOK_KINDS];
    id<MTLSamplerState> sampler;
    // One for the window, one for each open surface, one a shader draws into, one a copy of what is
    // under an effect.
    BloodTypeLookTarget *target[LOOK_DEPTH + 3u];
    NSUInteger    w, h;
}
@end
@implementation BloodTypeLooks
- (void)dealloc { free(v); }
@end
#define LOOK_SHADED (LOOK_DEPTH + 1u)
#define LOOK_BEHIND (LOOK_DEPTH + 2u)

// The app hands looks over on one thread and a frame may be encoded on another.
static pthread_mutex_t look_mu = PTHREAD_MUTEX_INITIALIZER;

static BloodTypeLooks *looks_of(UiMetal *m) {
    if (!m->looks) m->looks = [[BloodTypeLooks alloc] init];
    return m->looks;
}

static id<MTLRenderPipelineState> look_pipeline(UiMetal *m, BloodTypeLooks *l, const char *text, size_t len, NSString *vs, NSString *fs, bool bytes, bool blend) {
    char why[sizeof(l->error)] = { 0 };
    id<MTLLibrary> lib = source_library(m->device, text, len, why, sizeof(why));
    id<MTLRenderPipelineState> p = nil;
    if (lib) {
        MTLRenderPipelineDescriptor *d = [[MTLRenderPipelineDescriptor alloc] init];
        d.vertexFunction = [lib newFunctionWithName:vs];
        d.fragmentFunction = [lib newFunctionWithName:fs];
        MTLRenderPipelineColorAttachmentDescriptor *c = d.colorAttachments[0];
        c.pixelFormat = bytes ? MTLPixelFormatBGRA8Unorm : MTLPixelFormatBGRA8Unorm_sRGB;
        if (blend) {
            c.blendingEnabled = YES;
            c.sourceRGBBlendFactor = MTLBlendFactorOne;
            c.sourceAlphaBlendFactor = MTLBlendFactorOne;
            c.destinationRGBBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
            c.destinationAlphaBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
        }
        NSError *err = nil;
        // Without its functions Metal raises an exception rather than an error.
        if (d.vertexFunction && d.fragmentFunction) p = [m->device newRenderPipelineStateWithDescriptor:d error:&err];
        if (!p) snprintf(why, sizeof(why), "%s", err ? err.localizedDescription.UTF8String : "its functions are missing");
    }
    if (!p) {
        snprintf(l->error, sizeof(l->error), "%s", why[0] ? why : "Metal refused it");
        fprintf(stderr, "ui metal: a theme's shader can't be drawn: %s\n", l->error);
    }
    return p;
}

bool ui_metal_set_shader(UiMetal *m, uint32_t surface, const uint8_t *text, uint64_t len) {
    if (!m || surface >= LOOK_SURFACES) return false;
    @autoreleasepool {
        pthread_mutex_lock(&look_mu);
        BloodTypeLooks *l = looks_of(m);
        l->shader[surface] = nil;
        l->error[0] = 0;
        bool ok = true;
        if (text && len > 0u) {
            l->shader[surface] = look_pipeline(m, l, (const char *)text, (size_t)len, @"rune_vs_main", @"fs_main", true, false);
            ok = l->shader[surface] != nil;
        }
        pthread_mutex_unlock(&look_mu);
        return ok;
    }
}

void ui_metal_set_looks(UiMetal *m, const float *v, uint64_t count) {
    if (!m) return;
    pthread_mutex_lock(&look_mu);
    BloodTypeLooks *l = count ? looks_of(m) : m->looks;
    if (l) {
        memset(&l->records, 0, sizeof(l->records));
        if (v && count > 0u && count <= LOOK_FLOATS) {
            float *room = count > l->v_cap ? realloc(l->v, count * sizeof(float)) : l->v;
            if (room) {
                if (count > l->v_cap) l->v_cap = (uint32_t)count;
                l->v = room;
                memcpy(room, v, count * sizeof(float));
                look_read(room, (uint32_t)count, &l->records);
            }
        }
    }
    pthread_mutex_unlock(&look_mu);
}

uint64_t ui_metal_look_error(UiMetal *m, uint8_t *out, uint64_t cap) {
    if (!m || !out) return 0;
    pthread_mutex_lock(&look_mu);
    uint64_t n = m->looks ? strlen(m->looks->error) : 0u;
    if (n > cap) n = cap;
    if (n) memcpy(out, m->looks->error, n);
    pthread_mutex_unlock(&look_mu);
    return n;
}

// Where the last frame's surfaces were: five floats each, the surface and its rectangle in points.
uint64_t ui_metal_look_places(UiMetal *m, float *out, uint64_t cap) {
    if (!m || !out) return 0;
    pthread_mutex_lock(&look_mu);
    uint64_t n = 0;
    BloodTypeLooks *l = m->looks;
    for (uint32_t i = 0u; l && i < l->marks.n && n + 5u <= cap; i++, n += 5u) {
        out[n] = (float)l->marks.at[i].surface;
        memcpy(out + n + 1u, l->marks.at[i].rect, 4u * sizeof(float));
    }
    pthread_mutex_unlock(&look_mu);
    return n;
}

// Takes a frame's marks off its clips and keeps them for `encode_frame_passes`.
static uint32_t looks_take(UiMetal *m, const ClipRect *clips, uint32_t count) {
    LookMarks at = { 0 };
    count = look_marks(clips, count, &at);
    if (at.n == 0u && !m->looks) return count;
    pthread_mutex_lock(&look_mu);
    looks_of(m)->marks = at;
    pthread_mutex_unlock(&look_mu);
    return count;
}

static BloodTypeLookTarget *look_target(UiMetal *m, BloodTypeLooks *l, uint32_t i) {
    if (l->target[i]) return l->target[i];
    MTLTextureDescriptor *td = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm width:l->w height:l->h mipmapped:NO];
    td.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead | MTLTextureUsagePixelFormatView;
    td.storageMode = MTLStorageModePrivate;
    BloodTypeLookTarget *t = [[BloodTypeLookTarget alloc] init];
    t->bytes = [m->device newTextureWithDescriptor:td];
    t->linear = [t->bytes newTextureViewWithPixelFormat:MTLPixelFormatBGRA8Unorm_sRGB];
    if (!t->bytes || !t->linear) return nil;
    l->target[i] = t;
    return t;
}

static id<MTLRenderCommandEncoder> look_pass(id<MTLCommandBuffer> cb, id<MTLTexture> on, bool clear) {
    MTLRenderPassDescriptor *d = [MTLRenderPassDescriptor renderPassDescriptor];
    d.colorAttachments[0].texture = on;
    d.colorAttachments[0].loadAction = clear ? MTLLoadActionClear : MTLLoadActionLoad;
    d.colorAttachments[0].storeAction = MTLStoreActionStore;
    d.colorAttachments[0].clearColor = MTLClearColorMake(0.0, 0.0, 0.0, 0.0);
    return [cb renderCommandEncoderWithDescriptor:d];
}

static void look_lay(UiMetal *m, BloodTypeLooks *l, id<MTLRenderCommandEncoder> enc, id<MTLTexture> from, bool bytes, float mode, const LookMark *mark) {
    float u[12];
    look_copy(mode, mark, m->scale, (uint32_t)l->w, (uint32_t)l->h, u);
    [enc setRenderPipelineState:l->copy[bytes]];
    [enc setFragmentTexture:from atIndex:0];
    [enc setFragmentSamplerState:l->sampler atIndex:0];
    [enc setFragmentBytes:u length:sizeof(u) atIndex:0];
    [enc drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
}

static void look_bytes(UiMetal *m, id<MTLRenderCommandEncoder> enc, const void *from, size_t size, NSUInteger at) {
    // Metal copies up to 4 KB itself; a command buffer keeps the buffers it uses.
    if (size <= 4096u) {
        [enc setVertexBytes:from length:size atIndex:at];
        [enc setFragmentBytes:from length:size atIndex:at];
        return;
    }
    id<MTLBuffer> b = [m->device newBufferWithBytes:from length:size options:MTLResourceStorageModeShared];
    [enc setVertexBuffer:b offset:0 atIndex:at];
    [enc setFragmentBuffer:b offset:0 atIndex:at];
}

static void look_draw_effect(UiMetal *m, BloodTypeLooks *l, id<MTLCommandBuffer> cb, BloodTypeLookTarget *on, bool bytes, const LookStep *s) {
    const LookEffect *e = s->effect;
    uint32_t kind = (uint32_t)e->v[2];
    float inst[LOOK_INST];
    look_instance(s, m->scale, (uint32_t)l->w, (uint32_t)l->h, inst);
    if (!(inst[10] > inst[8] && inst[11] > inst[9])) return;
    const char *text = bloodtype_fx_msl[kind];
    if (!l->effect[bytes][kind] && !l->refused[bytes][kind]) {
        l->effect[bytes][kind] = text[0] ? look_pipeline(m, l, text, strlen(text), @"vs", @"fs", bytes, true) : nil;
        l->refused[bytes][kind] = l->effect[bytes][kind] == nil;
    }
    BloodTypeLookTarget *behind = l->effect[bytes][kind] ? look_target(m, l, LOOK_BEHIND) : nil;
    if (!behind) return;
    bool reads = e->v[3] > 0.5f;
    if (reads) {
        id<MTLBlitCommandEncoder> blit = [cb blitCommandEncoder];
        if (!blit) return;
        [blit copyFromTexture:on->bytes sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0) sourceSize:MTLSizeMake(l->w, l->h, 1)
                    toTexture:behind->bytes destinationSlice:0 destinationLevel:0 destinationOrigin:MTLOriginMake(0, 0, 0)];
        [blit endEncoding];
    }
    id<MTLRenderCommandEncoder> enc = look_pass(cb, bytes ? on->bytes : on->linear, false);
    if (!enc) return;
    static const float nothing[4];
    size_t data = e->data ? e->data * sizeof(float) : sizeof(nothing);
    const float globals[4] = { (float)l->w, (float)l->h, 1.0f, bytes ? 1.0f : 0.0f };
    const float encoding[4] = { bytes ? 1.0f : 0.0f, reads ? 1.0f : 0.0f, 0.0f, 0.0f };
    const uint32_t sizes[4] = { (uint32_t)sizeof(inst), (uint32_t)data, 0u, 0u };
    [enc setRenderPipelineState:l->effect[bytes][kind]];
    look_bytes(m, enc, globals, sizeof(globals), 0);
    look_bytes(m, enc, inst, sizeof(inst), 1);
    look_bytes(m, enc, e->data ? e->v + LOOK_EFFECT_HEAD + LOOK_INST : nothing, data, 2);
    look_bytes(m, enc, encoding, sizeof(encoding), 3);
    look_bytes(m, enc, sizes, sizeof(sizes), 4);
    id<MTLTexture> under = bytes ? behind->bytes : behind->linear;
    for (NSUInteger i = 0; i < 3; i++) [enc setFragmentTexture:under atIndex:i];
    [enc setFragmentSamplerState:l->sampler atIndex:0];
    [enc drawPrimitives:MTLPrimitiveTypeTriangleStrip vertexStart:0 vertexCount:4];
    [enc endEncoding];
}

// Draws the surface in `from` through its shader and lays it on `on`.
static bool look_shade(UiMetal *m, BloodTypeLooks *l, id<MTLCommandBuffer> cb, BloodTypeLookTarget *from, BloodTypeLookTarget *on, bool bytes, const LookMark *mark) {
    BloodTypeLookTarget *t = l->target[LOOK_SHADED];
    id<MTLRenderCommandEncoder> enc = look_pass(cb, t->bytes, true);
    if (!enc) return false;
    // What the surface drew outside itself (a shadow) stays as it is.
    look_lay(m, l, enc, from->linear, true, LOOK_ENCODE, NULL);
    LookBox b = look_box(mark, m->scale, (uint32_t)l->w, (uint32_t)l->h);
    if (b.x1 > b.x0 && b.y1 > b.y0) {
        uint8_t u[LOOK_UNIFORMS];
        look_uniforms(mark, l->records.shader[mark->surface], m->scale, (uint32_t)l->w, (uint32_t)l->h, u);
        MTLScissorRect cut = { (NSUInteger)b.x0, (NSUInteger)b.y0, (NSUInteger)(b.x1 - b.x0), (NSUInteger)(b.y1 - b.y0) };
        [enc setScissorRect:cut];
        [enc setRenderPipelineState:l->shader[mark->surface]];
        look_bytes(m, enc, u, sizeof(u), 0);
        [enc setFragmentTexture:from->linear atIndex:0];
        [enc setFragmentSamplerState:l->sampler atIndex:0];
        [enc drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
    }
    [enc endEncoding];
    enc = look_pass(cb, bytes ? on->bytes : on->linear, false);
    if (!enc) return false;
    look_lay(m, l, enc, t->bytes, bytes, bytes ? LOOK_AS_IS : LOOK_DECODE, mark);
    [enc endEncoding];
    return true;
}

// Everything this frame needs, made first, so that a frame that can't be dressed draws plain. Call with
// `look_mu` held.
static bool looks_ready(UiMetal *m, id<MTLTexture> target, LookPlan *plan) {
    BloodTypeLooks *l = m->looks;
    if (!l || l->marks.n == 0u) return false;
    for (uint32_t i = 0u; i < LOOK_SURFACES; i++) if (!l->shader[i]) l->records.shader[i] = NULL;
    if (!look_plan(&l->records, &l->marks, plan)) return false;
    if (l->w != target.width || l->h != target.height) {
        for (uint32_t i = 0u; i < LOOK_DEPTH + 3u; i++) l->target[i] = nil;
        l->w = target.width;
        l->h = target.height;
    }
    if (!l->sampler) {
        MTLSamplerDescriptor *sd = [[MTLSamplerDescriptor alloc] init];
        sd.minFilter = MTLSamplerMinMagFilterLinear;
        sd.magFilter = MTLSamplerMinMagFilterLinear;
        l->sampler = [m->device newSamplerStateWithDescriptor:sd];
    }
    for (int i = 0; i < 2; i++) {
        if (!l->copy[i]) l->copy[i] = look_pipeline(m, l, bloodtype_copy_msl, strlen(bloodtype_copy_msl), @"copy_vertex", @"copy_fragment", i, true);
        if (!l->copy[i]) return false;
    }
    if (!l->sampler || !look_target(m, l, 0u)) return false;
    uint32_t depth = 0u;
    for (uint32_t i = 0u; i < plan->n; i++) {
        if (plan->step[i].what == LOOK_PUSH && !look_target(m, l, ++depth)) return false;
        if (plan->step[i].what == LOOK_SHADE) { depth--; if (!look_target(m, l, LOOK_SHADED)) return false; }
    }
    return true;
}

// Draws the frame step by step and lays it on `target`. Call with `look_mu` held.
static bool looks_encode(UiMetal *m, const LookPlan *plan, id<MTLCommandBuffer> cb, id<MTLTexture> target,
    const UiLastFrame *f, const UiMetalPipelines *psos, const UiMaterialPipelines *mats, bool frost) {
    BloodTypeLooks *l = m->looks;
    const FrameUniforms *u = &f->uniforms;
    // One texture a surface with a shader, the window's at the bottom: that one, and the window's own
    // surface over it, blend as sRGB.
    uint32_t depth = 0u, seen = 1u;
    id<MTLRenderCommandEncoder> enc = look_pass(cb, l->target[0]->linear, true);
    if (!enc) return false;
    for (uint32_t i = 0u; i < plan->n; i++) {
        const LookStep *s = &plan->step[i];
        id<MTLTexture> on = l->target[depth]->linear;
        switch (s->what) {
        case LOOK_BANDS:
            if (!enc) enc = look_pass(cb, on, false);
            if (!enc) return false;
            bind_target_px(enc, on);
            draw_base(m, enc, u, psos, mats, f, s->lo, s->hi);
            break;
        case LOOK_OVERLAY:
            if (frost) {
                if (enc) [enc endEncoding];
                enc = frost_under(m, cb, on, f, psos);
            } else if (!enc) enc = look_pass(cb, on, false);
            if (!enc) return false;
            bind_target_px(enc, on);
            draw_overlay(m, enc, u, psos, mats, f);
            break;
        case LOOK_PUSH:
            if (enc) [enc endEncoding];
            enc = look_pass(cb, l->target[++depth]->linear, true);
            if (!enc) return false;
            if (s->mark->surface < LOOK_WINDOWS) seen = 2u;
            break;
        case LOOK_DRAW:
            if (enc) [enc endEncoding];
            enc = nil;
            look_draw_effect(m, l, cb, l->target[depth], depth < seen, s);
            break;
        case LOOK_SHADE:
            if (enc) [enc endEncoding];
            enc = nil;
            depth--;
            if (!look_shade(m, l, cb, l->target[depth + 1u], l->target[depth], depth < seen, s->mark)) return false;
            break;
        }
    }
    if (enc) [enc endEncoding];
    enc = look_pass(cb, target, true);
    if (!enc) return false;
    look_lay(m, l, enc, l->target[0]->linear, false, LOOK_AS_IS, NULL);
    [enc endEncoding];
    return true;
}
