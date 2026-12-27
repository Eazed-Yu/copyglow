#include "feedback.h"
#include <gtk/gtk.h>
#include <gdk/gdkx.h>
#include <libayatana-appindicator/app-indicator.h>

static GtkWidget *window, *toggle, *status_label, *status_dot, *status_pill_text;
static GtkWidget *theme_buttons[3];
static GtkWidget *anim_cards[ANIM_COUNT];
static GtkCssProvider *styles;
static AppIndicator *tray;
static GSettings *desktop;
static gboolean available, loading;
static int theme_mode;
static Feedback prefs;
static char *path;

typedef struct {
    const char *title;
    const char *tag;
    const char *desc;
} AnimMeta;

static const AnimMeta ANIM_META[ANIM_COUNT] = {
    {"轻弹微勾", "Spring", "弹性微缩与笔触绘制"},
    {"光环脉冲", "Pulse",  "雷达光环扩散确认"},
    {"折纸浮现", "Lift",   "无重力上浮与淡出"},
    {"双层叠影", "Dupe",   "双层卡片剥离叠影"}
};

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

static void sync_classes(void) {
    for (int i = 0; i < 3; ++i) {
        GtkStyleContext *ctx = gtk_widget_get_style_context(theme_buttons[i]);
        if (i == theme_mode) gtk_style_context_add_class(ctx, "active");
        else gtk_style_context_remove_class(ctx, "active");
    }
    for (int i = 0; i < ANIM_COUNT; ++i) {
        GtkStyleContext *ctx = gtk_widget_get_style_context(anim_cards[i]);
        if ((AnimationStyle)i == prefs.animation) gtk_style_context_add_class(ctx, "active");
        else gtk_style_context_remove_class(ctx, "active");
    }
    GtkStyleContext *dot_ctx = gtk_widget_get_style_context(status_dot);
    if (available && prefs.enabled) gtk_style_context_add_class(dot_ctx, "live");
    else gtk_style_context_remove_class(dot_ctx, "live");
}

static void appearance(void) {
    GtkSettings *settings = gtk_settings_get_default();
    g_object_get(settings, "gtk-enable-animations", &prefs.animate, NULL);
    gboolean dark = is_dark_theme();
    prefs.scale = gtk_widget_get_scale_factor(window);

    // Aerospace Ceramic White (Light) & Linear Obsidian (Dark) HUD palette
    if (dark) {
        prefs.surface = (RGB){0.094, 0.102, 0.125};
        prefs.rim     = (RGB){0.220, 0.243, 0.290};
        prefs.ink     = (RGB){0.220, 0.741, 0.973};
        prefs.accent  = (RGB){0.220, 0.741, 0.973};
    } else {
        prefs.surface = (RGB){0.996, 0.998, 1.000};
        prefs.rim     = (RGB){0.788, 0.831, 0.882};
        prefs.ink     = (RGB){0.059, 0.090, 0.165};
        prefs.accent  = (RGB){0.008, 0.518, 0.780};
    }

    const char *bg          = dark ? "#0E0F12" : "#F6F8FB";
    const char *card        = dark ? "#15161B" : "#FFFFFF";
    const char *card_hover  = dark ? "#1B1D24" : "#F8FAFC";
    const char *card_active = dark ? "#181C26" : "#F0F7FF";
    const char *border      = dark ? "#24262E" : "#E3E8EF";
    const char *border_hi   = dark ? "#38BDF8" : "#0284C7";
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
        "#settings .section-label { font-size: 11px; font-weight: 600; color: %s; letter-spacing: 0.6px; }"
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
        "#settings .motion-card { background: %s; border: 1px solid %s; border-radius: 9px;"
        "  padding: 10px 12px; box-shadow: none; text-shadow: none; }"
        "#settings .motion-card:hover { background: %s; }"
        "#settings .motion-card.active { background: %s; border-color: %s; }"
        "#settings .motion-title { font-size: 13px; font-weight: 600; color: %s; }"
        "#settings .motion-tag { font-size: 10px; font-weight: 600; color: %s; letter-spacing: 0.4px; }"
        "#settings .motion-card.active .motion-tag { color: %s; }"
        "#settings .motion-desc { font-size: 11px; color: %s; }"
        "#settings .footer-note { font-size: 11px; color: %s; }"
        "#settings .ghost-btn { background: transparent; color: %s; border: 1px solid transparent;"
        "  border-radius: 6px; padding: 3px 9px; font-size: 12px; box-shadow: none; text-shadow: none; }"
        "#settings .ghost-btn:hover { background: %s; color: %s; border-color: %s; }",
        bg, text,
        pill_bg, border, subtle, live_dot, muted,
        muted,
        card, border, text, muted, divider,
        btn_bg, text, border, btn_hover, seg_border,
        track, border, muted, text, seg_active, text, seg_border,
        switch_off, accent,
        card, border, card_hover, card_active, border_hi,
        text, subtle, accent, muted,
        muted, muted, btn_hover, text, border);
    gtk_css_provider_load_from_data(styles, css, -1, NULL);
    sync_classes();
}

