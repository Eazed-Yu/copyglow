#include "feedback.h"
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/extensions/Xfixes.h>
#include <X11/extensions/Xrandr.h>
#include <X11/extensions/shape.h>
#include <cairo-xlib.h>
#include <pango/pangocairo.h>
#include <glib-unix.h>
#include <math.h>

enum {
    label_height = 44,
    capsule_height = 24,
    hold_ms = 200,
    exit_ms = 610,
    duration_ms = 780
};

static Display *display;
static Visual *visual;
static Atom compositor;
static Pixmap buffer;
static gboolean transparent;
static XRRMonitorInfo *monitors;
static int monitor_count;
static Window root, hud;
static Feedback *prefs;
static cairo_surface_t *surface;
static int change_event, scale, hud_width, hud_percent;
static int pointer_x, pointer_y;
static FeedbackStyle hud_style;
static guint watch, timer, refresh_hz = 60;
static gint64 started;

// Both styles keep a 9 px margin, so the gap to the pointer depends only on the content.
static int canvas_width(FeedbackContent content) {
    if (content == FEEDBACK_TEXT_ONLY) return 74;
    return content == FEEDBACK_TEXT_CHECK ? 86 : 61;
}

static double capsule_width(FeedbackContent content) {
    return canvas_width(content) - 18;
}

static double size_scale(const Feedback *config) {
    return CLAMP(config->size, 75, 200) / 100.0;
}

static double opacity_alpha(const Feedback *config) {
    return CLAMP(config->opacity, 50, 100) / 100.0;
}

// Where the eye finds the middle of the capsule. In "已复制 ✓" the word outweighs the thin check,
// so it sits just right of the word's center (37) and left of the capsule's (43). A lone check
// is centered.
static double visual_center(FeedbackContent content) {
    return content == FEEDBACK_TEXT_CHECK ? 40 : canvas_width(content) / 2.0;
}

static double clamp01(double v) {
    return v < 0.0 ? 0.0 : (v > 1.0 ? 1.0 : v);
}

static double progress(double ms, double start, double duration) {
    double t = clamp01((ms - start) / duration);
    return t * t * (3 - 2 * t);
}

static void set_color(cairo_t *cr, unsigned rgb, double alpha) {
    cairo_set_source_rgba(cr, (rgb >> 16 & 255) / 255.0, (rgb >> 8 & 255) / 255.0, (rgb & 255) / 255.0, alpha);
}

static void capsule(cairo_t *cr, double x, double y, double width, double height) {
    double radius = height / 2, dx = width / 2 - radius;
    cairo_new_sub_path(cr);
    cairo_arc(cr, x + dx, y, radius, -G_PI_2, G_PI_2);
    cairo_arc(cr, x - dx, y, radius, G_PI_2, 3 * G_PI_2);
    cairo_close_path(cr);
}

static void outline(cairo_t *cr, FeedbackStyle style, double x, double y, double w, double h, double inset) {
    double radius = h / (style == FEEDBACK_LINEAR ? 3 : 5) - inset;
    if (style != FEEDBACK_LINEAR && style != FEEDBACK_VERCEL) {
        capsule(cr, x, y, w - 2 * inset, h - 2 * inset);
        return;
    }
    double dx = w / 2 - inset - radius, dy = h / 2 - inset - radius;
    cairo_new_sub_path(cr);
    cairo_arc(cr, x + dx, y - dy, radius, -G_PI_2, 0);
    cairo_arc(cr, x + dx, y + dy, radius, 0, G_PI_2);
    cairo_arc(cr, x - dx, y + dy, radius, G_PI_2, G_PI);
    cairo_arc(cr, x - dx, y - dy, radius, G_PI, 3 * G_PI_2);
    cairo_close_path(cr);
}

static void add_stop(cairo_pattern_t *pattern, double at, unsigned rgb, double alpha) {
    cairo_pattern_add_color_stop_rgba(pattern, at, (rgb >> 16 & 255) / 255.0, (rgb >> 8 & 255) / 255.0,
                                      (rgb & 255) / 255.0, alpha);
}

static void fill_pattern(cairo_t *cr, cairo_pattern_t *pattern) {
    cairo_set_source(cr, pattern);
    cairo_fill(cr);
    cairo_pattern_destroy(pattern);
}

