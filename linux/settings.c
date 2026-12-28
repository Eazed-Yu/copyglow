#include "feedback.h"
#include <math.h>
#include <errno.h>
#include <glib/gstdio.h>
#include <gtk/gtk.h>
#include <gdk/gdkx.h>
#include <libayatana-appindicator/app-indicator.h>

static GtkWidget *window, *toggle, *autostart_toggle, *tray_toggle;
static GtkWidget *status_label, *status_dot, *status_pill_text;
static GtkWidget *theme_buttons[3], *position_buttons[4], *style_buttons[5], *content_buttons[3], *sample;
static GtkWidget *size_scale, *opacity_scale, *size_value, *opacity_value;
static GtkCssProvider *styles;
static AppIndicator *tray;
static GSettings *desktop;
static gboolean available, loading, start_hidden;
static int theme_mode;
static Feedback prefs;
static char *path, *autostart_path;

static gboolean is_dark_theme(void) {
    if (theme_mode == 1) return FALSE;
    if (theme_mode == 2) return TRUE;
    GtkSettings *settings = gtk_settings_get_default();
    g_autofree char *name = NULL;
    gboolean prefer_dark = FALSE;
    g_object_get(settings, "gtk-theme-name", &name,
                 "gtk-application-prefer-dark-theme", &prefer_dark, NULL);
    g_autofree char *scheme = desktop ? g_settings_get_string(desktop, "color-scheme") : NULL;
    if (g_strcmp0(scheme, "prefer-dark") == 0) return TRUE;
    if (g_strcmp0(scheme, "prefer-light") == 0) return FALSE;
    g_autofree char *lower = name ? g_ascii_strdown(name, -1) : g_strdup("");
    return prefer_dark || g_strrstr(lower, "dark") != NULL;
}

static void highlight(GtkWidget **buttons, int count, int selected) {
    for (int i = 0; i < count; ++i) {
        GtkStyleContext *ctx = gtk_widget_get_style_context(buttons[i]);
        if (i == selected) gtk_style_context_add_class(ctx, "active");
        else gtk_style_context_remove_class(ctx, "active");
    }
}

static void set_percent_label(GtkWidget *label, int value) {
    char text[16];
    g_snprintf(text, sizeof text, "%d%%", value);
    gtk_label_set_text(GTK_LABEL(label), text);
}

static void sync_classes(void) {
    highlight(theme_buttons, G_N_ELEMENTS(theme_buttons), theme_mode);
    highlight(position_buttons, G_N_ELEMENTS(position_buttons), prefs.position);
    highlight(style_buttons, G_N_ELEMENTS(style_buttons), prefs.style);
    highlight(content_buttons, G_N_ELEMENTS(content_buttons), prefs.content);
    gboolean prev = loading;
    loading = TRUE;
    if (size_scale) {
        gtk_range_set_value(GTK_RANGE(size_scale), prefs.size);
        gtk_range_set_value(GTK_RANGE(opacity_scale), prefs.opacity);
        set_percent_label(size_value, prefs.size);
        set_percent_label(opacity_value, prefs.opacity);
    }
    loading = prev;
    gtk_widget_queue_draw(sample);
    GtkStyleContext *dot_ctx = gtk_widget_get_style_context(status_dot);
    if (available && prefs.enabled) gtk_style_context_add_class(dot_ctx, "live");
    else gtk_style_context_remove_class(dot_ctx, "live");
}