static void update_ui(void) {
    prefs.enabled = gtk_switch_get_active(GTK_SWITCH(toggle));
    appearance();
    gtk_label_set_text(GTK_LABEL(status_pill_text),
                       !available ? "需 X11" : prefs.enabled ? "运行中" : "已暂停");
    gtk_label_set_text(GTK_LABEL(status_label),
                       !available ? "复制提示需要 X11 会话" :
                       prefs.enabled ? "仅监听剪贴板变化，不读取内容" : "复制提示已暂停");
}

static void save_prefs(void) {
    if (loading) return;
    update_ui();
    g_autoptr(GKeyFile) file = g_key_file_new();
    g_key_file_set_boolean(file, "feedback", "paused", !prefs.enabled);
    g_key_file_set_integer(file, "feedback", "theme", theme_mode);
    g_key_file_set_integer(file, "feedback", "animation", (int)prefs.animation);
    g_autofree char *dir = g_path_get_dirname(path);
    if (g_mkdir_with_parents(dir, 0700) || !g_key_file_save_to_file(file, path, NULL))
        gtk_label_set_text(GTK_LABEL(status_label), "无法保存设置");
}

static void on_theme_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    int next = GPOINTER_TO_INT(data);
    if (next == theme_mode) return;
    theme_mode = next;
    save_prefs();
}

static void on_anim_clicked(GtkButton *btn, gpointer data) {
    (void)btn;
    prefs.animation = (AnimationStyle)GPOINTER_TO_INT(data);
    save_prefs();
    if (available) feedback_preview();
}

static gboolean on_key_press(GtkWidget *w, GdkEventKey *ev, gpointer data) {
    (void)w; (void)data;
    if ((ev->state & GDK_CONTROL_MASK) && (ev->keyval == GDK_KEY_Return || ev->keyval == GDK_KEY_KP_Enter)) {
        if (available) feedback_preview();
        return TRUE;
    }
    return FALSE;
}