static void draw_check(cairo_t *cr, double x, double y, double size, double pen) {
    cairo_move_to(cr, x, y);
    cairo_rel_line_to(cr, size * clamp01(pen), size * clamp01(pen));
    if (pen > 1) cairo_rel_line_to(cr, size * 1.02 * (pen - 1), -size * 1.05 * (pen - 1));
    cairo_stroke(cr);
}

static void draw_content(cairo_t *cr, const Feedback *config, double ms, double cx, double exit, double pen,
                         unsigned text_rgb, unsigned check_rgb) {
    double y = label_height / 2.0;
    if (config->content == FEEDBACK_CHECK_ONLY) {
        if (pen <= 0) return;
        cairo_set_line_width(cr, 2.0);
        if (config->style == FEEDBACK_GLOSSY) {
            set_color(cr, 0x1F6347, 0.35);
            draw_check(cr, cx - 5, y + 0.8, 3.3, pen);
        }
        set_color(cr, check_rgb, 1);
        draw_check(cr, cx - 5, y, 3.3, pen);
        return;
    }

    PangoLayout *layout = pango_cairo_create_layout(cr);
    PangoFontDescription *font = pango_font_description_from_string("Sans 11.5px");
    pango_layout_set_font_description(layout, font);
    pango_layout_set_text(layout, "已复制", -1);
    int tw, th;
    pango_layout_get_pixel_size(layout, &tw, &th);
    double check_space = config->content == FEEDBACK_TEXT_CHECK ? 12 : 0;
    double left = (canvas_width(config->content) - tw - check_space) / 2.0;
    double offset = -5 * (1 - progress(ms, 18, 130)) + 5 * progress(ms, exit_ms, 125);
    const char *glyphs[] = {"已", "复", "制"};
    for (int i = 0; i < 3; ++i) {
        double enter = progress(ms, 18 + 23 * i, 86);
        double leave = progress(ms, exit_ms + 20 * i, 67);
        pango_layout_set_text(layout, glyphs[i], -1);
        set_color(cr, text_rgb, enter * (1 - leave));
        cairo_move_to(cr, left + i * tw / 3.0 + offset, y - th / 2.0);
        pango_cairo_show_layout(cr, layout);
    }
    pango_font_description_free(font);
    g_object_unref(layout);
    if (config->content == FEEDBACK_TEXT_CHECK && pen > 0) {
        set_color(cr, check_rgb, 1);
        cairo_set_line_width(cr, 1.45);
        draw_check(cr, left + tw + 4.5 + 9 * exit, y, 2.5, pen);
    }
}

static void draw_styled(cairo_t *cr, const Feedback *config, double ms, double cx, double w, double h,
                        double border, double exit, double pen) {
    double y = label_height / 2.0;
    unsigned ink = 0xFFFFFF, check = 0xFFFFFF;
    outline(cr, config->style, cx, y, w, h, 0);
    if (config->style == FEEDBACK_LINEAR) {
        for (int layer = 0; layer < 2; ++layer) {
            if (layer) outline(cr, config->style, cx, y, w, h, border / 2);
            cairo_pattern_t *gradient = cairo_pattern_create_linear(cx - w / 2, y - w * 0.18,
                                                                   cx + w / 2, y + w * 0.18);
            add_stop(gradient, 0, layer ? 0x303E43 : 0x8DC8C4, 1);
            add_stop(gradient, 1, layer ? 0x13171A : 0x424C53, 1);
            cairo_set_source(cr, gradient);
            cairo_pattern_destroy(gradient);
            if (!layer) cairo_fill(cr);
        }
        ink = 0xF2FAFA;
        check = 0x79EEDB;
    } else if (config->style == FEEDBACK_VERCEL) {
        set_color(cr, config->dark ? 0xFFFFFF : 0x080808, 1);
        ink = check = config->dark ? 0x101010 : 0xFFFFFF;
    } else if (config->style == FEEDBACK_DISCORD) {
        set_color(cr, 0x005D85, 1);
        cairo_fill(cr);
        capsule(cr, cx, y - h * 0.04, w, h * 0.92);
        set_color(cr, 0x0084B8, 1);
    } else {
        set_color(cr, config->dark ? 0x444444 : 0xD4D4D4, 1);
        cairo_fill(cr);
        capsule(cr, cx, y, w - border, h - border);
        set_color(cr, config->dark ? 0x0A0A0A : 0xFFFFFF, 1);
        ink = config->dark ? 0xEDEDED : 0x171717;
        check = config->dark ? 0x00DC82 : 0x008A4E;
    }
    cairo_fill_preserve(cr);
    cairo_clip(cr);
    draw_content(cr, config, ms, cx, exit, pen, ink, check);
}

