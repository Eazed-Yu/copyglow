#include "feedback.h"
#include <gtk/gtk.h>
#include <gdk/gdkx.h>
#include <libayatana-appindicator/app-indicator.h>

static GtkWidget *window, *toggle, *theme, *status;
static GtkCssProvider *styles;
static AppIndicator *tray;
static GSettings *desktop;
static gboolean available;
static Feedback prefs;
static char *path;

static RGB mix(RGB a, RGB b, double t) {
    return (RGB){a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t};
}

static guint hex(RGB c) {
    return ((guint)(c.r * 255) << 16) | ((guint)(c.g * 255) << 8) | (guint)(c.b * 255);
}

static void appearance(void) {
    GtkSettings *settings = gtk_settings_get_default();
    g_autofree char *name = NULL;
    gboolean prefer_dark;
    g_object_get(settings, "gtk-theme-name", &name, "gtk-application-prefer-dark-theme", &prefer_dark,
                 "gtk-enable-animations", &prefs.animate, NULL);
    g_autofree char *scheme = desktop ? g_settings_get_string(desktop, "color-scheme") : NULL;
    g_autofree char *lower = g_ascii_strdown(name, -1);
    gboolean dark = prefer_dark || g_strrstr(lower, "dark");
    if (g_strcmp0(scheme, "prefer-dark") == 0) dark = TRUE;
    if (g_strcmp0(scheme, "prefer-light") == 0) dark = FALSE;
    int mode = gtk_combo_box_get_active(GTK_COMBO_BOX(theme));
    if (mode != 0) dark = mode == 2;
    GdkRGBA selected;
    RGB accent = {.39, .37, .85};
    if (gtk_style_context_lookup_color(gtk_widget_get_style_context(window), "theme_selected_bg_color", &selected))
        accent = (RGB){selected.red, selected.green, selected.blue};
    RGB base = dark ? (RGB){.095,.095,.105} : (RGB){1,1,1};
    RGB text = dark ? (RGB){.95,.95,.97} : (RGB){.105,.105,.12};
    prefs.surface = dark ? (RGB){.125,.141,.161} : (RGB){.98,.988,.988};
    prefs.rim = dark ? (RGB){.36,.39,.415} : (RGB){.694,.75,.753};
    prefs.ink = dark ? (RGB){.44,.93,.75} : (RGB){0,.47,.33};
    prefs.scale = gtk_widget_get_scale_factor(window);
    g_autofree char *css = g_strdup_printf(
        "#settings { background: #%06x; } #settings label { color: #%06x; }"
        "#settings .title { font-size: 18px; font-weight: bold; }"
        "#settings .note { color: #%06x; font-size: 12px; }"
        "#settings button, #settings switch { background: #%06x; color: #%06x;"
        "border: 1px solid #%06x; border-radius: 8px; box-shadow: none; text-shadow: none; }"
        "#settings button:hover { background: #%06x; }"
        "#settings switch:checked { background: #%06x; }"
        "#settings .preview { background: #%06x; padding: 7px 16px; }"
        "#settings .preview:hover { background: #%06x; }",
        hex(mix(base, accent, .04)), hex(text), hex(mix(text,base,.33)), hex(base), hex(text),
        hex(mix(base,text,.18)), hex(mix(base,accent,.17)), hex(mix(text, accent, .46)),
        hex(mix(base,accent,.21)), hex(mix(base,accent,.32)));
    gtk_css_provider_load_from_data(styles, css, -1, NULL);
}

static void update(void) {
    prefs.enabled = gtk_switch_get_active(GTK_SWITCH(toggle));
    appearance();
    gtk_label_set_text(GTK_LABEL(status), !available ? "复制提示需要 X11 会话" :
                       prefs.enabled ? "仅监听变化，不读取剪贴板内容" : "复制提示已暂停");
}

static void save(void) {
    update();
    g_autoptr(GKeyFile) file = g_key_file_new();
    g_key_file_set_boolean(file, "feedback", "paused", !prefs.enabled);
    g_key_file_set_integer(file, "feedback", "theme", gtk_combo_box_get_active(GTK_COMBO_BOX(theme)));
    g_autofree char *dir = g_path_get_dirname(path);
    if (g_mkdir_with_parents(dir, 0700) || !g_key_file_save_to_file(file, path, NULL))
        gtk_label_set_text(GTK_LABEL(status), "无法保存设置");
}

static void present(void) { gtk_window_present(GTK_WINDOW(window)); }
static void quit(void) { g_application_quit(g_application_get_default()); }

