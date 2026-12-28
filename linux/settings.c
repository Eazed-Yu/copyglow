#include "feedback.h"
#include <errno.h>
#include <glib/gstdio.h>
#include <gtk/gtk.h>
#include <gdk/gdkx.h>
#include <libayatana-appindicator/app-indicator.h>

static GtkWidget *window, *toggle, *autostart_toggle, *tray_toggle;
static GtkWidget *status_label, *status_dot, *status_pill_text;
static GtkWidget *theme_buttons[3];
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

static void highlight(GtkWidget **buttons, int selected) {
    for (int i = 0; i < 3; ++i) {
        GtkStyleContext *ctx = gtk_widget_get_style_context(buttons[i]);
        if (i == selected) gtk_style_context_add_class(ctx, "active");
        else gtk_style_context_remove_class(ctx, "active");
    }
}

static void sync_classes(void) {
    highlight(theme_buttons, theme_mode);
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

    const char *bg          = dark ? "#0E0F12" : "#F6F8FB";
    const char *card        = dark ? "#15161B" : "#FFFFFF";
    const char *border      = dark ? "#24262E" : "#E3E8EF";
    const char *divider     = dark ? "#1E2028" : "#EDF1F6";
    const char *track       = dark ? "#101116" : "#EDF1F6";
    const char *seg_active  = dark ? "#232630" : "#FFFFFF";
    const char *seg_border  = dark ? "#343846" : "#D4DCE6";
    const char *text        = dark ? "#F3F4F6" : "#0F172A";
    const char *muted       = dark ? "#8A8F98" : "#64748B";
    const char *subtle      = dark ? "#5C616B" : "#94A3B8";
    const char *accent      = dark ? "#38BDF8" : "#0284C7";
    const char *btn_bg      = dark ? "#1A1C23" : "#FFFFFF";
    const char *btn_hover   = dark ? "#22252E" : "#F1F5F9";
    const char *pill_bg     = dark ? "#161922" : "#EDF2F7";
    const char *live_dot    = dark ? "#34D399" : "#10B981";
    const char *switch_off  = dark ? "#272A34" : "#CBD5E1";

    g_autofree char *css = g_strdup_printf(
        "#settings { background: %s; }"
        "#settings label { color: %s; }"
        "#settings .app-title { font-size: 15px; font-weight: 700; letter-spacing: -0.2px; }"
        "#settings .status-pill { background: %s; border: 1px solid %s; border-radius: 999px; padding: 2px 8px; }"
        "#settings .status-dot { min-width: 6px; min-height: 6px; border-radius: 999px; background: %s; }"
        "#settings .status-dot.live { background: %s; }"
        "#settings .status-pill-text { font-size: 11px; color: %s; font-weight: 500; }"
        "#settings .card { background: %s; border: 1px solid %s; border-radius: 10px; }"
        "#settings .row-title { font-size: 13px; font-weight: 500; color: %s; }"
        "#settings .row-desc { font-size: 11px; color: %s; }"
        "#settings .divider { background: %s; min-height: 1px; }"
        "#settings .preview-btn { background: %s; color: %s; border: 1px solid %s;"
        "  border-radius: 7px; padding: 5px 11px; font-size: 12px; font-weight: 500;"
        "  box-shadow: none; text-shadow: none; }"
        "#settings .preview-btn:hover { background: %s; border-color: %s; }"
        "#settings .seg-track { background: %s; border: 1px solid %s; border-radius: 7px; padding: 2px; }"
        "#settings .seg-btn { background: transparent; color: %s; border: 1px solid transparent;"
        "  border-radius: 5px; padding: 3px 10px; font-size: 12px; font-weight: 500;"
        "  min-height: 0; min-width: 0; box-shadow: none; text-shadow: none; }"
        "#settings .seg-btn:hover { color: %s; }"
        "#settings .seg-btn.active { background: %s; color: %s; border-color: %s; }"
        "#settings switch { background: %s; border: 1px solid transparent; border-radius: 999px;"
        "  min-width: 38px; min-height: 20px; box-shadow: none; }"
        "#settings switch:checked { background: %s; }"
        "#settings switch slider { background: #FFFFFF; border-radius: 999px; min-width: 16px; min-height: 16px; margin: 1px; }"
        "#settings .footer-note { font-size: 11px; color: %s; }"
        "#settings .ghost-btn { background: transparent; color: %s; border: 1px solid transparent;"
        "  border-radius: 6px; padding: 3px 9px; font-size: 12px; box-shadow: none; text-shadow: none; }"
        "#settings .ghost-btn:hover { background: %s; color: %s; border-color: %s; }",
        bg, text,
        pill_bg, border, subtle, live_dot, muted,
        card, border, text, muted, divider,
        btn_bg, text, border, btn_hover, seg_border,
        track, border, muted, text, seg_active, text, seg_border,
        switch_off, accent,
        muted, muted, btn_hover, text, border);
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
    g_autofree char *dir = g_path_get_dirname(path);
    if (g_mkdir_with_parents(dir, 0700) || !g_key_file_save_to_file(file, path, NULL))
        gtk_label_set_text(GTK_LABEL(status_label), "无法保存设置");
}