static void present(void) { gtk_window_present(GTK_WINDOW(window)); }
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
    gtk_window_set_default_size(GTK_WINDOW(window), 420, -1);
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
    gtk_widget_set_tooltip_text(preview, "在光标旁预览动效 (Ctrl+Enter)");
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
    gtk_box_pack_start(GTK_BOX(r1_text), make_label("复制时在光标旁显示轻量化动效", "row-desc"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(row1), r1_text, TRUE, TRUE, 0);
    toggle = gtk_switch_new();
    gtk_widget_set_valign(toggle, GTK_ALIGN_CENTER);
    gtk_box_pack_end(GTK_BOX(row1), toggle, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row1, FALSE, FALSE, 0);

    // Divider
    GtkWidget *div = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_style_context_add_class(gtk_widget_get_style_context(div), "divider");
    gtk_box_pack_start(GTK_BOX(card), div, FALSE, FALSE, 0);

    // Row 2: Theme segmented control
    GtkWidget *row2 = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    gtk_container_set_border_width(GTK_CONTAINER(row2), 13);
    GtkWidget *r2_text = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
    gtk_box_pack_start(GTK_BOX(r2_text), make_label("外观主题", "row-title"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(r2_text), make_label("设置面板与提示徽章配色", "row-desc"), FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(row2), r2_text, TRUE, TRUE, 0);

    GtkWidget *seg_track = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 2);
    gtk_style_context_add_class(gtk_widget_get_style_context(seg_track), "seg-track");
    gtk_widget_set_valign(seg_track, GTK_ALIGN_CENTER);
    const char *theme_labels[3] = {"自动", "浅色", "深色"};
    for (int i = 0; i < 3; ++i) {
        theme_buttons[i] = gtk_button_new_with_label(theme_labels[i]);
        gtk_style_context_add_class(gtk_widget_get_style_context(theme_buttons[i]), "seg-btn");
        g_signal_connect(theme_buttons[i], "clicked", G_CALLBACK(on_theme_clicked), GINT_TO_POINTER(i));
        gtk_box_pack_start(GTK_BOX(seg_track), theme_buttons[i], FALSE, FALSE, 0);
    }
    gtk_box_pack_end(GTK_BOX(row2), seg_track, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(card), row2, FALSE, FALSE, 0);

    // Motion Section
    gtk_box_pack_start(GTK_BOX(root), make_label("动效样式  ·  点击即时预览", "section-label"), FALSE, FALSE, 0);

    GtkWidget *grid = gtk_grid_new();
    gtk_grid_set_column_spacing(GTK_GRID(grid), 8);
    gtk_grid_set_row_spacing(GTK_GRID(grid), 8);
    gtk_grid_set_column_homogeneous(GTK_GRID(grid), TRUE);
    gtk_box_pack_start(GTK_BOX(root), grid, FALSE, FALSE, 0);

    for (int i = 0; i < ANIM_COUNT; ++i) {
        GtkWidget *btn = gtk_button_new();
        gtk_style_context_add_class(gtk_widget_get_style_context(btn), "motion-card");
        GtkWidget *vbox = gtk_box_new(GTK_ORIENTATION_VERTICAL, 4);
        GtkWidget *top = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 6);
        gtk_box_pack_start(GTK_BOX(top), make_label(ANIM_META[i].title, "motion-title"), TRUE, TRUE, 0);
        GtkWidget *tag = make_label(ANIM_META[i].tag, "motion-tag");
        gtk_widget_set_halign(tag, GTK_ALIGN_END);
        gtk_box_pack_end(GTK_BOX(top), tag, FALSE, FALSE, 0);
        gtk_box_pack_start(GTK_BOX(vbox), top, FALSE, FALSE, 0);
        gtk_box_pack_start(GTK_BOX(vbox), make_label(ANIM_META[i].desc, "motion-desc"), FALSE, FALSE, 0);
        gtk_container_add(GTK_CONTAINER(btn), vbox);
        g_signal_connect(btn, "clicked", G_CALLBACK(on_anim_clicked), GINT_TO_POINTER(i));
        gtk_grid_attach(GTK_GRID(grid), btn, i % 2, i / 2, 1, 1);
        anim_cards[i] = btn;
    }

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
    g_autoptr(GKeyFile) file = g_key_file_new();
    g_key_file_load_from_file(file, path, G_KEY_FILE_NONE, NULL);
    gtk_switch_set_active(GTK_SWITCH(toggle), !g_key_file_get_boolean(file, "feedback", "paused", NULL));
    int mode = g_key_file_get_integer(file, "feedback", "theme", NULL);
    theme_mode = (mode >= 0 && mode <= 2) ? mode : 0;
    int anim = g_key_file_get_integer(file, "feedback", "animation", NULL);
    prefs.animation = (anim >= 0 && anim < ANIM_COUNT) ? (AnimationStyle)anim : ANIM_SPRING;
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

    available = GDK_IS_X11_DISPLAY(gdk_display_get_default()) && feedback_start(&prefs);
    gtk_widget_set_sensitive(toggle, available);
    gtk_widget_set_sensitive(preview, available);
    update_ui();

    tray = app_indicator_new("copyglow", "copyglow", APP_INDICATOR_CATEGORY_APPLICATION_STATUS);
    GtkWidget *menu = gtk_menu_new();
    GtkWidget *settings_item = gtk_menu_item_new_with_label("打开设置");
    GtkWidget *exit_item = gtk_menu_item_new_with_label("退出 CopyGlow");
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), settings_item);
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), exit_item);
    g_signal_connect(settings_item, "activate", G_CALLBACK(present), NULL);
    g_signal_connect(exit_item, "activate", G_CALLBACK(quit), NULL);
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
