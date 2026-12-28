#include "feedback.h"
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/extensions/Xfixes.h>
#include <X11/extensions/Xrandr.h>
#include <X11/extensions/shape.h>
#include <cairo-xlib.h>
#include <pango/pangocairo.h>
#include <glib-unix.h>

enum { label_width = 86, label_height = 44, duration_ms = 780 };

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
static int change_event, scale;
static guint watch, timer;
static gint64 started;

static double clamp01(double v) {
    return v < 0.0 ? 0.0 : (v > 1.0 ? 1.0 : v);
}

static double progress(double ms, double start, double duration) {
    double t = clamp01((ms - start) / duration);
    return t * t * (3 - 2 * t);
}

static void capsule(cairo_t *cr, double x, double y, double width, double height) {
    double radius = height / 2, dx = width / 2 - radius;
    cairo_new_sub_path(cr);
    cairo_arc(cr, x + dx, y, radius, -G_PI_2, G_PI_2);
    cairo_arc(cr, x - dx, y, radius, G_PI_2, 3 * G_PI_2);
    cairo_close_path(cr);
}

static void draw_frame(double ms) {
    cairo_t *cr = cairo_create(surface);
    if (!prefs->animate || !transparent) ms = 200;
    double u = 1 - clamp01(ms / 165);
    double open = 1 - u * u * u, exit = progress(ms, 610, 170);
    double cx = 13 + 30 * (open + exit), y = 22;
    double w = 16 + 52 * (open - exit), h = 12 + 12 * (open - exit);
    cairo_set_operator(cr, CAIRO_OPERATOR_CLEAR);
    cairo_paint(cr);
    cairo_set_operator(cr, CAIRO_OPERATOR_OVER);
    cairo_scale(cr, scale, scale);
    cairo_push_group(cr);
    capsule(cr, cx, y, w, h);
    if (prefs->dark) cairo_set_source_rgb(cr, 0.32, 0.33, 0.37);
    else cairo_set_source_rgb(cr, 0.84, 0.86, 0.88);
    cairo_fill(cr);
    double border = 2.0 / scale;
    capsule(cr, cx, y, w - border, h - border);
    cairo_pattern_t *bg = cairo_pattern_create_linear(cx - w / 2, y - 5, cx + w / 2, y + 5);
    if (prefs->dark) {
        cairo_pattern_add_color_stop_rgb(bg, 0, 0.19, 0.23, 0.25);
        cairo_pattern_add_color_stop_rgb(bg, 1, 0.22, 0.22, 0.25);
    } else {
        cairo_pattern_add_color_stop_rgb(bg, 0, 0.91, 0.95, 0.95);
        cairo_pattern_add_color_stop_rgb(bg, 1, 0.95, 0.94, 0.96);
    }
    cairo_set_source(cr, bg);
    cairo_fill_preserve(cr);
    cairo_pattern_destroy(bg);
    cairo_save(cr);
    cairo_clip(cr);

    PangoLayout *layout = pango_cairo_create_layout(cr);
    PangoFontDescription *font = pango_font_description_from_string("Sans 11.5px");
    pango_layout_set_font_description(layout, font);
    pango_layout_set_text(layout, "已复制", -1);
    int tw, th;
    pango_layout_get_pixel_size(layout, &tw, &th);
    double left = (label_width - tw - 12) / 2.0;
    double ink = prefs->dark ? 0.93 : 0.30;
    double offset = -5 * (1 - progress(ms, 18, 130)) + 5 * progress(ms, 610, 125);
    const char *glyphs[] = {"已", "复", "制"};
    for (int i = 0; i < 3; ++i) {
        double enter = progress(ms, 18 + 23 * i, 86);
        double leave = progress(ms, 610 + 20 * i, 67);
        pango_layout_set_text(layout, glyphs[i], -1);
        cairo_set_source_rgba(cr, ink, ink, ink + 0.01, enter * (1 - leave));
        cairo_move_to(cr, left + i * tw / 3.0 + offset, y - th / 2.0);
        pango_cairo_show_layout(cr, layout);
    }
    pango_font_description_free(font);
    g_object_unref(layout);
    double x = left + tw + 4.5 + 9 * exit;
    double pen = 3 * progress(ms, 95, 105);
    if (prefs->dark) cairo_set_source_rgb(cr, 0.71, 0.81, 0.80);
    else cairo_set_source_rgb(cr, 0.32, 0.45, 0.47);
    cairo_set_line_width(cr, 1.3);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
    if (pen > 0) {
        cairo_move_to(cr, x, y);
        cairo_rel_line_to(cr, 2.5 * clamp01(pen), 2.5 * clamp01(pen));
        if (pen > 1) cairo_rel_line_to(cr, 2.5 * (pen - 1), -2.75 * (pen - 1));
        cairo_stroke(cr);
    }
    cairo_restore(cr);
    cairo_pop_group_to_source(cr);
    cairo_paint_with_alpha(cr, progress(ms, 0, 68) * (1 - progress(ms, 678, 102)));
    cairo_destroy(cr);
    cairo_surface_flush(surface);
}

static gboolean place(void) {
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
    int w = label_width * scale, h = label_height * scale;
    int gap = 4 * scale;
    int px = x + gap + w <= left + width ? x + gap : x - gap - w;
    int py = y - gap - h >= top ? y - gap - h : y + gap;
    px = CLAMP(px, left, left + width - w);
    py = CLAMP(py, top, top + height - h);
    XMoveWindow(display, hud, px, py);
    return TRUE;
}

static gboolean paint(gpointer unused) {
    (void)unused;
    // Xlib can consume clipboard notifications while querying the pointer.
    XEvent event;
    gboolean changed = FALSE;
    while (XCheckTypedEvent(display, change_event, &event))
        if (((XFixesSelectionNotifyEvent *)&event)->owner != None) changed = TRUE;
    if (changed && prefs->enabled && timer) {
        feedback_preview();
        return G_SOURCE_CONTINUE;
    }
    double ms = (g_get_monotonic_time() - started) / 1000.0;
    if (ms >= duration_ms) {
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

static void resize_hud(void) {
    int w = label_width * scale, h = label_height * scale;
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
        capsule(cr, 43, 22, 68, 24);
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
    if (scale != next_scale || transparent != alpha) {
        scale = next_scale;
        transparent = alpha;
        resize_hud();
    }
    if (!place()) return;
    started = g_get_monotonic_time();
    if (timer) return;
    if (!paint(NULL)) return;
    timer = g_timeout_add(16, paint, NULL);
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
    hud = XCreateWindow(display, root, 0, 0, label_width, label_height, 0, compositor ? 32 : CopyFromParent,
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