static void select_option(GtkButton *btn, gpointer data) {
    (void)btn;
    theme_mode = GPOINTER_TO_INT(data);
    save_prefs();
}

static GtkWidget *segments(GtkWidget **buttons, const char *labels[]) {
    GtkWidget *track = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 2);
    gtk_style_context_add_class(gtk_widget_get_style_context(track), "seg-track");
    gtk_widget_set_valign(track, GTK_ALIGN_CENTER);
    for (int i = 0; i < 3; ++i) {
        buttons[i] = gtk_button_new_with_label(labels[i]);
        gtk_style_context_add_class(gtk_widget_get_style_context(buttons[i]), "seg-btn");
        g_signal_connect(buttons[i], "clicked", G_CALLBACK(select_option), GINT_TO_POINTER(i));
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

    GtkWidget *root = gtk_box_new(GTK_ORIENTATION_VERTICAL, 14);
    gtk_container_set_border_width(GTK_CONTAINER(root), 18);
    gtk_container_add(GTK_CONTAINER(window), root);

    // Header
    GtkWidget *header = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10);
    gtk_box_pack_start(GTK_BOX(root), header, FALSE, FALSE, 0);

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
    gtk_box_pack_start(GTK_BOX(header), title_box, TRUE, TRUE, 0);

    GtkWidget *preview = gtk_button_new_with_label("预览提示");
    gtk_style_context_add_class(gtk_widget_get_style_context(preview), "preview-btn");
    gtk_widget_set_tooltip_text(preview, "预览复制提示 (Ctrl+Enter)");
    g_signal_connect(preview, "clicked", G_CALLBACK(feedback_preview), NULL);
    gtk_box_pack_end(GTK_BOX(header), preview, FALSE, FALSE, 0);

    // General Card
    GtkWidget *card = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(card), "card");
    gtk_box_pack_start(GTK_BOX(root), card, FALSE, FALSE, 0);

    // Row 1: Enable switch
    GtkWidget *row1 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    gtk_container_set_border_width(GTK_CONTAINER(row1), 13);
    GtkWidget *r1_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_box_pack_start(GTK_BOX(r1_text), make_label("启用复制提示", "row-title"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(r1_text), make_label("在鼠标旁显示「已复制 ✓」", "row-desc"), FALSE, FALSE, 0);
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
    gtk_container_set_border_width(GTK_CONTAINER(row_auto), 13);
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
    gtk_container_set_border_width(GTK_CONTAINER(row2), 13);
    GtkWidget *r2_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_box_pack_start(GTK_BOX(r2_text), make_label("外观主题", "row-title"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(r2_text), make_label("设置面板与提示配色", "row-desc"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(row2), r2_text, TRUE, TRUE, 0);

    const char *theme_labels[] = {"自动", "浅色", "深色"};
    gtk_box_pack_end(GTK_BOX(row2), segments(theme_buttons, theme_labels), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row2, FALSE, FALSE, 0);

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
