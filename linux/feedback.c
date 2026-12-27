#include "feedback.h"
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/extensions/Xfixes.h>
#include <X11/extensions/Xrandr.h>
#include <X11/extensions/shape.h>
#include <cairo-xlib.h>
#include <glib-unix.h>
#include <math.h>

enum { canvas = 28, duration_ms = 580, fade_ms = 130 };

static Display *display;
static Visual *visual;
static Atom compositor;
static Pixmap buffer;
static gboolean transparent, arriving;
static XRRMonitorInfo *monitors;
static int monitor_count;
static Window root, hud;
static Feedback *prefs;
static cairo_surface_t *surface;
static int change_event, scale;
static guint watch, timer;
static gint64 started;

static double clamp01(double v) {
    return v < 0.0 ? 0.0 : (v > 1.0 ? 1.0 : v);
}

static double ease_out_cubic(double t) {
    t = clamp01(t);
    double inv = 1.0 - t;
    return 1.0 - inv * inv * inv;
}

static double ease_in_cubic(double t) {
    t = clamp01(t);
    return t * t * t;
}

static double ease_out_expo(double t) {
    t = clamp01(t);
    return t >= 1.0 ? 1.0 : 1.0 - pow(2.0, -10.0 * t);
}

static double ease_spring(double t) {
    t = clamp01(t);
    if (t >= 1.0) return 1.0;
    return 1.0 - exp(-7.2 * t) * cos(11.2 * t);
}

static void set_rgb(cairo_t *cr, RGB c, double a) {
    cairo_set_source_rgba(cr, c.r, c.g, c.b, a);
}

static void rounded_rect(cairo_t *cr, double x, double y, double w, double h, double r) {
    cairo_new_sub_path(cr);
    cairo_arc(cr, x + w - r, y + r, r, -G_PI_2, 0);
    cairo_arc(cr, x + w - r, y + h - r, r, 0, G_PI_2);
    cairo_arc(cr, x + r, y + h - r, r, G_PI_2, G_PI);
    cairo_arc(cr, x + r, y + r, r, G_PI, 3 * G_PI_2);
    cairo_close_path(cr);
}

static void draw_checkmark(cairo_t *cr, double cx, double cy, double s, double progress, double alpha) {
    if (progress <= 0.0 || alpha <= 0.0) return;
    set_rgb(cr, prefs->ink, alpha);
    cairo_set_line_width(cr, 1.7 * s);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
    // Two 45-degree legs: (-3.2, 0.1) -> (-1.0, 2.3) -> (3.3, -2.0)
    double total = 6.5 * G_SQRT2 * s;
    double dash[] = {total * clamp01(progress), total + 4.0};
    cairo_set_dash(cr, dash, 2, 0);
    cairo_move_to(cr, cx - 3.2 * s, cy + 0.1 * s);
    cairo_line_to(cr, cx - 1.0 * s, cy + 2.3 * s);
    cairo_line_to(cr, cx + 3.3 * s, cy - 2.0 * s);
    cairo_stroke(cr);
    cairo_set_dash(cr, NULL, 0, 0);
}

static void draw_circle_badge(cairo_t *cr, double cx, double cy, double r, double stroke_p) {
    set_rgb(cr, prefs->rim, 1.0);
    cairo_arc(cr, cx, cy, r, 0, 2 * G_PI);
    cairo_fill(cr);
    set_rgb(cr, prefs->surface, 1.0);
    cairo_arc(cr, cx, cy, r - 0.95, 0, 2 * G_PI);
    cairo_fill(cr);
    draw_checkmark(cr, cx, cy, r / 7.2, stroke_p, 1.0);
}

