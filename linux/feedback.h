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
    FEEDBACK_GLOSSY
} FeedbackStyle;

typedef struct {
    gboolean dark;
    int scale;
    FeedbackPosition position;
    FeedbackStyle style;
    gboolean enabled, animate;
} Feedback;

gboolean feedback_start(Feedback *config);
void feedback_preview(void);
// Draws the settled capsule with a 9 px margin on the left and 10 px above, for the settings window.
void feedback_draw_sample(cairo_t *cr, const Feedback *config, int device_scale);
void feedback_stop(void);