// The green glass capsule from the app icon, with a white check and optional dark text.
static void draw_glossy(cairo_t *cr, const Feedback *config, double ms, double x, double w, double h,
                        double border, double exit, double pen, gboolean shadow) {
    double y = label_height / 2.0;
    double k = h / 24;  // Scales with the height, so the shadow stays on the canvas while moving.
    // Cairo has no blur. Stacked translucent outlines approximate one.
    for (int i = 5; shadow && i > 0; --i) {
        capsule(cr, x, y + 2 * k, w + 2 * i * k, h + 2 * i * k);
        set_color(cr, config->dark ? 0x000000 : 0x1F5C43, config->dark ? 0.09 : 0.045);
        cairo_fill(cr);
    }
    capsule(cr, x, y, w, h);
    set_color(cr, 0x4C9A77, 1);
    cairo_fill(cr);
    w -= border;
    h -= border;
    double top = y - h / 2;
    cairo_pattern_t *glass = cairo_pattern_create_linear(x - w / 2, y - w * 0.23, x + w / 2, y + w * 0.23);
    add_stop(glass, 0, 0x8BCCA4, 1);
    add_stop(glass, 0.5, 0x70BD8E, 1);
    add_stop(glass, 1, 0x55AA88, 1);
    capsule(cr, x, y, w, h);
    fill_pattern(cr, glass);
    cairo_pattern_t *shine = cairo_pattern_create_linear(0, top, 0, top + h * 0.6);
    add_stop(shine, 0, 0xFFFFFF, 0.24);
    add_stop(shine, 1, 0xFFFFFF, 0);
    capsule(cr, x, y, w, h);
    fill_pattern(cr, shine);
    capsule(cr, x, y, w - 1, h - 1);
    set_color(cr, 0xFFFFFF, 0.3);
    cairo_set_line_width(cr, 0.8);
    cairo_stroke(cr);
    capsule(cr, x, y, w, h);
    cairo_clip(cr);
    draw_content(cr, config, ms, x, exit, pen, 0x103E2D, 0xF6FCF8);
}

static void draw_capsule(cairo_t *cr, const Feedback *config, double ms, int device_scale, gboolean shadow) {
    double scale_size = size_scale(config);
    cairo_save(cr);
    cairo_scale(cr, scale_size, scale_size);
    double u = 1 - clamp01(ms / 165);
    double open = 1 - u * u * u, exit = progress(ms, exit_ms, 170);
    double travel = canvas_width(config->content) - 30;
    double left = 5 + 4 * open + travel * exit, right = 21 + travel * open + 4 * exit;
    double cx = (left + right) / 2, w = right - left, h = 12 + 12 * (open - exit);
    double border = 2.0 / (device_scale * scale_size), pen = 3 * progress(ms, 95, 105);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
    if (config->style == FEEDBACK_GLOSSY) draw_glossy(cr, config, ms, cx, w, h, border, exit, pen, shadow);
    else draw_styled(cr, config, ms, cx, w, h, border, exit, pen);
    cairo_restore(cr);
}

void feedback_draw_sample(cairo_t *cr, const Feedback *config, int device_scale) {
    cairo_push_group(cr);
    draw_capsule(cr, config, hold_ms, device_scale, TRUE);
    cairo_pop_group_to_source(cr);
    cairo_paint_with_alpha(cr, opacity_alpha(config));
}

static gboolean static_frame(void) {
    return !prefs->animate || !transparent;
}

