// Draws a theme's shaders and effects on Linux, following `looks_plan.h`. Included by
// `wgpu_linux.c`, whose renderer and helpers it uses.
#pragma once
#include "../looks_plan.h"
#include "looks_wgsl.h"

#define LOOK_ALIGN 256u

typedef struct {
    WGPUTexture     tex;
    // As `ui` draws (linear light, stored as sRGB), and the same bytes as they are.
    WGPUTextureView linear, bytes;
} LookTarget;

struct UiLooks {
    float              *v;
    uint32_t            v_cap;
    LookRecords         records;
    LookMarks           marks;
    char                error[512];
    // [0] targets drawn through their sRGB view, [1] through their bytes.
    WGPURenderPipeline  copy[2], effect[2][LOOK_KINDS];
    WGPURenderPipeline  shader[LOOK_SURFACES];
    WGPUBindGroupLayout one, inst, under;
    WGPUPipelineLayout  one_pl, effect_pl;
    WGPUBuffer          buf;
    uint64_t            buf_size, used;
    // One for the window, one for each open surface, one a shader draws into, one a copy of what is
    // under an effect.
    LookTarget          target[LOOK_DEPTH + 3u];
    uint32_t            w, h;
};
#define LOOK_SHADED (LOOK_DEPTH + 1u)
#define LOOK_BEHIND (LOOK_DEPTH + 2u)

static UiLooks *looks_of(UiGpu *g) {
    if (!g->looks) g->looks = calloc(1, sizeof(UiLooks));
    return g->looks;
}

static WGPUTextureFormat bytes_of(WGPUTextureFormat f) {
    if (f == WGPUTextureFormat_BGRA8UnormSrgb) return WGPUTextureFormat_BGRA8Unorm;
    if (f == WGPUTextureFormat_RGBA8UnormSrgb) return WGPUTextureFormat_RGBA8Unorm;
    return f;
}

static void drop_target(LookTarget *t) {
    if (t->bytes) wgpuTextureViewRelease(t->bytes);
    if (t->linear) wgpuTextureViewRelease(t->linear);
    if (t->tex) wgpuTextureRelease(t->tex);
    *t = (LookTarget){ 0 };
}

static WGPUBindGroupLayout look_layout(UiGpu *g, const WGPUBindGroupLayoutEntry *e, size_t n) {
    WGPUBindGroupLayoutDescriptor d = WGPU_BIND_GROUP_LAYOUT_DESCRIPTOR_INIT;
    d.entryCount = n;
    d.entries = e;
    return wgpuDeviceCreateBindGroupLayout(g->device, &d);
}

static WGPUBindGroupLayoutEntry look_entry(uint32_t binding, WGPUBufferBindingType buffer, bool texture) {
    WGPUBindGroupLayoutEntry e = WGPU_BIND_GROUP_LAYOUT_ENTRY_INIT;
    e.binding = binding;
    e.visibility = WGPUShaderStage_Vertex | WGPUShaderStage_Fragment;
    if (buffer != WGPUBufferBindingType_BindingNotUsed) e.buffer.type = buffer;
    else if (texture) {
        e.texture.sampleType = WGPUTextureSampleType_Float;
        e.texture.viewDimension = WGPUTextureViewDimension_2D;
    } else e.sampler.type = WGPUSamplerBindingType_Filtering;
    return e;
}

