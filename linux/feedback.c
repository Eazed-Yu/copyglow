#include "feedback.h"
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/extensions/Xfixes.h>
#include <X11/extensions/Xrandr.h>
#include <X11/extensions/shape.h>
#include <cairo-xlib.h>
#include <glib-unix.h>
#include <math.h>

enum { canvas = 32, duration_ms = 700, exit_start_ms = 540, exit_ms = 160 };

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

// Analytical second-order damped harmonic oscillator (mass = 1):
// x'' + damping * x' + stiffness * (x - target) = 0, x(0) = from, x'(0) = v0
static double spring_eval(double t, double from, double target, double v0,
                          double stiffness, double damping) {
    if (t <= 0.0) return from;
    double x0 = from - target;
    double w0 = sqrt(stiffness);
    double zeta = damping / (2.0 * w0);
    if (zeta < 1.0) {
        double wd = w0 * sqrt(1.0 - zeta * zeta);
        double decay = exp(-zeta * w0 * t);
        double b = (v0 + zeta * w0 * x0) / wd;
        return target + decay * (x0 * cos(wd * t) + b * sin(wd * t));
    }
    double decay = exp(-w0 * t);
    return target + decay * (x0 + (v0 + w0 * x0) * t);
}

static double ease_out_quart(double t) {
    t = clamp01(t);
    double inv = 1.0 - t;
    return 1.0 - inv * inv * inv * inv;
}

static void stroke_check_path(cairo_t *cr) {
    cairo_move_to(cr, -5.2, 0.4);
    cairo_line_to(cr, -1.5, 4.1);
    cairo_line_to(cr,  5.6, -3.5);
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
        cairo_set_source_rgb(cr, prefs->ink.r, prefs->ink.g, prefs->ink.b);
        cairo_paint(cr);
    }

    double cx = canvas / 2.0;
    double cy = canvas / 2.0;
    double sx = 1.0, sy = 1.0, angle = 0.0, dy = 0.0;
    double stroke_p = 1.0, alpha = 1.0;

    if (prefs->animate) {
        double t = ms / 1000.0;
        double base_scale, stretch;
        if (arriving) {
            base_scale = spring_eval(t, 0.22, 1.0, 16.5, 460.0, 15.2);
            stretch    = spring_eval(t, 0.0,  0.0,  6.8, 390.0, 13.0);
            angle      = spring_eval(t, -0.36, 0.0, 8.5, 350.0, 13.5);
            dy         = spring_eval(t, 7.0,   0.0, -38.0, 380.0, 16.5);
            stroke_p   = ease_out_quart(ms / 115.0);
            alpha      = clamp01(ms / 45.0);
        } else {
            // Re-copy micro-bounce impulse
            base_scale = spring_eval(t, 0.84, 1.0, 11.0, 440.0, 15.0);
            stretch    = spring_eval(t, 0.0,  0.0,  4.8, 380.0, 13.5);
            angle      = spring_eval(t, -0.14, 0.0, 4.5, 340.0, 14.0);
            dy         = spring_eval(t, 1.8,   0.0, -16.0, 360.0, 16.0);
        }

        double s_clamp = CLAMP(stretch, -0.35, 0.45);
        sx = MAX(0.05, base_scale / (1.0 + s_clamp * 0.85));
        sy = MAX(0.05, base_scale * (1.0 + s_clamp));

        // Juicy anticipation swell -> snappy dissolve exit
        if (ms > exit_start_ms) {
            double u = clamp01((ms - exit_start_ms) / (double)exit_ms);
            double exit_scale;
            if (u < 0.32) {
                double p = u / 0.32;
                exit_scale = 1.0 + 0.085 * sin(p * G_PI * 0.5);
            } else {
                double p = (u - 0.32) / 0.68;
                exit_scale = 1.085 - 0.58 * (p * p * p);
            }
            sx *= exit_scale;
            sy *= exit_scale;
            dy -= 4.5 * (u * u);
            alpha *= 1.0 - pow(u, 1.55);
        }
    }

    cairo_save(cr);
    cairo_translate(cr, cx, cy + dy);
    cairo_rotate(cr, angle);
    cairo_scale(cr, sx, sy);

    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);

    // Total path length: sqrt(3.7^2 + 3.7^2) + sqrt(7.1^2 + 7.6^2) ≈ 5.23 + 10.40 = 15.63
    double total_len = 15.65;
    double dash[] = {total_len * clamp01(stroke_p), total_len + 8.0};
    cairo_set_dash(cr, dash, 2, 0);

    if (transparent) {
        // Soft diffused aura (no border / no closed container, ensures crisp legibility everywhere)
        for (int i = 3; i >= 1; --i) {
            cairo_set_line_width(cr, 2.8 + i * 1.9);
            cairo_set_source_rgba(cr, prefs->glow.r, prefs->glow.g, prefs->glow.b,
                                  prefs->dark ? 0.11 : 0.22);
            stroke_check_path(cr);
            cairo_stroke(cr);
        }
    }

    // Open luminous checkmark stroke (aqua-mint -> aero-sky gradient)
    cairo_pattern_t *grad = cairo_pattern_create_linear(-5.2, 4.1, 5.6, -3.5);
    cairo_pattern_add_color_stop_rgb(grad, 0.0, prefs->ink.r, prefs->ink.g, prefs->ink.b);
    cairo_pattern_add_color_stop_rgb(grad, 1.0, prefs->ink_end.r, prefs->ink_end.g, prefs->ink_end.b);
    cairo_set_source(cr, grad);
    cairo_set_line_width(cr, 2.55);
    stroke_check_path(cr);
    cairo_stroke(cr);
    cairo_pattern_destroy(grad);

    // Subtle specular porcelain-white ridge for airy glass feel
    if (transparent) {
        cairo_set_source_rgba(cr, 1.0, 1.0, 1.0, prefs->dark ? 0.48 : 0.36);
        cairo_set_line_width(cr, 0.85);
        cairo_translate(cr, -0.15, -0.35);
        stroke_check_path(cr);
        cairo_stroke(cr);
    }

    cairo_set_dash(cr, NULL, 0, 0);
    cairo_restore(cr);

    if (transparent) {
        cairo_pop_group_to_source(cr);
        cairo_paint_with_alpha(cr, clamp01(alpha));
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
    int px = x + 4 * scale, py = y + 8 * scale;
    if (px + size > left + width) px = x - size - 4 * scale;
    if (py + size > top + height) py = y - size - 8 * scale;
    XMoveWindow(display, hud, CLAMP(px, left, left + width - size), CLAMP(py, top, top + height - size));
    return TRUE;
}

static gboolean paint(gpointer unused) {
    (void)unused;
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
        // Fallback open checkmark mask when no X11 compositor is running
        Pixmap mask = XCreatePixmap(display, root, size, size, 1);
        GC gc = XCreateGC(display, mask, 0, NULL);
        XSetForeground(display, gc, 0);
        XFillRectangle(display, mask, gc, 0, 0, size, size);
        XSetForeground(display, gc, 1);
        XSetLineAttributes(display, gc, 3 * scale, LineSolid, CapRound, JoinRound);
        XPoint pts[3] = {
            {(short)(11 * scale), (short)(16 * scale)},
            {(short)(15 * scale), (short)(20 * scale)},
            {(short)(22 * scale), (short)(12 * scale)}
        };
        XDrawLines(display, mask, gc, pts, 3, CoordModeOrigin);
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
    timer = g_timeout_add(8, paint, NULL);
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