static GtkWidget *label(const char *title, const char *style) {
    GtkWidget *widget = gtk_label_new(title);
    gtk_widget_set_halign(widget, GTK_ALIGN_START);
    if (style) gtk_style_context_add_class(gtk_widget_get_style_context(widget), style);
    return widget;
}

static void activate(GtkApplication *app, gpointer data) {
    (void)data;
    if (window) { present(); return; }
    window = gtk_application_window_new(app);
    gtk_widget_set_name(window, "settings");
    gtk_window_set_title(GTK_WINDOW(window), "CopyGlow");
    gtk_window_set_icon_name(GTK_WINDOW(window), "copyglow");
    gtk_window_set_resizable(GTK_WINDOW(window), FALSE);
    g_signal_connect(window, "delete-event", G_CALLBACK(gtk_widget_hide_on_delete), NULL);
    GtkWidget *grid = gtk_grid_new();
    gtk_grid_set_column_spacing(GTK_GRID(grid), 40);
    gtk_grid_set_row_spacing(GTK_GRID(grid), 15);
    gtk_container_set_border_width(GTK_CONTAINER(grid), 20);
    gtk_container_add(GTK_CONTAINER(window), grid);
    GtkWidget *preview = gtk_button_new_with_label("预览");
    gtk_style_context_add_class(gtk_widget_get_style_context(preview), "preview");
    g_signal_connect(preview, "clicked", G_CALLBACK(feedback_preview), NULL);
    toggle = gtk_switch_new();
    gtk_widget_set_halign(toggle, GTK_ALIGN_END);
    theme = gtk_combo_box_text_new();
    const char *choices[] = {"跟随系统", "浅色", "深色"};
    for (int i = 0; i < 3; i++) gtk_combo_box_text_append_text(GTK_COMBO_BOX_TEXT(theme), choices[i]);
    status = label("", "note");
    GtkWidget *exit_button = gtk_button_new_with_label("退出");
    g_signal_connect(exit_button, "clicked", G_CALLBACK(quit), NULL);
    GtkWidget *rows[][2] = {{label("CopyGlow", "title"), preview}, {label("在鼠标旁显示复制提示", NULL), toggle},
                           {label("外观", NULL), theme}, {status, exit_button}};
    for (int i = 0; i < 4; ++i) {
        gtk_grid_attach(GTK_GRID(grid), rows[i][0], 0, i, 1, 1);
        gtk_grid_attach(GTK_GRID(grid), rows[i][1], 1, i, 1, 1);
    }
    path = g_build_filename(g_get_user_config_dir(), "copyglow", "settings.ini", NULL);
    g_autoptr(GKeyFile) file = g_key_file_new();
    g_key_file_load_from_file(file, path, G_KEY_FILE_NONE, NULL);
    gtk_switch_set_active(GTK_SWITCH(toggle), !g_key_file_get_boolean(file, "feedback", "paused", NULL));
    int mode = g_key_file_get_integer(file, "feedback", "theme", NULL);
    gtk_combo_box_set_active(GTK_COMBO_BOX(theme), mode >= 0 && mode <= 2 ? mode : 0);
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
    g_signal_connect(toggle, "notify::active", G_CALLBACK(save), NULL);
    g_signal_connect(theme, "changed", G_CALLBACK(save), NULL);
    available = GDK_IS_X11_DISPLAY(gdk_display_get_default()) && feedback_start(&prefs);
    gtk_widget_set_sensitive(toggle, available);
    gtk_widget_set_sensitive(preview, available);
    update();
    tray = app_indicator_new("copyglow", "copyglow", APP_INDICATOR_CATEGORY_APPLICATION_STATUS);
    GtkWidget *menu = gtk_menu_new();
    GtkWidget *settings = gtk_menu_item_new_with_label("打开设置");
    GtkWidget *exit = gtk_menu_item_new_with_label("退出 CopyGlow");
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), settings);
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), exit);
    g_signal_connect(settings, "activate", G_CALLBACK(present), NULL);
    g_signal_connect(exit, "activate", G_CALLBACK(quit), NULL);
    gtk_widget_show_all(menu);
    app_indicator_set_menu(tray, GTK_MENU(menu));
    app_indicator_set_status(tray, APP_INDICATOR_STATUS_ACTIVE);
    gtk_widget_show_all(window);
}

int main(int argc, char **argv) {
    g_autoptr(GtkApplication) app = gtk_application_new("com.eazedyu.copyglow", (GApplicationFlags)0);
    g_signal_connect(app, "activate", G_CALLBACK(activate), NULL);
    int result = g_application_run(G_APPLICATION(app), argc, argv);
    feedback_stop();
    g_clear_object(&styles);
    g_clear_object(&desktop);
    g_clear_object(&tray);
    g_free(path);
    return result;
}