static bool look_layouts(UiGpu *g, UiLooks *l) {
    if (l->effect_pl) return true;
    const WGPUBufferBindingType none = WGPUBufferBindingType_BindingNotUsed, uni = WGPUBufferBindingType_Uniform,
        table = WGPUBufferBindingType_ReadOnlyStorage;
    l->one = look_layout(g, (WGPUBindGroupLayoutEntry[]){ look_entry(0, none, true), look_entry(1, none, false), look_entry(2, uni, false) }, 3);
    l->inst = look_layout(g, (WGPUBindGroupLayoutEntry[]){ look_entry(0, uni, false), look_entry(1, table, false), look_entry(2, table, false) }, 3);
    l->under = look_layout(g, (WGPUBindGroupLayoutEntry[]){ look_entry(0, none, true), look_entry(1, none, true), look_entry(2, none, false),
        look_entry(3, none, true), look_entry(4, uni, false) }, 5);
    if (!l->one || !l->inst || !l->under) return false;
    WGPUPipelineLayoutDescriptor d = WGPU_PIPELINE_LAYOUT_DESCRIPTOR_INIT;
    d.bindGroupLayoutCount = 1;
    d.bindGroupLayouts = &l->one;
    l->one_pl = wgpuDeviceCreatePipelineLayout(g->device, &d);
    WGPUBindGroupLayout both[2] = { l->inst, l->under };
    d.bindGroupLayoutCount = 2;
    d.bindGroupLayouts = both;
    l->effect_pl = wgpuDeviceCreatePipelineLayout(g->device, &d);
    return l->one_pl && l->effect_pl;
}

typedef struct { char *to; size_t cap; bool failed; } LookScope;

static void on_look_error(WGPUPopErrorScopeStatus st, WGPUErrorType type, WGPUStringView msg, void *u1, void *u2) {
    (void)u2;
    LookScope *s = u1;
    if (st != WGPUPopErrorScopeStatus_Success || type == WGPUErrorType_NoError) return;
    s->failed = true;
    size_t n = msg.data ? (msg.length == WGPU_STRLEN ? strlen(msg.data) : msg.length) : 0;
    if (n >= s->cap) n = s->cap - 1;
    if (n) memcpy(s->to, msg.data, n);
    s->to[n] = 0;
}

// Compiles inside an error scope: a shader the GPU refuses is a message, never the app's end.
static WGPURenderPipeline look_pipeline(UiGpu *g, UiLooks *l, const char *text, WGPUPipelineLayout pl, const char *vs, const char *fs,
    WGPUTextureFormat format, WGPUPrimitiveTopology topology, bool blend) {
    char why[sizeof(l->error)] = { 0 };
    LookScope scope = { .to = why, .cap = sizeof(why) };
    wgpuDevicePushErrorScope(g->device, WGPUErrorFilter_Validation);
    WGPUShaderSourceWGSL wgsl = WGPU_SHADER_SOURCE_WGSL_INIT;
    wgsl.code = sv(text);
    WGPUShaderModuleDescriptor md = WGPU_SHADER_MODULE_DESCRIPTOR_INIT;
    md.nextInChain = &wgsl.chain;
    WGPUShaderModule mod = wgpuDeviceCreateShaderModule(g->device, &md);
    WGPURenderPipeline p = NULL;
    if (mod) {
        WGPUBlendComponent over = { .operation = WGPUBlendOperation_Add, .srcFactor = WGPUBlendFactor_One, .dstFactor = WGPUBlendFactor_OneMinusSrcAlpha };
        WGPUBlendState both = { .color = over, .alpha = over };
        WGPUColorTargetState target = WGPU_COLOR_TARGET_STATE_INIT;
        target.format = format;
        target.blend = blend ? &both : NULL;
        target.writeMask = WGPUColorWriteMask_All;
        WGPUFragmentState frag = WGPU_FRAGMENT_STATE_INIT;
        frag.module = mod;
        frag.entryPoint = sv(fs);
        frag.targetCount = 1;
        frag.targets = &target;
        WGPURenderPipelineDescriptor d = WGPU_RENDER_PIPELINE_DESCRIPTOR_INIT;
        d.layout = pl;
        d.vertex.module = mod;
        d.vertex.entryPoint = sv(vs);
        d.primitive.topology = topology;
        d.multisample.count = 1;
        d.multisample.mask = 0xFFFFFFFFu;
        d.fragment = &frag;
        p = wgpuDeviceCreateRenderPipeline(g->device, &d);
        wgpuShaderModuleRelease(mod);
    }
    WGPUPopErrorScopeCallbackInfo info = WGPU_POP_ERROR_SCOPE_CALLBACK_INFO_INIT;
    info.mode = WGPUCallbackMode_AllowSpontaneous;
    info.callback = on_look_error;
    info.userdata1 = &scope;
    // wgpu-native answers inside the call.
    wgpuDevicePopErrorScope(g->device, info);
    if (!scope.failed && p) return p;
    if (p) wgpuRenderPipelineRelease(p);
    snprintf(l->error, sizeof(l->error), "%s", why[0] ? why : "the graphics driver refused it");
    return NULL;
}