static void appearance(void) {
    GtkSettings *settings = gtk_settings_get_default();
    g_object_get(settings, "gtk-enable-animations", &prefs.animate, NULL);
    gboolean dark = is_dark_theme();
    prefs.scale = gtk_widget_get_scale_factor(window);

    prefs.dark = dark;

    // Monochrome surfaces with hairline borders. Green only ever means "live" or "copied".
    const char *colors = dark ?
        "@define-color cg_bg #000000; @define-color cg_card #0A0A0A; @define-color cg_border #333333;"
        "@define-color cg_divider #242424; @define-color cg_track #000000; @define-color cg_seg #262626;"
        "@define-color cg_edge #444444; @define-color cg_text #EDEDED; @define-color cg_muted #A1A1A1;"
        "@define-color cg_subtle #666666; @define-color cg_accent #FFFFFF; @define-color cg_accent_hover #CCCCCC;"
        "@define-color cg_on_accent #000000; @define-color cg_focus #0070F3; @define-color cg_live #00DC82;"
        "@define-color cg_off #333333; @define-color cg_off_hover #444444; @define-color cg_knob_off #A1A1A1;" :
        "@define-color cg_bg #FAFAFA; @define-color cg_card #FFFFFF; @define-color cg_border #EAEAEA;"
        "@define-color cg_divider #EAEAEA; @define-color cg_track #FAFAFA; @define-color cg_seg #FFFFFF;"
        "@define-color cg_edge #D4D4D4; @define-color cg_text #171717; @define-color cg_muted #666666;"
        "@define-color cg_subtle #A1A1A1; @define-color cg_accent #171717; @define-color cg_accent_hover #383838;"
        "@define-color cg_on_accent #FFFFFF; @define-color cg_focus #0070F3; @define-color cg_live #008A4E;"
        "@define-color cg_off #C9C9C9; @define-color cg_off_hover #B3B3B3; @define-color cg_knob_off #FFFFFF;";
    static const char rules[] =
        "#settings { background: @cg_bg; }"
        "#settings label { color: @cg_text; }"
        "#settings .titlebar { background: @cg_bg; color: @cg_text; border-color: @cg_border; box-shadow: none; }"
        "#settings .titlebar button { color: @cg_muted; text-shadow: none; -gtk-icon-shadow: none; }"
        "#settings .hero { padding: 2px 0 6px; }"
        "#settings .app-title { font-size: 17px; font-weight: 600; letter-spacing: -0.4px; }"
        "#settings .status-pill { background: @cg_card; border: 1px solid @cg_border; border-radius: 999px; padding: 2px 8px; }"
        "#settings .status-dot { min-width: 6px; min-height: 6px; border-radius: 999px; background: @cg_subtle; }"
        "#settings .status-dot.live { background: @cg_live; }"
        "#settings .status-pill-text { font-size: 11px; color: @cg_muted; font-weight: 500; }"
        "#settings .card { background: @cg_card; border: 1px solid @cg_border; border-radius: 8px; }"
        "#settings .row-title { font-size: 13px; font-weight: 500; }"
        "#settings .row-desc, #settings .footer-note { font-size: 11px; color: @cg_muted; }"
        "#settings .divider { background: @cg_divider; min-height: 1px; margin: 0 13px; }"
        "#settings button, #settings switch { outline: 2px solid @cg_focus; outline-offset: 1px;"
        "  -gtk-outline-radius: 8px; box-shadow: none; text-shadow: none; transition: background 100ms ease-out; }"
        "#settings switch { -gtk-outline-radius: 999px; }"
        "#settings .preview-btn { background: @cg_accent; border: 1px solid @cg_accent;"
        "  border-radius: 6px; padding: 5px 12px; font-size: 12px; font-weight: 500; }"
        "#settings .preview-btn label { color: @cg_on_accent; }"
        "#settings .preview-btn:hover, #settings .preview-btn:active { background: @cg_accent_hover;"
        "  border-color: @cg_accent_hover; }"
        "#settings .preview-btn:disabled { opacity: 0.5; }"
        "#settings .seg-track { background: @cg_track; border: 1px solid @cg_border; border-radius: 6px; padding: 2px; }"
        "#settings .seg-btn { background: transparent; border: 1px solid transparent; border-radius: 4px;"
        "  padding: 3px 10px; font-size: 12px; font-weight: 500; min-height: 0; min-width: 0;"
        "  outline-offset: -2px; -gtk-outline-radius: 4px; }"
        "#settings .styles .seg-btn { padding: 3px 7px; }"
        "#settings .seg-btn label { color: @cg_muted; }"
        "#settings .seg-btn:hover label, #settings .seg-btn.active label { color: @cg_text; }"
        "#settings .seg-btn.active { background: @cg_seg; border-color: @cg_edge; }"
        "#settings switch { background: @cg_off; border: 1px solid transparent; border-radius: 999px;"
        "  min-width: 38px; min-height: 20px; }"
        "#settings switch:hover { background: @cg_off_hover; }"
        "#settings switch:checked { background: @cg_accent; }"
        "#settings switch:checked:hover { background: @cg_accent_hover; }"
        "#settings switch:disabled { opacity: 0.5; }"
        "#settings switch slider { background: @cg_knob_off; border: none; box-shadow: none; border-radius: 999px;"
        "  min-width: 16px; min-height: 16px; margin: 1px; }"
        "#settings switch:checked slider { background: @cg_on_accent; }"
        "#settings .ghost-btn { background: transparent; border: 1px solid transparent;"
        "  border-radius: 6px; padding: 3px 9px; font-size: 12px; }"
        "#settings .ghost-btn label { color: @cg_muted; }"
        "#settings .ghost-btn:hover { background: @cg_card; border-color: @cg_border; }"
        "#settings .ghost-btn:hover label { color: @cg_text; }"
        "#settings .value-label { font-size: 12px; color: @cg_muted; }"
        "#settings scale { padding: 0; }"
        "#settings scale trough { background: @cg_off; border: none; border-radius: 999px; min-height: 4px; }"
        "#settings scale highlight { background: @cg_accent; border-radius: 999px; }"
        "#settings scale slider { background: @cg_card; border: 1px solid @cg_edge; border-radius: 999px;"
        "  min-width: 14px; min-height: 14px; margin: -5px; box-shadow: none; }"
        "#settings scale slider:hover { border-color: @cg_subtle; }";
    g_autofree char *css = g_strconcat(colors, rules, NULL);
    gtk_css_provider_load_from_data(styles, css, -1, NULL);
    sync_classes();
}

