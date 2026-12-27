#include "feedback.h"
#include <X11/Xlib.h>
#include <X11/Xatom.h>
#include <X11/extensions/Xfixes.h>
#include <X11/extensions/Xrandr.h>
#include <X11/extensions/shape.h>
#include <cairo-xlib.h>
#include <glib-unix.h>
#include <math.h>

static Display *display;
static Window root, hud;
static Feedback *prefs;
static cairo_surface_t *surface;
static int change_event, scale;
static guint watch, timer;
static gint64 started;
static Atom opacity;

static void color(cairo_t *cr, RGB c) {
    cairo_set_source_rgb(cr, c.r, c.g, c.b);
}

static gboolean paint(gpointer unused) {
    (void)unused;
    double ms = (g_get_monotonic_time() - started) / 1000.0;
    if (ms >= 650) {
        XUnmapWindow(display, hud);
        XFlush(display);
        timer = 0;
        return G_SOURCE_REMOVE;
    }
    double progress = prefs->animate ? MIN(1.0, ms / 155) : 1;
    double alpha = prefs->animate ? MIN(1.0, (650 - ms) / 135) : 1;
    unsigned long value = (unsigned long)(alpha * 0xffffffffUL);
    XChangeProperty(display, hud, opacity, XA_CARDINAL, 32, PropModeReplace,
                    (unsigned char *)&value, 1);
    cairo_t *cr = cairo_create(surface);
    cairo_scale(cr, scale, scale);
    color(cr, prefs->surface);
    cairo_paint(cr);
    color(cr, prefs->ink);
    cairo_set_line_width(cr, 2);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
    double length = MAX(.01, 15 * (1 - pow(1 - progress, 2)));
    double dash[] = {length, 20};
    cairo_set_dash(cr, dash, 2, 0);
    cairo_move_to(cr, 6.5, 11);
    cairo_line_to(cr, 9.5, 14);
    cairo_line_to(cr, 15.5, 7.8);
    cairo_stroke(cr);
    cairo_destroy(cr);
    cairo_surface_flush(surface);
    XFlush(display);
    return G_SOURCE_CONTINUE;
}

static void resize_hud(int size) {
    if (surface) cairo_surface_destroy(surface);
    XResizeWindow(display, hud, size, size);
    Pixmap mask = XCreatePixmap(display, root, size, size, 1);
    GC gc = XCreateGC(display, mask, 0, NULL);
    XSetForeground(display, gc, 0);
    XFillRectangle(display, mask, gc, 0, 0, size, size);
    XSetForeground(display, gc, 1);
    int radius = 7 * scale;
    XFillRectangle(display, mask, gc, radius, 0, size - 2 * radius, size);
    XFillRectangle(display, mask, gc, 0, radius, size, size - 2 * radius);
    for (int x = 0; x <= size - radius * 2; x += size - radius * 2)
        for (int y = 0; y <= size - radius * 2; y += size - radius * 2)
            XFillArc(display, mask, gc, x, y, radius * 2, radius * 2, 0, 360 * 64);
    XShapeCombineMask(display, hud, ShapeBounding, 0, 0, mask, ShapeSet);
    XFreeGC(display, gc);
    XFreePixmap(display, mask);
    XShapeCombineRectangles(display, hud, ShapeInput, 0, 0, NULL, 0, ShapeSet, Unsorted);
    surface = cairo_xlib_surface_create(display, hud, DefaultVisual(display, DefaultScreen(display)), size, size);
}

void feedback_preview(void) {
    if (!hud) return;
    Window r, child;
    int x, y, dx, dy;
    unsigned int buttons;
    if (!XQueryPointer(display, root, &r, &child, &x, &y, &dx, &dy, &buttons)) return;
    int left = 0, top = 0, width = DisplayWidth(display, DefaultScreen(display));
    int height = DisplayHeight(display, DefaultScreen(display));
    int count = 0, major, minor;
    if (XRRQueryVersion(display, &major, &minor) && (major > 1 || (major == 1 && minor >= 5))) {
        XRRMonitorInfo *monitors = XRRGetMonitors(display, root, True, &count);
        for (int i = 0; i < count; ++i) {
            XRRMonitorInfo m = monitors[i];
            if (x >= m.x && x < m.x + m.width && y >= m.y && y < m.y + m.height) {
                left = m.x; top = m.y; width = m.width; height = m.height;
                break;
            }
        }
        if (monitors) XRRFreeMonitors(monitors);
    }
    int next_scale = CLAMP(prefs->scale, 1, 4);
    int size = 22 * next_scale;
    if (scale != next_scale) {
        scale = next_scale;
        resize_hud(size);
    }
    int py = y + 16 * scale;
    if (py + size > top + height) py = y - size - 12 * scale;
    XMoveWindow(display, hud, CLAMP(x - size / 2, left, left + width - size), MAX(top, py));
    if (timer) g_source_remove(timer);
    started = g_get_monotonic_time();
    XMapRaised(display, hud);
    paint(NULL);
    timer = g_timeout_add(16, paint, NULL);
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
    XSetWindowAttributes attr = {.override_redirect = True};
    hud = XCreateWindow(display, root, 0, 0, 22, 22, 0, CopyFromParent, InputOutput,
                        CopyFromParent, CWOverrideRedirect, &attr);
    opacity = XInternAtom(display, "_NET_WM_WINDOW_OPACITY", False);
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
    if (display) XCloseDisplay(display);
}