bool ui_gpu_set_shader(UiGpu *g, uint32_t surface, const uint8_t *text, uint64_t len) {
    UiLooks *l = g ? looks_of(g) : NULL;
    if (!l || surface >= LOOK_SURFACES) return false;
    if (l->shader[surface]) wgpuRenderPipelineRelease(l->shader[surface]);
    l->shader[surface] = NULL;
    l->error[0] = 0;
    if (!text || len == 0u) return true;
    char *c = malloc(len + 1u);
    if (!c || !look_layouts(g, l)) { free(c); return false; }
    memcpy(c, text, len);
    c[len] = 0;
    l->shader[surface] = look_pipeline(g, l, c, l->one_pl, "rune_vs_main", "fs_main", bytes_of(g->view_fmt), WGPUPrimitiveTopology_TriangleList, false);
    free(c);
    return l->shader[surface] != NULL;
}

void ui_gpu_set_looks(UiGpu *g, const float *v, uint64_t count) {
    UiLooks *l = g ? (count ? looks_of(g) : g->looks) : NULL;
    if (!l) return;
    memset(&l->records, 0, sizeof(l->records));
    if (!v || count == 0u || count > LOOK_FLOATS) return;
    if (count > l->v_cap) {
        float *more = realloc(l->v, count * sizeof(float));
        if (!more) return;
        l->v = more;
        l->v_cap = (uint32_t)count;
    }
    memcpy(l->v, v, count * sizeof(float));
    look_read(l->v, (uint32_t)count, &l->records);
}

uint64_t ui_gpu_look_error(UiGpu *g, uint8_t *out, uint64_t cap) {
    if (!g || !g->looks || !out) return 0;
    uint64_t n = strlen(g->looks->error);
    if (n > cap) n = cap;
    memcpy(out, g->looks->error, n);
    return n;
}

// Where the last frame's surfaces were: five floats each, the surface and its rectangle in points.
uint64_t ui_gpu_look_places(UiGpu *g, float *out, uint64_t cap) {
    if (!g || !g->looks || !out) return 0;
    uint64_t n = 0;
    for (uint32_t i = 0u; i < g->looks->marks.n && n + 5u <= cap; i++, n += 5u) {
        out[n] = (float)g->looks->marks.at[i].surface;
        memcpy(out + n + 1u, g->looks->marks.at[i].rect, 4u * sizeof(float));
    }
    return n;
}

static LookTarget *look_target(UiGpu *g, UiLooks *l, uint32_t i) {
    if (l->w != g->px_w || l->h != g->px_h) {
        for (uint32_t k = 0u; k < LOOK_DEPTH + 3u; k++) drop_target(&l->target[k]);
        l->w = g->px_w;
        l->h = g->px_h;
    }
    LookTarget *t = &l->target[i];
    if (t->tex) return t;
    WGPUTextureFormat linear = g->view_fmt, bytes = bytes_of(linear);
    WGPUTextureDescriptor d = WGPU_TEXTURE_DESCRIPTOR_INIT;
    d.usage = WGPUTextureUsage_RenderAttachment | WGPUTextureUsage_TextureBinding | WGPUTextureUsage_CopySrc | WGPUTextureUsage_CopyDst;
    d.size = (WGPUExtent3D){ l->w, l->h, 1 };
    d.format = bytes;
    d.viewFormatCount = 1;
    d.viewFormats = &linear;
    t->tex = wgpuDeviceCreateTexture(g->device, &d);
    if (t->tex) {
        WGPUTextureViewDescriptor vd = WGPU_TEXTURE_VIEW_DESCRIPTOR_INIT;
        vd.dimension = WGPUTextureViewDimension_2D;
        vd.mipLevelCount = 1;
        vd.arrayLayerCount = 1;
        vd.format = linear;
        t->linear = wgpuTextureCreateView(t->tex, &vd);
        vd.format = bytes;
        t->bytes = wgpuTextureCreateView(t->tex, &vd);
    }
    if (!t->linear || !t->bytes) { drop_target(t); return NULL; }
    return t;
}

