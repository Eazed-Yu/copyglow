#pragma once
#include <cairo.h>
#include <glib.h>

typedef enum {
    FEEDBACK_RIGHT,
    FEEDBACK_LEFT,
    FEEDBACK_ABOVE,
    FEEDBACK_BELOW
} FeedbackPosition;

typedef enum {
    FEEDBACK_FLAT,
    FEEDBACK_GLOSSY,
    FEEDBACK_LINEAR,
    FEEDBACK_VERCEL,
    FEEDBACK_DISCORD
} FeedbackStyle;

typedef enum {
    FEEDBACK_TEXT_CHECK,
    FEEDBACK_CHECK_ONLY,
    FEEDBACK_TEXT_ONLY
} FeedbackContent;

typedef struct {
    gboolean dark;
    int scale;
    FeedbackPosition position;
    FeedbackStyle style;
    FeedbackContent content;
    int size;     // Percent, 75..200 in steps of 5.
    int opacity;  // Percent, 50..100 in steps of 5.
    gboolean enabled, animate;
} Feedback;

gboolean feedback_start(Feedback *config);
void feedback_preview(void);
// Draws the settled capsule at its configured size and opacity, with a 9 px left and
// 10 px top margin at 100% for the settings window.
void feedback_draw_sample(cairo_t *cr, const Feedback *config, int device_scale);
void feedback_stop(void);