static gboolean autostart_enabled(void) {
    g_autoptr(GKeyFile) file = g_key_file_new();
    if (!g_key_file_load_from_file(file, autostart_path, G_KEY_FILE_NONE, NULL))
        return FALSE;
    if (g_key_file_get_boolean(file, "Desktop Entry", "Hidden", NULL))
        return FALSE;
    g_autoptr(GError) err = NULL;
    gboolean enabled = g_key_file_get_boolean(file, "Desktop Entry", "X-GNOME-Autostart-enabled", &err);
    return err ? TRUE : enabled;
}

static char *quote_desktop_exec(const char *arg) {
    gboolean needs_quote = FALSE;
    for (const char *p = arg; *p; ++p) {
        if (*p == ' ' || *p == '\t' || *p == '"' || *p == '\\' || *p == '$' || *p == '`') {
            needs_quote = TRUE;
            break;
        }
    }
    if (!needs_quote) return g_strdup(arg);
    GString *out = g_string_new("\"");
    for (const char *p = arg; *p; ++p) {
        if (*p == '"' || *p == '\\' || *p == '$' || *p == '`')
            g_string_append_c(out, '\\');
        g_string_append_c(out, *p);
    }
    g_string_append_c(out, '"');
    return g_string_free(out, FALSE);
}

static gboolean set_autostart(gboolean enabled) {
    if (!enabled)
        return g_remove(autostart_path) == 0 || errno == ENOENT;

    const char *appimage = g_getenv("APPIMAGE");
    g_autofree char *self_exe = NULL;
    const char *exec_bin = "copyglow";
    if (appimage && *appimage) {
        exec_bin = appimage;
    } else {
        self_exe = g_file_read_link("/proc/self/exe", NULL);
        if (self_exe && *self_exe && g_strcmp0(self_exe, "/usr/bin/copyglow") != 0)
            exec_bin = self_exe;
    }
    g_autofree char *quoted = quote_desktop_exec(exec_bin);
    g_autofree char *exec_line = g_strdup_printf("%s --background", quoted);

    g_autoptr(GKeyFile) file = g_key_file_new();
    g_key_file_set_string(file, "Desktop Entry", "Type", "Application");
    g_key_file_set_string(file, "Desktop Entry", "Name", "CopyGlow");
    g_key_file_set_string(file, "Desktop Entry", "Comment", "Show a brief copy confirmation near the pointer");
    g_key_file_set_string(file, "Desktop Entry", "Comment[zh_CN]", "在鼠标旁短暂显示复制提示");
    g_key_file_set_string(file, "Desktop Entry", "Exec", exec_line);
    g_key_file_set_string(file, "Desktop Entry", "Icon", "copyglow");
    g_key_file_set_string(file, "Desktop Entry", "Categories", "Utility;");
    g_key_file_set_boolean(file, "Desktop Entry", "Terminal", FALSE);
    g_key_file_set_boolean(file, "Desktop Entry", "X-GNOME-Autostart-enabled", TRUE);

    g_autofree char *dir = g_path_get_dirname(autostart_path);
    return g_mkdir_with_parents(dir, 0700) == 0 &&
           g_key_file_save_to_file(file, autostart_path, NULL);
}

static void sync_autostart_switch(void) {
    loading = TRUE;
    gtk_switch_set_active(GTK_SWITCH(autostart_toggle), autostart_enabled());
    loading = FALSE;
}

static void on_autostart_toggled(void) {
    if (loading) return;
    gboolean desired = gtk_switch_get_active(GTK_SWITCH(autostart_toggle));
    if (!set_autostart(desired)) {
        sync_autostart_switch();
        gtk_label_set_text(GTK_LABEL(status_label), "无法更新开机自启设置");
    } else {
        gtk_label_set_text(GTK_LABEL(status_label),
                           !available ? "复制提示需要 X11 会话" :
                           prefs.enabled ? "不读取剪贴板或选中的文字" : "复制提示已暂停");
    }
}