static uint64_t look_room(uint64_t size) { return (size + LOOK_ALIGN - 1u) / LOOK_ALIGN * LOOK_ALIGN; }

// Puts `size` bytes in this frame's buffer and answers where.
static uint64_t look_put(UiGpu *g, UiLooks *l, const void *from, uint64_t size) {
    uint64_t at = l->used;
    wgpuQueueWriteBuffer(g->queue, l->buf, at, from, size);
    l->used += look_room(size);
    return at;
}

static WGPUBindGroupEntry look_bind(uint32_t binding, WGPUTextureView view, WGPUSampler sampler, WGPUBuffer buffer, uint64_t at, uint64_t size) {
    WGPUBindGroupEntry e = WGPU_BIND_GROUP_ENTRY_INIT;
    e.binding = binding;
    e.textureView = view;
    e.sampler = sampler;
    e.buffer = buffer;
    if (buffer) { e.offset = at; e.size = size; }
    return e;
}

static void look_group(UiGpu *g, WGPURenderPassEncoder rp, uint32_t at, WGPUBindGroupLayout layout, const WGPUBindGroupEntry *e, size_t n) {
    WGPUBindGroupDescriptor d = WGPU_BIND_GROUP_DESCRIPTOR_INIT;
    d.layout = layout;
    d.entryCount = n;
    d.entries = e;
    WGPUBindGroup group = wgpuDeviceCreateBindGroup(g->device, &d);
    if (!group) return;
    wgpuRenderPassEncoderSetBindGroup(rp, at, group, 0, NULL);
    wgpuBindGroupRelease(group);
}

static WGPURenderPassEncoder look_pass(WGPUCommandEncoder enc, WGPUTextureView view, const WGPUColor *clear) {
    WGPURenderPassColorAttachment ca = WGPU_RENDER_PASS_COLOR_ATTACHMENT_INIT;
    ca.view = view;
    ca.loadOp = clear ? WGPULoadOp_Clear : WGPULoadOp_Load;
    ca.storeOp = WGPUStoreOp_Store;
    if (clear) ca.clearValue = *clear;
    WGPURenderPassDescriptor d = WGPU_RENDER_PASS_DESCRIPTOR_INIT;
    d.colorAttachmentCount = 1;
    d.colorAttachments = &ca;
    return wgpuCommandEncoderBeginRenderPass(enc, &d);
}

static void end_pass(WGPURenderPassEncoder rp) {
    if (!rp) return;
    wgpuRenderPassEncoderEnd(rp);
    wgpuRenderPassEncoderRelease(rp);
}

static bool look_scissor(UiGpu *g, WGPURenderPassEncoder rp, LookBox b) {
    (void)g;
    if (!(b.x1 > b.x0 && b.y1 > b.y0)) return false;
    wgpuRenderPassEncoderSetScissorRect(rp, (uint32_t)b.x0, (uint32_t)b.y0, (uint32_t)(b.x1 - b.x0), (uint32_t)(b.y1 - b.y0));
    return true;
}

static void look_lay(UiGpu *g, UiLooks *l, WGPURenderPassEncoder rp, WGPUTextureView from, bool bytes, float mode, const LookMark *m) {
    float u[12];
    look_copy(mode, m, g->scale, g->px_w, g->px_h, u);
    uint64_t at = look_put(g, l, u, sizeof(u));
    wgpuRenderPassEncoderSetPipeline(rp, l->copy[bytes]);
    look_group(g, rp, 0, l->one, (WGPUBindGroupEntry[]){ look_bind(0, from, NULL, NULL, 0, 0), look_bind(1, NULL, g->linear, NULL, 0, 0),
        look_bind(2, NULL, NULL, l->buf, at, sizeof(u)) }, 3);
    wgpuRenderPassEncoderDraw(rp, 3, 1, 0, 0);
}

