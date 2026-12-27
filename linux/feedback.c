#include "feedback.h"
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/extensions/Xfixes.h>
#include <X11/extensions/Xrandr.h>
#include <X11/extensions/shape.h>
#include <cairo-xlib.h>
#include <glib-unix.h>
#include <math.h>

enum { diameter = 14, arrival_ms = 140, duration_ms = 520, fade_ms = 110 };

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

static void color(cairo_t *cr, RGB c) {
    cairo_set_source_rgb(cr, c.r, c.g, c.b);
}

static void draw_disk(double progress, double fade) {
    cairo_t *cr = cairo_create(surface);
    cairo_scale(cr, scale, scale);
    if (transparent) {
        cairo_set_operator(cr, CAIRO_OPERATOR_CLEAR);
        cairo_paint(cr);
        cairo_set_operator(cr, CAIRO_OPERATOR_OVER);
        cairo_push_group(cr);
    } else {
        color(cr, prefs->rim);
        cairo_paint(cr);
    }
    double ease = 1 - pow(1 - progress, 3);
    double zoom = .92 + .08 * ease;
    cairo_translate(cr, diameter / 2., diameter / 2.);
    cairo_scale(cr, zoom, zoom);
    cairo_translate(cr, -diameter / 2., -diameter / 2.);
    color(cr, prefs->rim);
    cairo_arc(cr, 7, 7, 7, 0, 2 * G_PI);
    cairo_fill(cr);
    color(cr, prefs->surface);
    cairo_arc(cr, 7, 7, 6, 0, 2 * G_PI);
    cairo_fill(cr);

    if (progress > 0) {
        color(cr, prefs->ink);
        cairo_set_line_width(cr, 1.65);
        cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
        cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
        // Both legs run at 45 degrees, with 6.5 points of horizontal travel.
        double dash[] = {6.5 * G_SQRT2 * ease, 12};
        cairo_set_dash(cr, dash, 2, 0);
        cairo_move_to(cr, 3.75, 7);
        cairo_line_to(cr, 6, 9.25);
        cairo_line_to(cr, 10.25, 5);
        cairo_stroke(cr);
    }
    if (transparent) {
        cairo_pop_group_to_source(cr);
        cairo_paint_with_alpha(cr, 1 - fade);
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
    int size = diameter * scale;
    int px = x + 12 * scale, py = y + 16 * scale;
    if (px + size > left + width) px = x - size - 12 * scale;
    if (py + size > top + height) py = y - size - 16 * scale;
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
    double progress = prefs->animate && arriving ? MIN(1., ms / arrival_ms) : 1;
    double fade = prefs->animate ? MAX(0., (ms - (duration_ms - fade_ms)) / fade_ms) : 0;
    draw_disk(progress, fade);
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
        // Without a compositor X11 needs an explicit circular window shape.
        Pixmap mask = XCreatePixmap(display, root, size, size, 1);
        GC gc = XCreateGC(display, mask, 0, NULL);
        XSetForeground(display, gc, 0);
        XFillRectangle(display, mask, gc, 0, 0, size, size);
        XSetForeground(display, gc, 1);
        XFillArc(display, mask, gc, 0, 0, size, size, 0, 360 * 64);
        XShapeCombineMask(display, hud, ShapeBounding, 0, 0, mask, ShapeSet);
        XFreeGC(display, gc);
        XFreePixmap(display, mask);
    }
    XShapeCombineRectangles(display, hud, ShapeInput, 0, 0, NULL, 0, ShapeSet, Unsorted);
}

void feedback_preview(void) {
    if (!hud) return;
    // Cache the monitor layout for this burst. Only the pointer is queried per frame.
    if (monitors) XRRFreeMonitors(monitors);
    monitors = NULL;
    monitor_count = 0;
    int major, minor;
    if (XRRQueryVersion(display, &major, &minor) && (major > 1 || (major == 1 && minor >= 5)))
        monitors = XRRGetMonitors(display, root, True, &monitor_count);
    int next_scale = CLAMP(prefs->scale, 1, 4);
    int size = diameter * next_scale;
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
    hud = XCreateWindow(display, root, 0, 0, diameter, diameter, 0, compositor ? 32 : CopyFromParent,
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