static void update_ui(void) {
    prefs.enabled = gtk_switch_get_active(GTK_SWITCH(toggle));
    if (tray_toggle) {
        gboolean prev = loading;
        loading = TRUE;
        gtk_check_menu_item_set_active(GTK_CHECK_MENU_ITEM(tray_toggle), prefs.enabled);
        loading = prev;
    }
    appearance();
    gtk_label_set_text(GTK_LABEL(status_pill_text),
                       !available ? "需 X11" : prefs.enabled ? "运行中" : "已暂停");
    gtk_label_set_text(GTK_LABEL(status_label),
                       !available ? "复制提示需要 X11 会话" :
                       prefs.enabled ? "不读取剪贴板或选中的文字" : "复制提示已暂停");
}

static void on_tray_toggled(GtkCheckMenuItem *item, gpointer data) {
    (void)data;
    if (loading) return;
    gtk_switch_set_active(GTK_SWITCH(toggle), gtk_check_menu_item_get_active(item));
}

static void save_prefs(void) {
    if (loading) return;
    update_ui();
    g_autoptr(GKeyFile) file = g_key_file_new();
    g_key_file_set_boolean(file, "feedback", "paused", !prefs.enabled);
    g_key_file_set_integer(file, "feedback", "theme", theme_mode);
    g_key_file_set_integer(file, "feedback", "position", prefs.position);
    g_key_file_set_integer(file, "feedback", "style", prefs.style);
    g_key_file_set_integer(file, "feedback", "content", prefs.content);
    g_key_file_set_integer(file, "feedback", "size", prefs.size);
    g_key_file_set_integer(file, "feedback", "opacity", prefs.opacity);
    g_autofree char *dir = g_path_get_dirname(path);
    if (g_mkdir_with_parents(dir, 0700) || !g_key_file_save_to_file(file, path, NULL))
        gtk_label_set_text(GTK_LABEL(status_label), "无法保存设置");
}

static void select_theme(GtkButton *btn, gpointer data) {
    (void)btn;
    theme_mode = GPOINTER_TO_INT(data);
    save_prefs();
}

static void select_position(GtkButton *btn, gpointer data) {
    (void)btn;
    prefs.position = GPOINTER_TO_INT(data);
    save_prefs();
    if (available) feedback_preview();
}

static void select_style(GtkButton *btn, gpointer data) {
    (void)btn;
    prefs.style = GPOINTER_TO_INT(data);
    save_prefs();
    if (available) feedback_preview();
}

static void select_content(GtkButton *btn, gpointer data) {
    (void)btn;
    prefs.content = GPOINTER_TO_INT(data);
    save_prefs();
    if (available) feedback_preview();
}

static void on_percent_changed(GtkRange *range, gpointer data) {
    (void)data;
    if (loading) return;
    int *percent = GTK_WIDGET(range) == size_scale ? &prefs.size : &prefs.opacity;
    int value = (int)lround(gtk_range_get_value(range) / 5.0) * 5;
    loading = TRUE;
    gtk_range_set_value(range, value);
    loading = FALSE;
    if (*percent == value) return;
    *percent = value;
    save_prefs();
    if (available) feedback_preview();
}

static gboolean draw_sample(GtkWidget *widget, cairo_t *cr, gpointer data) {
    (void)data;
    if (prefs.dark) cairo_set_source_rgb(cr, 0, 0, 0);
    else cairo_set_source_rgb(cr, 0xFA / 255.0, 0xFA / 255.0, 0xFA / 255.0);
    cairo_paint(cr);
    // The widget trims the canvas margin on the left so the capsule lines up with the title.
    double k = prefs.size / 100.0;
    cairo_translate(cr, -9 * k, gtk_widget_get_allocated_height(widget) / 2.0 - 22 * k);
    feedback_draw_sample(cr, &prefs, gtk_widget_get_scale_factor(widget));
    return TRUE;
}

static GtkWidget *segments(GtkWidget **buttons, const char *labels[], int count, GCallback select_option) {
    GtkWidget *track = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 2);
    gtk_style_context_add_class(gtk_widget_get_style_context(track), "seg-track");
    gtk_widget_set_valign(track, GTK_ALIGN_CENTER);
    for (int i = 0; i < count; ++i) {
        buttons[i] = gtk_button_new_with_label(labels[i]);
        gtk_style_context_add_class(gtk_widget_get_style_context(buttons[i]), "seg-btn");
        g_signal_connect(buttons[i], "clicked", select_option, GINT_TO_POINTER(i));
        gtk_box_pack_start(GTK_BOX(track), buttons[i], FALSE, FALSE, 0);
    }
    return track;
}

static gboolean on_key_press(GtkWidget *w, GdkEventKey *ev, gpointer data) {
    (void)w; (void)data;
    if ((ev->state & GDK_CONTROL_MASK) && (ev->keyval == GDK_KEY_Return || ev->keyval == GDK_KEY_KP_Enter)) {
        if (available) feedback_preview();
        return TRUE;
    }
    return FALSE;
}