static WGPURenderPipeline look_effect_pso(UiGpu *g, UiLooks *l, uint32_t kind, bool bytes) {
    WGPURenderPipeline *p = &l->effect[bytes][kind];
    if (!*p) *p = look_pipeline(g, l, bloodtype_fx_wgsl[kind], l->effect_pl, "vs", "fs", bytes ? bytes_of(g->view_fmt) : g->view_fmt, WGPUPrimitiveTopology_TriangleStrip, true);
    return *p;
}

static void look_draw_effect(UiGpu *g, UiLooks *l, WGPUCommandEncoder enc, LookTarget *on, bool bytes, const LookStep *s) {
    const LookEffect *e = s->effect;
    WGPURenderPipeline pso = look_effect_pso(g, l, (uint32_t)e->v[2], bytes);
    LookTarget *behind = pso ? look_target(g, l, LOOK_BEHIND) : NULL;
    if (!behind) return;
    bool reads = e->v[3] > 0.5f;
    if (reads) {
        WGPUTexelCopyTextureInfo src = WGPU_TEXEL_COPY_TEXTURE_INFO_INIT, dst = WGPU_TEXEL_COPY_TEXTURE_INFO_INIT;
        src.texture = on->tex;
        dst.texture = behind->tex;
        WGPUExtent3D size = { l->w, l->h, 1 };
        wgpuCommandEncoderCopyTextureToTexture(enc, &src, &dst, &size);
    }
    float inst[LOOK_INST], globals[4] = { (float)l->w, (float)l->h, 1.0f, bytes ? 1.0f : 0.0f };
    float encoding[4] = { bytes ? 1.0f : 0.0f, reads ? 1.0f : 0.0f, 0.0f, 0.0f };
    static const float nothing[4];
    look_instance(s, g->scale, l->w, l->h, inst);
    if (!(inst[10] > inst[8] && inst[11] > inst[9])) return;
    uint64_t data = e->data ? e->data * sizeof(float) : sizeof(nothing);
    uint64_t ga = look_put(g, l, globals, sizeof(globals)), ea = look_put(g, l, encoding, sizeof(encoding));
    uint64_t ia = look_put(g, l, inst, sizeof(inst));
    uint64_t da = look_put(g, l, e->data ? e->v + LOOK_EFFECT_HEAD + LOOK_INST : nothing, data);
    WGPURenderPassEncoder rp = look_pass(enc, bytes ? on->bytes : on->linear, NULL);
    if (!rp) return;
    WGPUTextureView under = bytes ? behind->bytes : behind->linear;
    wgpuRenderPassEncoderSetPipeline(rp, pso);
    look_group(g, rp, 0, l->inst, (WGPUBindGroupEntry[]){ look_bind(0, NULL, NULL, l->buf, ga, sizeof(globals)),
        look_bind(1, NULL, NULL, l->buf, ia, sizeof(inst)), look_bind(2, NULL, NULL, l->buf, da, data) }, 3);
    look_group(g, rp, 1, l->under, (WGPUBindGroupEntry[]){ look_bind(0, under, NULL, NULL, 0, 0), look_bind(1, under, NULL, NULL, 0, 0),
        look_bind(2, NULL, g->linear, NULL, 0, 0), look_bind(3, under, NULL, NULL, 0, 0), look_bind(4, NULL, NULL, l->buf, ea, sizeof(encoding)) }, 5);
    wgpuRenderPassEncoderDraw(rp, 4, 1, 0, 0);
    end_pass(rp);
}