static void draw_frame(double ms) {
    cairo_t *cr = cairo_create(surface);
    cairo_set_antialias(cr, CAIRO_ANTIALIAS_BEST);
    cairo_scale(cr, scale, scale);

    if (transparent) {
        cairo_set_operator(cr, CAIRO_OPERATOR_CLEAR);
        cairo_paint(cr);
        cairo_set_operator(cr, CAIRO_OPERATOR_OVER);
        cairo_push_group(cr);
    } else {
        set_rgb(cr, prefs->rim, 1.0);
        cairo_paint(cr);
    }

    double cx = canvas / 2.0;
    double cy = canvas / 2.0;
    gboolean anim = prefs->animate;
    double fade = anim ? clamp01((ms - (duration_ms - fade_ms)) / fade_ms) : 0.0;
    double group_alpha = 1.0 - fade;
    AnimationStyle style = prefs->animation;
    if (style < ANIM_SPRING || style >= ANIM_COUNT) style = ANIM_SPRING;

    if (!anim) {
        if (style == ANIM_DUPE) {
            rounded_rect(cr, cx - 7.5, cy - 7.5, 11.0, 11.0, 3.0);
            set_rgb(cr, prefs->rim, 0.7);
            cairo_fill(cr);
            rounded_rect(cr, cx - 3.5, cy - 3.5, 11.0, 11.0, 3.0);
            set_rgb(cr, prefs->rim, 1.0);
            cairo_fill(cr);
            rounded_rect(cr, cx - 2.6, cy - 2.6, 9.2, 9.2, 2.3);
            set_rgb(cr, prefs->surface, 1.0);
            cairo_fill(cr);
            draw_checkmark(cr, cx + 2.0, cy + 2.0, 0.85, 1.0, 1.0);
        } else {
            draw_circle_badge(cr, cx, cy, 7.2, 1.0);
        }
    } else if (style == ANIM_SPRING) {
        double t_in = arriving ? clamp01(ms / 220.0) : 1.0;
        double t_chk = arriving ? ease_out_cubic((ms - 25.0) / 165.0) : 1.0;
        double zoom = (0.72 + 0.28 * ease_spring(t_in)) * (1.0 - 0.10 * ease_in_cubic(fade));
        double dy = -3.0 * ease_in_cubic(fade);
        cairo_save(cr);
        cairo_translate(cr, cx, cy + dy);
        cairo_scale(cr, zoom, zoom);
        draw_circle_badge(cr, 0, 0, 7.2, t_chk);
        cairo_restore(cr);
    } else if (style == ANIM_PULSE) {
        double t_ring = clamp01(ms / 360.0);
        double ring_r = 6.5 + 6.5 * ease_out_expo(t_ring);
        double ring_alpha = 0.65 * (1.0 - ease_out_cubic(t_ring));
        if (ring_alpha > 0.01 && transparent) {
            set_rgb(cr, prefs->accent, ring_alpha);
            cairo_set_line_width(cr, 1.5 - 0.9 * t_ring);
            cairo_arc(cr, cx, cy, ring_r, 0, 2 * G_PI);
            cairo_stroke(cr);
        }
        double t_in = arriving ? ease_out_expo(ms / 160.0) : 1.0;
        double t_chk = arriving ? ease_out_cubic((ms - 20.0) / 145.0) : 1.0;
        double zoom = 0.86 + 0.14 * t_in;
        cairo_save(cr);
        cairo_translate(cr, cx, cy);
        cairo_scale(cr, zoom, zoom);
        draw_circle_badge(cr, 0, 0, 7.2, t_chk);
        cairo_restore(cr);
    } else if (style == ANIM_LIFT) {
        double t_in = arriving ? ease_out_expo(ms / 220.0) : 1.0;
        double t_chk = arriving ? ease_out_cubic((ms - 25.0) / 175.0) : 1.0;
        double dy = arriving ? 6.5 * (1.0 - t_in) : 0.0;
        dy -= 4.5 * ease_in_cubic(fade);
        double in_alpha = arriving ? clamp01(ms / 100.0) : 1.0;
        group_alpha *= in_alpha;
        cairo_save(cr);
        cairo_translate(cr, cx, cy + dy);
        draw_circle_badge(cr, 0, 0, 7.2, t_chk);
        cairo_restore(cr);
    } else { // ANIM_DUPE
        double t_in = arriving ? ease_spring(ms / 240.0) : 1.0;
        double t_chk = arriving ? ease_out_cubic((ms - 40.0) / 165.0) : 1.0;
        double sep = t_in * (1.0 - 0.25 * ease_in_cubic(fade));
        double back_off = -2.4 * sep;
        double front_off = 2.2 * sep;
        double plate = 11.4;
        double half = plate / 2.0;

        // Rear ghost plate
        rounded_rect(cr, cx + back_off - half, cy + back_off - half, plate, plate, 3.1);
        set_rgb(cr, prefs->rim, 0.55);
        cairo_fill(cr);
        rounded_rect(cr, cx + back_off - half + 0.85, cy + back_off - half + 0.85,
                     plate - 1.7, plate - 1.7, 2.3);
        set_rgb(cr, prefs->surface, 0.65);
        cairo_fill(cr);

        // Front elevated ceramic plate
        rounded_rect(cr, cx + front_off - half, cy + front_off - half, plate, plate, 3.1);
        set_rgb(cr, prefs->rim, 1.0);
        cairo_fill(cr);
        rounded_rect(cr, cx + front_off - half + 0.9, cy + front_off - half + 0.9,
                     plate - 1.8, plate - 1.8, 2.3);
        set_rgb(cr, prefs->surface, 1.0);
        cairo_fill(cr);
        draw_checkmark(cr, cx + front_off, cy + front_off, 0.84, t_chk, 1.0);
    }

    if (transparent) {
        cairo_pop_group_to_source(cr);
        cairo_paint_with_alpha(cr, clamp01(group_alpha));
    }
    cairo_destroy(cr);
    cairo_surface_flush(surface);
}