static void present(void) {
    sync_autostart_switch();
    gtk_widget_show_all(window);
    gtk_window_present(GTK_WINDOW(window));
}
static void quit(void) { g_application_quit(g_application_get_default()); }

static GtkWidget *make_label(const char *text, const char *cls) {
    GtkWidget *lbl = gtk_label_new(text);
    gtk_widget_set_halign(lbl, GTK_ALIGN_START);
    if (cls) gtk_style_context_add_class(gtk_widget_get_style_context(lbl), cls);
    return lbl;
}

static GtkWidget *percent_slider(GtkWidget **scale, GtkWidget **value, double min, double max) {
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_widget_set_valign(box, GTK_ALIGN_CENTER);
    *scale = gtk_scale_new_with_range(GTK_ORIENTATION_HORIZONTAL, min, max, 5);
    gtk_scale_set_draw_value(GTK_SCALE(*scale), FALSE);
    gtk_range_set_increments(GTK_RANGE(*scale), 5, 5);
    gtk_widget_set_size_request(*scale, 140, -1);
    gtk_widget_set_valign(*scale, GTK_ALIGN_CENTER);
    gtk_box_pack_start(GTK_BOX(box), *scale, TRUE, TRUE, 0);
    *value = make_label("", "value-label");
    gtk_label_set_xalign(GTK_LABEL(*value), 1.0f);
    gtk_widget_set_size_request(*value, 38, -1);
    gtk_widget_set_valign(*value, GTK_ALIGN_CENTER);
    gtk_box_pack_end(GTK_BOX(box), *value, FALSE, FALSE, 0);
    g_signal_connect(*scale, "value-changed", G_CALLBACK(on_percent_changed), NULL);
    return box;
}