static void draw_frame(double ms) {
    cairo_t *cr = cairo_create(surface);
    if (static_frame()) ms = hold_ms;
    cairo_set_operator(cr, CAIRO_OPERATOR_CLEAR);
    cairo_paint(cr);
    cairo_set_operator(cr, CAIRO_OPERATOR_OVER);
    cairo_scale(cr, scale, scale);
    cairo_push_group(cr);
    draw_capsule(cr, prefs, ms, scale, transparent);
    cairo_pop_group_to_source(cr);
    // X11 without a compositor has no per-pixel alpha; the shaped window shows the static capsule.
    double alpha = transparent ? opacity_alpha(prefs) * progress(ms, 0, 68) * (1 - progress(ms, 678, 102)) : 1.0;
    cairo_paint_with_alpha(cr, alpha);
    cairo_destroy(cr);
    cairo_surface_flush(surface);
}

// Center of mass of the cursor relative to its hotspot, ignoring padding and faint shadows.
static void cursor_center_offset(int *dx, int *dy) {
    *dx = *dy = 0;
    XFixesCursorImage *cursor = XFixesGetCursorImage(display);
    if (!cursor) return;
    gint64 sum_x = 0, sum_y = 0, count = 0;
    for (int row = 0; row < cursor->height; ++row) {
        for (int col = 0; col < cursor->width; ++col) {
            if ((cursor->pixels[(size_t)row * cursor->width + col] >> 24 & 255) < 128) continue;
            sum_x += 2 * col + 1;
            sum_y += 2 * row + 1;
            ++count;
        }
    }
    if (count) {
        *dx = (int)((sum_x + count) / (2 * count)) - cursor->xhot;
        *dy = (int)((sum_y + count) / (2 * count)) - cursor->yhot;
    }
    XFree(cursor);
}

static void hud_dimensions(int *w, int *h) {
    double k = size_scale(prefs);
    *w = (int)lround(canvas_width(prefs->content) * k * scale);
    *h = (int)lround(label_height * k * scale);
}

static gboolean place(void) {
    Window r, child;
    int x, y, dx, dy;
    unsigned int buttons;
    if (!XQueryPointer(display, root, &r, &child, &x, &y, &dx, &dy, &buttons)) return FALSE;
    pointer_x = x;
    pointer_y = y;
    int left = 0, top = 0, width = DisplayWidth(display, DefaultScreen(display));
    int height = DisplayHeight(display, DefaultScreen(display));
    for (int i = 0; i < monitor_count; ++i) {
        XRRMonitorInfo m = monitors[i];
        if (x >= m.x && x < m.x + m.width && y >= m.y && y < m.y + m.height) {
            left = m.x; top = m.y; width = m.width; height = m.height;
            break;
        }
    }
    int w, h;
    hud_dimensions(&w, &h);
    int gap = 20 * scale;
    int dx_cursor, dy_cursor;
    cursor_center_offset(&dx_cursor, &dy_cursor);  // Physical pixels, like XQueryPointer.
    // Align across the chosen direction only, so the gap still starts at the hotspot.
    double k = size_scale(prefs);
    int px = x + dx_cursor - (int)lround(visual_center(prefs->content) * k * scale);
    int py = y + dy_cursor - h / 2;
    switch (prefs->position) {
    case FEEDBACK_RIGHT:
        px = x + gap + w <= left + width ? x + gap : x - gap - w;
        break;
    case FEEDBACK_LEFT:
        px = x - gap - w >= left ? x - gap - w : x + gap;
        break;
    case FEEDBACK_ABOVE:
        py = y - gap - h >= top ? y - gap - h : y + gap;
        break;
    case FEEDBACK_BELOW:
        py = y + gap + h <= top + height ? y + gap : y - gap - h;
        break;
    }
    px = CLAMP(px, left, left + MAX(0, width - w));
    py = CLAMP(py, top, top + MAX(0, height - h));
    XMoveWindow(display, hud, px, py);
    return TRUE;
}