static gboolean follow_cursor(void) {
    Window r, child;
    int x, y, dx, dy;
    unsigned int buttons;
    if (!XQueryPointer(display, root, &r, &child, &x, &y, &dx, &dy, &buttons)) return FALSE;
    int left = 0, top = 0, width = DisplayWidth(display, DefaultScreen(display));
    int height = DisplayHeight(display, DefaultScreen(display));
    for (int i = 0; i < monitor_count; ++i) {
        XRRMonitorInfo m = monitors[i];
        if (x >= m.x && x < m.x + m.width && y >= m.y && y < m.y + m.height) {
            left = m.x; top = m.y; width = m.width; height = m.height;
            break;
        }
    }
    int size = canvas * scale;
    int px = x + 6 * scale, py = y + 10 * scale;
    if (px + size > left + width) px = x - size - 6 * scale;
    if (py + size > top + height) py = y - size - 10 * scale;
    XMoveWindow(display, hud, CLAMP(px, left, left + width - size), CLAMP(py, top, top + height - size));
    return TRUE;
}

static gboolean paint(gpointer unused) {
    (void)unused;
    // XQueryPointer may pull selection notifications into Xlib's private queue,
    // leaving no readable bytes for the GLib fd watch during a burst of copies.
    gboolean located = follow_cursor();
    XEvent event;
    while (XCheckTypedEvent(display, change_event, &event)) {
        if (prefs->enabled && ((XFixesSelectionNotifyEvent *)&event)->owner != None) {
            started = g_get_monotonic_time();
            arriving = FALSE;
        }
    }
    double ms = (g_get_monotonic_time() - started) / 1000.0;
    if (ms >= duration_ms || !located) {
        XUnmapWindow(display, hud);
        XFlush(display);
        timer = 0;
        return G_SOURCE_REMOVE;
    }
    draw_frame(ms);
    XClearWindow(display, hud);
    XFlush(display);
    return G_SOURCE_CONTINUE;
}

static void resize_hud(int size) {
    if (surface) cairo_surface_destroy(surface);
    if (buffer) XFreePixmap(display, buffer);
    XResizeWindow(display, hud, size, size);
    int depth = compositor ? 32 : DefaultDepth(display, DefaultScreen(display));
    buffer = XCreatePixmap(display, root, size, size, depth);
    surface = cairo_xlib_surface_create(display, buffer, visual, size, size);
    XSetWindowBackgroundPixmap(display, hud, buffer);
    if (transparent) {
        XShapeCombineMask(display, hud, ShapeBounding, 0, 0, None, ShapeSet);
    } else {
        // Without a compositor X11 needs an explicit circular window shape for the core badge.
        Pixmap mask = XCreatePixmap(display, root, size, size, 1);
        GC gc = XCreateGC(display, mask, 0, NULL);
        XSetForeground(display, gc, 0);
        XFillRectangle(display, mask, gc, 0, 0, size, size);
        XSetForeground(display, gc, 1);
        int pad = 7 * scale;
        XFillArc(display, mask, gc, pad, pad, size - 2 * pad, size - 2 * pad, 0, 360 * 64);
        XShapeCombineMask(display, hud, ShapeBounding, 0, 0, mask, ShapeSet);
        XFreeGC(display, gc);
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
    int size = canvas * next_scale;
    gboolean alpha = compositor && XGetSelectionOwner(display, compositor) != None;
    if (scale != next_scale || transparent != alpha) {
        scale = next_scale;
        transparent = alpha;
        resize_hud(size);
    }
    arriving = !timer;
    if (timer) g_source_remove(timer);
    started = g_get_monotonic_time();
    if (!paint(NULL)) return;
    timer = g_timeout_add(10, paint, NULL);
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
    hud = XCreateWindow(display, root, 0, 0, canvas, canvas, 0, compositor ? 32 : CopyFromParent,
                        InputOutput, visual, mask, &attr);
    XFixesSelectSelectionInput(display, root, XInternAtom(display, "CLIPBOARD", False),
                               XFixesSetSelectionOwnerNotifyMask);
    XFlush(display);
    watch = g_unix_fd_add(ConnectionNumber(display), G_IO_IN | G_IO_ERR | G_IO_HUP, on_events, NULL);
    return TRUE;
}

void feedback_stop(void) {
    if (watch) g_source_remove(watch);
    if (timer) g_source_remove(timer);
    if (surface) cairo_surface_destroy(surface);
    if (monitors) XRRFreeMonitors(monitors);
    if (display) XCloseDisplay(display);
}