static void activate(GtkApplication *app, gpointer data) {
    (void)data;
    if (window) { present(); return; }

    window = gtk_application_window_new(app);
    gtk_widget_set_name(window, "settings");
    gtk_window_set_title(GTK_WINDOW(window), "CopyGlow");
    gtk_window_set_icon_name(GTK_WINDOW(window), "copyglow");
    gtk_window_set_resizable(GTK_WINDOW(window), FALSE);
    gtk_window_set_default_size(GTK_WINDOW(window), 412, -1);
    g_signal_connect(window, "delete-event", G_CALLBACK(gtk_widget_hide_on_delete), NULL);
    g_signal_connect(window, "key-press-event", G_CALLBACK(on_key_press), NULL);

    GtkWidget *root = gtk_box_new(GTK_ORIENTATION_VERTICAL, 10);
    gtk_container_set_border_width(GTK_CONTAINER(root), 18);
    gtk_container_add(GTK_CONTAINER(window), root);

    // Header
    GtkWidget *header = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10);
    gtk_style_context_add_class(gtk_widget_get_style_context(header), "hero");
    gtk_box_pack_start(GTK_BOX(root), header, FALSE, FALSE, 0);

    GtkWidget *hero_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 9);
    GtkWidget *title_box = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_box_pack_start(GTK_BOX(title_box), make_label("CopyGlow", "app-title"), FALSE, FALSE, 0);

    GtkWidget *pill = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 5);
    gtk_style_context_add_class(gtk_widget_get_style_context(pill), "status-pill");
    gtk_widget_set_valign(pill, GTK_ALIGN_CENTER);
    status_dot = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(status_dot), "status-dot");
    gtk_widget_set_valign(status_dot, GTK_ALIGN_CENTER);
    status_pill_text = make_label("运行中", "status-pill-text");
    gtk_box_pack_start(GTK_BOX(pill), status_dot, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(pill), status_pill_text, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(title_box), pill, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(hero_text), title_box, FALSE, FALSE, 0);

    // A still of the feedback capsule, in the selected style.
    sample = gtk_drawing_area_new();
    // Reserve the largest sample so changing scale never moves the sliders.
    gtk_widget_set_size_request(sample, 154, 74);
    gtk_widget_set_halign(sample, GTK_ALIGN_START);
    g_signal_connect(sample, "draw", G_CALLBACK(draw_sample), NULL);
    gtk_box_pack_start(GTK_BOX(hero_text), sample, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(header), hero_text, TRUE, TRUE, 0);

    GtkWidget *preview = gtk_button_new_with_label("预览提示");
    gtk_style_context_add_class(gtk_widget_get_style_context(preview), "preview-btn");
    gtk_widget_set_valign(preview, GTK_ALIGN_CENTER);
    gtk_widget_set_tooltip_text(preview, "预览复制提示 (Ctrl+Enter)");
    g_signal_connect(preview, "clicked", G_CALLBACK(feedback_preview), NULL);
    gtk_box_pack_end(GTK_BOX(header), preview, FALSE, FALSE, 0);

    // General Card
    GtkWidget *card = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(card), "card");
    gtk_box_pack_start(GTK_BOX(root), card, FALSE, FALSE, 0);

    // Row 1: Enable switch
    GtkWidget *row1 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    gtk_container_set_border_width(GTK_CONTAINER(row1), 9);
    GtkWidget *r1_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_box_pack_start(GTK_BOX(r1_text), make_label("启用复制提示", "row-title"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(r1_text), make_label("在鼠标旁显示复制提示", "row-desc"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(row1), r1_text, TRUE, TRUE, 0);
    toggle = gtk_switch_new();
    gtk_widget_set_valign(toggle, GTK_ALIGN_CENTER);
    gtk_box_pack_end(GTK_BOX(row1), toggle, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row1, FALSE, FALSE, 0);

    // Divider
    GtkWidget *div1 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(div1), "divider");
    gtk_box_pack_start(GTK_BOX(card), div1, FALSE, FALSE, 0);

    // Row 2: Autostart switch
    GtkWidget *row_auto = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    gtk_container_set_border_width(GTK_CONTAINER(row_auto), 9);
    GtkWidget *ra_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_box_pack_start(GTK_BOX(ra_text), make_label("开机自动启动", "row-title"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(ra_text), make_label("登录桌面时在托盘静默运行", "row-desc"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(row_auto), ra_text, TRUE, TRUE, 0);
    autostart_toggle = gtk_switch_new();
    gtk_widget_set_valign(autostart_toggle, GTK_ALIGN_CENTER);
    gtk_box_pack_end(GTK_BOX(row_auto), autostart_toggle, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row_auto, FALSE, FALSE, 0);

    // Divider
    GtkWidget *div2 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(div2), "divider");
    gtk_box_pack_start(GTK_BOX(card), div2, FALSE, FALSE, 0);

    // Row 3: Theme segmented control
    GtkWidget *row2 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    gtk_container_set_border_width(GTK_CONTAINER(row2), 9);
    GtkWidget *r2_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_box_pack_start(GTK_BOX(r2_text), make_label("外观主题", "row-title"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(r2_text), make_label("设置面板与提示配色", "row-desc"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(row2), r2_text, TRUE, TRUE, 0);

    const char *theme_labels[] = {"自动", "浅色", "深色"};
    GtkWidget *theme_track = segments(theme_buttons, theme_labels, G_N_ELEMENTS(theme_labels), G_CALLBACK(select_theme));
    gtk_box_pack_end(GTK_BOX(row2), theme_track, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row2, FALSE, FALSE, 0);

    GtkWidget *div3 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(div3), "divider");
    gtk_box_pack_start(GTK_BOX(card), div3, FALSE, FALSE, 0);

    // Row 4: Feedback position
    GtkWidget *row_position = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    gtk_container_set_border_width(GTK_CONTAINER(row_position), 9);
    GtkWidget *position_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_box_pack_start(GTK_BOX(position_text), make_label("提示位置", "row-title"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(position_text), make_label("相对于鼠标指针", "row-desc"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(row_position), position_text, TRUE, TRUE, 0);
    const char *position_labels[] = {"右侧", "左侧", "上方", "下方"};
    GtkWidget *position_track = segments(position_buttons, position_labels, G_N_ELEMENTS(position_labels),
                                         G_CALLBACK(select_position));
    gtk_box_pack_end(GTK_BOX(row_position), position_track, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row_position, FALSE, FALSE, 0);

    GtkWidget *div4 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(div4), "divider");
    gtk_box_pack_start(GTK_BOX(card), div4, FALSE, FALSE, 0);

    // Row 5: Feedback style
    GtkWidget *row_style = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    gtk_container_set_border_width(GTK_CONTAINER(row_style), 9);
    gtk_box_pack_start(GTK_BOX(row_style), make_label("提示样式", "row-title"), TRUE, TRUE, 0);
    const char *style_labels[] = {"简约", "拟物", "Linear", "Vercel", "Discord"};
    GtkWidget *style_track = segments(style_buttons, style_labels, G_N_ELEMENTS(style_labels),
                                      G_CALLBACK(select_style));
    gtk_style_context_add_class(gtk_widget_get_style_context(style_track), "styles");
    gtk_box_pack_end(GTK_BOX(row_style), style_track, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row_style, FALSE, FALSE, 0);

    GtkWidget *div5 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(div5), "divider");
    gtk_box_pack_start(GTK_BOX(card), div5, FALSE, FALSE, 0);

    // Row 6: Feedback content
    GtkWidget *row_content = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    gtk_container_set_border_width(GTK_CONTAINER(row_content), 9);
    GtkWidget *content_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_box_pack_start(GTK_BOX(content_text), make_label("提示内容", "row-title"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(content_text), make_label("选择胶囊内显示的内容", "row-desc"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(row_content), content_text, TRUE, TRUE, 0);
    const char *content_labels[] = {"图文", "仅图标", "仅文字"};
    GtkWidget *content_track = segments(content_buttons, content_labels, G_N_ELEMENTS(content_labels),
                                        G_CALLBACK(select_content));
    gtk_box_pack_end(GTK_BOX(row_content), content_track, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row_content, FALSE, FALSE, 0);

    GtkWidget *div6 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(div6), "divider");
    gtk_box_pack_start(GTK_BOX(card), div6, FALSE, FALSE, 0);

    // Row 7: Feedback size
    GtkWidget *row_size = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    gtk_container_set_border_width(GTK_CONTAINER(row_size), 9);
    GtkWidget *size_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_box_pack_start(GTK_BOX(size_text), make_label("提示大小", "row-title"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(size_text), make_label("75%–200%，每档 5%", "row-desc"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(row_size), size_text, TRUE, TRUE, 0);
    GtkWidget *size_track = percent_slider(&size_scale, &size_value, 75, 200);
    gtk_box_pack_end(GTK_BOX(row_size), size_track, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row_size, FALSE, FALSE, 0);

    GtkWidget *div7 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(div7), "divider");
    gtk_box_pack_start(GTK_BOX(card), div7, FALSE, FALSE, 0);

    // Row 8: Opacity
    GtkWidget *row_opacity = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    gtk_container_set_border_width(GTK_CONTAINER(row_opacity), 9);
    GtkWidget *opacity_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_box_pack_start(GTK_BOX(opacity_text), make_label("不透明度", "row-title"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(opacity_text), make_label("50%–100%，默认 90%", "row-desc"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(row_opacity), opacity_text, TRUE, TRUE, 0);
    GtkWidget *opacity_track = percent_slider(&opacity_scale, &opacity_value, 50, 100);
    gtk_box_pack_end(GTK_BOX(row_opacity), opacity_track, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row_opacity, FALSE, FALSE, 0);

    // Footer
    GtkWidget *footer = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10);
    status_label = make_label("", "footer-note");
    gtk_widget_set_valign(status_label, GTK_ALIGN_CENTER);
    gtk_box_pack_start(GTK_BOX(footer), status_label, TRUE, TRUE, 0);
    GtkWidget *exit_btn = gtk_button_new_with_label("退出");
    gtk_style_context_add_class(gtk_widget_get_style_context(exit_btn), "ghost-btn");
    g_signal_connect(exit_btn, "clicked", G_CALLBACK(quit), NULL);
    gtk_box_pack_end(GTK_BOX(footer), exit_btn, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(root), footer, FALSE, FALSE, 0);

    // Load preferences
    loading = TRUE;
    path = g_build_filename(g_get_user_config_dir(), "copyglow", "settings.ini", NULL);
    autostart_path = g_build_filename(g_get_user_config_dir(), "autostart", "com.eazedyu.copyglow.desktop", NULL);
    g_autoptr(GKeyFile) file = g_key_file_new();
    g_key_file_load_from_file(file, path, G_KEY_FILE_NONE, NULL);
    gtk_switch_set_active(GTK_SWITCH(toggle), !g_key_file_get_boolean(file, "feedback", "paused", NULL));
    gtk_switch_set_active(GTK_SWITCH(autostart_toggle), autostart_enabled());
    int mode = g_key_file_get_integer(file, "feedback", "theme", NULL);
    theme_mode = (mode >= 0 && mode <= 2) ? mode : 0;
    int position = g_key_file_get_integer(file, "feedback", "position", NULL);
    prefs.position = (position >= FEEDBACK_RIGHT && position <= FEEDBACK_BELOW) ? position : FEEDBACK_RIGHT;
    int style = g_key_file_get_integer(file, "feedback", "style", NULL);
    prefs.style = style >= FEEDBACK_FLAT && style <= FEEDBACK_DISCORD ? style : FEEDBACK_FLAT;
    g_autoptr(GError) content_error = NULL;
    int content = g_key_file_get_integer(file, "feedback", "content", &content_error);
    if (!content_error && content >= FEEDBACK_TEXT_CHECK && content <= FEEDBACK_TEXT_ONLY) {
        prefs.content = content;
    } else {
        // v0.9 stored a boolean. Earlier releases inferred content from the style.
        g_autoptr(GError) text_error = NULL;
        gboolean text = g_key_file_get_boolean(file, "feedback", "text", &text_error);
        if (text_error) text = prefs.style != FEEDBACK_GLOSSY;
        prefs.content = text ? FEEDBACK_TEXT_CHECK : FEEDBACK_CHECK_ONLY;
    }
    int size = g_key_file_get_integer(file, "feedback", "size", NULL);
    prefs.size = (size >= 75 && size <= 200) ? size : 100;
    int opacity = g_key_file_get_integer(file, "feedback", "opacity", NULL);
    prefs.opacity = (opacity >= 50 && opacity <= 100) ? opacity : 90;
    loading = FALSE;

    styles = gtk_css_provider_new();
    gtk_style_context_add_provider_for_screen(gdk_screen_get_default(), GTK_STYLE_PROVIDER(styles),
                                              GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    GSettingsSchemaSource *source = g_settings_schema_source_get_default();
    g_autoptr(GSettingsSchema) schema = source ? g_settings_schema_source_lookup(source, "org.gnome.desktop.interface", TRUE) : NULL;
    if (schema && g_settings_schema_has_key(schema, "color-scheme")) {
        desktop = g_settings_new_full(schema, NULL, NULL);
        g_signal_connect(desktop, "changed::color-scheme", G_CALLBACK(appearance), NULL);
    }
    g_signal_connect(gtk_settings_get_default(), "notify::gtk-theme-name", G_CALLBACK(appearance), NULL);
    g_signal_connect(gtk_settings_get_default(), "notify::gtk-application-prefer-dark-theme", G_CALLBACK(appearance), NULL);
    g_signal_connect(gtk_settings_get_default(), "notify::gtk-enable-animations", G_CALLBACK(appearance), NULL);
    g_signal_connect(window, "notify::scale-factor", G_CALLBACK(appearance), NULL);
    g_signal_connect(toggle, "notify::active", G_CALLBACK(save_prefs), NULL);
    g_signal_connect(autostart_toggle, "notify::active", G_CALLBACK(on_autostart_toggled), NULL);

    available = GDK_IS_X11_DISPLAY(gdk_display_get_default()) && feedback_start(&prefs);
    gtk_widget_set_sensitive(toggle, available);
    gtk_widget_set_sensitive(preview, available);

    tray = app_indicator_new("copyglow", "copyglow", APP_INDICATOR_CATEGORY_APPLICATION_STATUS);
    app_indicator_set_title(tray, "CopyGlow");
    GtkWidget *menu = gtk_menu_new();
    tray_toggle = gtk_check_menu_item_new_with_label("启用复制提示");
    gtk_widget_set_sensitive(tray_toggle, available);
    GtkWidget *preview_item = gtk_menu_item_new_with_label("预览提示");
    gtk_widget_set_sensitive(preview_item, available);
    GtkWidget *settings_item = gtk_menu_item_new_with_label("打开设置");
    GtkWidget *exit_item = gtk_menu_item_new_with_label("退出 CopyGlow");
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), tray_toggle);
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), preview_item);
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), gtk_separator_menu_item_new());
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), settings_item);
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), gtk_separator_menu_item_new());
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), exit_item);
    g_signal_connect(tray_toggle, "toggled", G_CALLBACK(on_tray_toggled), NULL);
    g_signal_connect(preview_item, "activate", G_CALLBACK(feedback_preview), NULL);
    g_signal_connect(settings_item, "activate", G_CALLBACK(present), NULL);
    g_signal_connect(exit_item, "activate", G_CALLBACK(quit), NULL);
    gtk_widget_show_all(menu);
    app_indicator_set_menu(tray, GTK_MENU(menu));
    app_indicator_set_secondary_activate_target(tray, settings_item);
    app_indicator_set_status(tray, APP_INDICATOR_STATUS_ACTIVE);

    update_ui();
    gtk_widget_show_all(root);
    if (!start_hidden)
        gtk_widget_show(window);
}

static gint on_local_options(GApplication *app, GVariantDict *opts, gpointer data) {
    (void)app; (void)data;
    if (g_variant_dict_contains(opts, "background"))
        start_hidden = TRUE;
    return -1;
}

int main(int argc, char **argv) {
    static const GOptionEntry options[] = {
        {"background", 'b', 0, G_OPTION_ARG_NONE, NULL, "Start minimized to the system tray", NULL},
        {NULL, 0, 0, 0, NULL, NULL, NULL}
    };
    g_autoptr(GtkApplication) app = gtk_application_new("com.eazedyu.copyglow", (GApplicationFlags)0);
    g_application_add_main_option_entries(G_APPLICATION(app), options);
    g_signal_connect(app, "handle-local-options", G_CALLBACK(on_local_options), NULL);
    g_signal_connect(app, "activate", G_CALLBACK(activate), NULL);
    int result = g_application_run(G_APPLICATION(app), argc, argv);
    feedback_stop();
    g_clear_object(&styles);
    g_clear_object(&desktop);
    g_clear_object(&tray);
    g_free(path);
    g_free(autostart_path);
    return result;
}