// Refresh rate of the monitor under the pointer, capped at 144 Hz.
static int pointer_refresh_hz(void) {
    double hz = 0;
    XRRScreenResources *res = XRRGetScreenResourcesCurrent(display, root);
    if (res) {
        for (int i = 0; i < res->ncrtc && hz <= 0; ++i) {
            XRRCrtcInfo *ci = XRRGetCrtcInfo(display, res, res->crtcs[i]);
            if (!ci) continue;
            if (ci->mode && pointer_x >= ci->x && pointer_x < ci->x + (int)ci->width &&
                pointer_y >= ci->y && pointer_y < ci->y + (int)ci->height) {
                for (int j = 0; j < res->nmode; ++j) {
                    XRRModeInfo *mode = &res->modes[j];
                    if (mode->id != ci->mode) continue;
                    double total = (double)mode->hTotal * mode->vTotal;
                    if (total > 0 && mode->dotClock > 0) {
                        hz = mode->dotClock / total;  // XRandR reports the dot clock in Hz.
                        if (mode->modeFlags & RR_DoubleScan) hz /= 2;
                        if (mode->modeFlags & RR_Interlace) hz *= 2;
                    }
                    break;
                }
            }
            XRRFreeCrtcInfo(ci);
        }
        XRRFreeScreenResources(res);
    }
    if (hz <= 0) {
        XRRScreenConfiguration *conf = XRRGetScreenInfo(display, root);
        if (conf) {
            hz = XRRConfigCurrentRate(conf);
            XRRFreeScreenConfigInfo(conf);
        }
    }
    if (hz <= 1) hz = 60;
    if (hz > 144) hz = 144;
    return (int)lround(hz);
}

static gboolean on_tick(gpointer unused) {
    (void)unused;
    timer = 0;
    // Xlib can consume clipboard notifications while querying the pointer.
    XEvent event;
    gboolean changed = FALSE;
    while (XCheckTypedEvent(display, change_event, &event))
        if (((XFixesSelectionNotifyEvent *)&event)->owner != None) changed = TRUE;
    if (changed && prefs->enabled) {
        feedback_preview();
        return G_SOURCE_REMOVE;
    }
    double ms = (g_get_monotonic_time() - started) / 1000.0;
    if (ms >= duration_ms) {
        XUnmapWindow(display, hud);
        XFlush(display);
        return G_SOURCE_REMOVE;
    }
    draw_frame(ms);
    XClearWindow(display, hud);
    XFlush(display);

    // Schedule from the start time, skipping missed frames and sleeping during the hold.
    gint64 now = g_get_monotonic_time() - started;
    gint64 next = duration_ms * 1000;
    if (!static_frame()) {
        if (ms >= hold_ms && ms < exit_ms) {
            next = exit_ms * 1000;
        } else {
            gint64 frame = now * refresh_hz / G_USEC_PER_SEC + 1;
            gint64 limit = (ms < hold_ms ? hold_ms : duration_ms) * 1000;
            next = MIN(limit, frame * G_USEC_PER_SEC / refresh_hz);
        }
    }
    timer = g_timeout_add(MAX(1, (next - now + 999) / 1000), on_tick, NULL);
    return G_SOURCE_REMOVE;
}

static void resize_hud(void) {
    int w, h;
    hud_dimensions(&w, &h);
    if (surface) cairo_surface_destroy(surface);
    if (buffer) XFreePixmap(display, buffer);
    XResizeWindow(display, hud, w, h);
    int depth = compositor ? 32 : DefaultDepth(display, DefaultScreen(display));
    buffer = XCreatePixmap(display, root, w, h, depth);
    surface = cairo_xlib_surface_create(display, buffer, visual, w, h);
    XSetWindowBackgroundPixmap(display, hud, buffer);
    if (transparent) {
        XShapeCombineMask(display, hud, ShapeBounding, 0, 0, None, ShapeSet);
    } else {
        Pixmap mask = XCreatePixmap(display, root, w, h, 1);
        cairo_surface_t *bitmap = cairo_xlib_surface_create_for_bitmap(display, mask, DefaultScreenOfDisplay(display), w, h);
        cairo_t *cr = cairo_create(bitmap);
        cairo_set_operator(cr, CAIRO_OPERATOR_CLEAR);
        cairo_paint(cr);
        cairo_set_operator(cr, CAIRO_OPERATOR_OVER);
        cairo_set_source_rgba(cr, 1, 1, 1, 1);
        cairo_scale(cr, scale, scale);
        double k = size_scale(prefs);
        outline(cr, hud_style, w / (2.0 * scale), label_height * k / 2.0,
                capsule_width(prefs->content) * k, capsule_height * k, 0);
        cairo_fill(cr);
        cairo_destroy(cr);
        cairo_surface_destroy(bitmap);
        XShapeCombineMask(display, hud, ShapeBounding, 0, 0, mask, ShapeSet);
        XFreePixmap(display, mask);
    }
    XShapeCombineRectangles(display, hud, ShapeInput, 0, 0, NULL, 0, ShapeSet, Unsorted);
}