// Draws the surface in `from` through its shader and lays it on `on`.
static void look_shade(UiGpu *g, UiLooks *l, WGPUCommandEncoder enc, LookTarget *from, LookTarget *on, bool bytes, const LookMark *m) {
    LookTarget *t = look_target(g, l, LOOK_SHADED);
    WGPURenderPassEncoder rp = t ? look_pass(enc, t->bytes, &(WGPUColor){ 0 }) : NULL;
    if (!rp) return;
    // What the surface drew outside itself (a shadow) stays as it is.
    look_lay(g, l, rp, from->linear, true, LOOK_ENCODE, NULL);
    if (look_scissor(g, rp, look_box(m, g->scale, l->w, l->h))) {
        uint8_t u[LOOK_UNIFORMS];
        look_uniforms(m, l->records.shader[m->surface], g->scale, l->w, l->h, u);
        uint64_t at = look_put(g, l, u, sizeof(u));
        wgpuRenderPassEncoderSetPipeline(rp, l->shader[m->surface]);
        look_group(g, rp, 0, l->one, (WGPUBindGroupEntry[]){ look_bind(0, from->linear, NULL, NULL, 0, 0), look_bind(1, NULL, g->linear, NULL, 0, 0),
            look_bind(2, NULL, NULL, l->buf, at, sizeof(u)) }, 3);
        wgpuRenderPassEncoderDraw(rp, 3, 1, 0, 0);
    }
    end_pass(rp);
    rp = look_pass(enc, bytes ? on->bytes : on->linear, NULL);
    if (!rp) return;
    look_lay(g, l, rp, t->bytes, bytes, bytes ? LOOK_AS_IS : LOOK_DECODE, m);
    end_pass(rp);
}

// Everything this frame needs, made first, so that a frame that can't be dressed draws plain.
static bool looks_ready(UiGpu *g, LookPlan *plan) {
    UiLooks *l = g->looks;
    if (!l || l->marks.n == 0u) return false;
    for (uint32_t i = 0u; i < LOOK_SURFACES; i++) if (!l->shader[i]) l->records.shader[i] = NULL;
    if (!look_plan(&l->records, &l->marks, plan) || !look_layouts(g, l)) return false;
    for (int i = 0; i < 2; i++) {
        if (!l->copy[i]) l->copy[i] = look_pipeline(g, l, bloodtype_copy_wgsl, l->one_pl, "copy_vertex", "copy_fragment", i ? bytes_of(g->view_fmt) : g->view_fmt, WGPUPrimitiveTopology_TriangleList, true);
        if (!l->copy[i]) return false;
    }
    if (!look_target(g, l, 0u)) return false;
    uint64_t need = LOOK_ALIGN;
    uint32_t depth = 0u;
    for (uint32_t i = 0u; i < plan->n; i++) {
        const LookStep *s = &plan->step[i];
        if (s->what == LOOK_PUSH && !look_target(g, l, ++depth)) return false;
        if (s->what == LOOK_SHADE) { depth--; need += 3u * look_room(LOOK_UNIFORMS); }
        if (s->what == LOOK_DRAW) need += 3u * LOOK_ALIGN + look_room(s->effect->data * sizeof(float) + 16u);
    }
    if (need > l->buf_size) {
        if (l->buf) wgpuBufferRelease(l->buf);
        l->buf_size = need * 2u;
        l->buf = make_buffer(g, WGPUBufferUsage_Uniform | WGPUBufferUsage_Storage, l->buf_size);
        if (!l->buf) { l->buf_size = 0u; return false; }
    }
    l->used = 0u;
    return true;
}

static void looks_destroy(UiGpu *g) {
    UiLooks *l = g->looks;
    if (!l) return;
    for (uint32_t i = 0u; i < LOOK_DEPTH + 3u; i++) drop_target(&l->target[i]);
    for (uint32_t i = 0u; i < LOOK_SURFACES; i++) if (l->shader[i]) wgpuRenderPipelineRelease(l->shader[i]);
    for (int b = 0; b < 2; b++) {
        if (l->copy[b]) wgpuRenderPipelineRelease(l->copy[b]);
        for (uint32_t k = 0u; k < LOOK_KINDS; k++) if (l->effect[b][k]) wgpuRenderPipelineRelease(l->effect[b][k]);
    }
    if (l->buf) wgpuBufferRelease(l->buf);
    if (l->one_pl) wgpuPipelineLayoutRelease(l->one_pl);
    if (l->effect_pl) wgpuPipelineLayoutRelease(l->effect_pl);
    if (l->one) wgpuBindGroupLayoutRelease(l->one);
    if (l->inst) wgpuBindGroupLayoutRelease(l->inst);
    if (l->under) wgpuBindGroupLayoutRelease(l->under);
    free(l->v);
    free(l);
    g->looks = NULL;
}