void feedback_preview(void) {
    if (!hud) return;
    if (monitors) XRRFreeMonitors(monitors);
    monitors = NULL;
    monitor_count = 0;
    int major, minor;
    if (XRRQueryVersion(display, &major, &minor) && (major > 1 || (major == 1 && minor >= 5)))
        monitors = XRRGetMonitors(display, root, True, &monitor_count);
    int next_scale = CLAMP(prefs->scale, 1, 4);
    gboolean alpha = compositor && XGetSelectionOwner(display, compositor) != None;
    int next_width = canvas_width(prefs->content);
    int next_size = CLAMP(prefs->size, 75, 200);
    if (scale != next_scale || hud_width != next_width || hud_percent != next_size || transparent != alpha ||
        (!alpha && hud_style != prefs->style)) {
        hud_style = prefs->style;
        scale = next_scale;
        hud_width = next_width;
        hud_percent = next_size;
        transparent = alpha;
        resize_hud();
    }
    if (!place()) return;
    if (timer) {
        g_source_remove(timer);
        timer = 0;
    }
    if (!static_frame()) refresh_hz = pointer_refresh_hz();
    started = g_get_monotonic_time();
    on_tick(NULL);
    XMapRaised(display, hud);
    XFlush(display);
}

static gboolean on_events(gint fd, GIOCondition cond, gpointer unused) {
    (void)fd; (void)unused;
    if (cond & (G_IO_HUP | G_IO_ERR)) {
        watch = 0;
        return G_SOURCE_REMOVE;
    }
    gboolean changed = FALSE;
    while (XPending(display)) {
        XEvent event;
        XNextEvent(display, &event);
        if (event.type == change_event && ((XFixesSelectionNotifyEvent *)&event)->owner != None)
            changed = TRUE;
    }
    if (changed && prefs->enabled) feedback_preview();
    return G_SOURCE_CONTINUE;
}

gboolean feedback_start(Feedback *config) {
    prefs = config;
    display = XOpenDisplay(NULL);
    if (!display) return FALSE;
    int base, error, shape;
    if (!XFixesQueryExtension(display, &base, &error) || !XShapeQueryExtension(display, &shape, &error))
        return FALSE;
    change_event = base + XFixesSelectionNotify;
    root = DefaultRootWindow(display);
    int screen = DefaultScreen(display);
    visual = DefaultVisual(display, screen);
    XSetWindowAttributes attr = {.override_redirect = True};
    unsigned long mask = CWOverrideRedirect;
    XVisualInfo rgba;
    if (XMatchVisualInfo(display, screen, 32, TrueColor, &rgba)) {
        visual = rgba.visual;
        attr.colormap = XCreateColormap(display, root, visual, AllocNone);
        mask |= CWColormap | CWBorderPixel;
        g_autofree char *name = g_strdup_printf("_NET_WM_CM_S%d", screen);
        compositor = XInternAtom(display, name, False);
    }
    hud = XCreateWindow(display, root, 0, 0, canvas_width(prefs->content), label_height, 0, compositor ? 32 : CopyFromParent,
                        InputOutput, visual, mask, &attr);
    XFixesSelectSelectionInput(display, root, XInternAtom(display, "CLIPBOARD", False),
                               XFixesSetSelectionOwnerNotifyMask);
    XFlush(display);
    watch = g_unix_fd_add(ConnectionNumber(display), G_IO_IN | G_IO_ERR | G_IO_HUP, on_events, NULL);
    return TRUE;
}

void feedback_stop(void) {
    hud = None;
    if (watch) g_source_remove(watch);
    if (timer) g_source_remove(timer);
    if (surface) cairo_surface_destroy(surface);
    if (monitors) XRRFreeMonitors(monitors);
    if (display) XCloseDisplay(display);
}
